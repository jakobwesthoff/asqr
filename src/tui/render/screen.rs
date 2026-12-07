// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The screen (spec sections 7.2 to 7.8, ADR 8): a title bar, the session
//! header, the tab bar, the current tab, a status line and the key bar.
//! Each part is drawn by its own module; this one lays them out, picks the
//! overlay and keeps what the screen remembers from one draw to the next.

use std::path::PathBuf;
use std::time::Instant;

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget, Wrap};
use unicode_segmentation::UnicodeSegmentation;

use super::content::{TabState, draw_tab};
use super::context::{DrawnPane, Ledge, draw_pane};
use super::details;
use super::dim::dim_behind;
use super::elsewhere::other_queues_line;
use super::empty::EmptyQueue;
use super::header::{header_lines, title_bar};
use super::keys::{
    dialog_hints, draw_help, empty_queue_hints, intro_hints, key_hints, key_line,
    key_line_with_version, settings_hints, switcher_hints, with_diff_hint,
};
use super::mascot::Glyphs;
use super::overlay::{draw_intro, draw_session_list};
use super::panes::{MIN_BELOW_HEIGHT, PaneLayout, ReadingWidth};
use super::patine_adapter::MarkdownLook;
use super::problem::{self, Problem, draw_dialog};
use super::settings::draw_settings;
use super::source_line::columns;
use super::switcher::draw_switcher;
use super::tabs::tab_bar;
use super::theme;
use crate::format::ContextEntry;
use crate::graphics::{
    FocusRule, FocusWatch, Images, KittyBook, PlacedImage, Writes, disarm_placeholders,
};
use crate::queue::HistoryOutcome;
use crate::settings::Settings;
use crate::tui::text_field::FieldShape;
use crate::tui::{
    App, Extent, Focus, Invalid, Notice, Overlay, PanePage, RowCut, SessionState, Switcher, Tone,
    confirm_question,
};

/// Below this size the layout does not fit; a message says so instead.
pub const MIN_WIDTH: u16 = 60;
pub const MIN_HEIGHT: u16 = 15;

/// The rows of the screen besides the header and the tab's area: the title
/// bar, the tab bar's labels and the rule under them, the status line and
/// the key bar, as [`draw_screen`] lays them out.
const FRAME_ROWS: u16 = 5;

/// `text` in at most `room` columns: whole as long as it fits, otherwise
/// its end behind `…`, cut at a `/` where one is in reach, since the end
/// of a queue's path is what tells queues apart.
pub(crate) fn shorten_from_left(text: &str, room: usize) -> String {
    if columns(text) <= room {
        return text.to_owned();
    }
    // The end that fits behind the `…`, taken grapheme by grapheme from the
    // last one, so a wide character that would not fit stays out whole.
    let keep = room.saturating_sub(1);
    let mut start = text.len();
    let mut used = 0;
    for (index, grapheme) in text.grapheme_indices(true).rev() {
        used += columns(grapheme);
        if used > keep {
            break;
        }
        start = index;
    }
    let tail = &text[start..];
    // A slash at the very end, as shell completion leaves after a
    // directory, is no place to cut: the name before it would go.
    let tail = match tail.trim_end_matches('/').find('/') {
        Some(slash) => &tail[slash..],
        None => tail,
    };
    format!("…{tail}")
}

/// What one draw measured that the app needs for the keys that follow: how
/// far the intro and the context pane can scroll depends on the size they
/// were drawn at, and where `↑`/`↓` go in a field on where its rows break.
///
/// A frame that shows no tab, as below the minimum size or with an empty
/// queue, says nothing about the intro or the pane: both are `None` then,
/// so a moment at a small size keeps the intro's scroll range, the pane's
/// focus and the full-screen view.
#[derive(Debug, Default)]
pub struct Drawn {
    /// What the intro overlay showed, for [`App::set_intro_page`]: an empty
    /// extent while it is closed.
    pub intro_page: Option<Extent>,
    /// What the context pane showed, for [`App::set_pane_page`]:
    /// `Some(None)` for a tab without a pane.
    pub pane_page: Option<Option<PanePage>>,
    /// Where the field or note that has the keys was drawn, for
    /// [`App::set_field_shape`].
    pub field_shape: Option<FieldShape>,
    /// What the question's area showed of the range of the row under the
    /// cursor, for [`App::set_row_cut`]: `Some(None)` where there is no
    /// range to move through, also from a frame too small to draw, whose
    /// keys still reach the question. `None` from a frame that drew no
    /// question, as the full-screen view, whose keys never reach it.
    pub row_cut: Option<Option<RowCut>>,
    /// Whether the frame showed the dialog of an invalid session, for
    /// [`App::set_dialog_shown`]: only a dialog the person saw takes the
    /// next key.
    pub invalid_dialog: bool,
    /// Whether the frame showed the active session with no overlay or
    /// dialog over it, for [`App::set_session_shown`].
    pub session_shown: bool,
    /// The bytes of the Kitty transmission the frame carries, 0 where it
    /// sends no image, for the log of what showing an image cost.
    pub image_sent: usize,
}

/// What the screen shows besides the state, and what it keeps from one
/// draw to the next.
pub struct View<'a> {
    /// The queue name, or its directory for a queue given by `--dir`.
    queue: String,
    /// Whether the queue was chosen, any queue but the default one: the
    /// empty queue and the terminal title name it then.
    chosen: bool,
    tab: TabState,
    /// The glyphs Talqi is drawn in while the queue is empty.
    glyphs: Glyphs,
    /// Whether the last draw showed the help, the intro or the session
    /// list over the screen.
    overlay_shown: bool,
    /// Whether the last draw showed an image entry in the context pane.
    image_shown: bool,
    /// Whether the screen is drawn without colours (`NO_COLOR`).
    no_color: bool,
    /// asqr's name and version, such as `asqr 0.13.1`, which the empty
    /// queue's key bar and the help name.
    version: &'a str,
    /// What may have been lost to tmux's `all` since the last focus gain
    /// (ADR 110).
    focus: FocusWatch,
}

impl<'a> View<'a> {
    /// The view of `queue`, with the images of context entries made by
    /// `images`.
    pub fn new(queue: &str, layout: PaneLayout, images: Images) -> Self {
        View::with_tab(
            queue,
            TabState::new(layout, images),
            concat!("asqr ", env!("CARGO_PKG_VERSION")),
        )
    }

    fn with_tab(queue: &str, tab: TabState, version: &'a str) -> Self {
        View {
            queue: queue.to_owned(),
            chosen: false,
            glyphs: Glyphs::Quadrant,
            tab,
            overlay_shown: false,
            image_shown: false,
            no_color: false,
            version,
            focus: FocusWatch::default(),
        }
    }

    /// The view of `queue` as tests need it (see `Viewers::for_tests`), and
    /// with the version `asqr 0.0.0`, so no release changes what a test
    /// draws.
    #[cfg(test)]
    pub(crate) fn for_tests(queue: &str, layout: PaneLayout, images: Images) -> Self {
        View::with_tab(queue, TabState::for_tests(layout, images), "asqr 0.0.0")
    }

    /// This view of a queue that was `chosen`, any queue but the default
    /// one, which the empty queue and the terminal title name.
    #[must_use]
    pub fn chosen_queue(self, chosen: bool) -> Self {
        View { chosen, ..self }
    }

    /// The queue the screen names: the name or directory of a chosen
    /// queue, nothing for the default queue.
    pub fn named_queue(&self) -> Option<&str> {
        self.chosen.then_some(self.queue.as_str())
    }

    /// This view of another queue, `queue`, as after a switch (ADR 86).
    /// The viewers of the sessions shown so far go, so a session the new
    /// queue holds under an id the old one held too starts afresh; the
    /// Kitty images they sent are deleted after the next frame.
    pub fn set_queue(&mut self, queue: &str, chosen: bool) {
        self.queue = queue.to_owned();
        self.chosen = chosen;
        self.tab.retain(&[]);
    }

    /// This view, with the question's text no wider than `reading`.
    #[must_use]
    pub fn reading_width(mut self, reading: ReadingWidth) -> Self {
        self.tab.reading = reading;
        self
    }

    /// Takes the settings the person changed: the question's width and
    /// where the context goes show in the next draw.
    pub fn set_settings(&mut self, settings: &Settings) {
        self.tab.reading = settings.max_question_width;
        self.tab.set_layout(settings.context);
    }

    /// This view, drawn without colours when `no_color` is set.
    #[must_use]
    pub fn no_color(self, no_color: bool) -> Self {
        View { no_color, ..self }
    }

    /// This view, with the home folder `home` shown as `~` in the paths of
    /// context entries that cannot be shown.
    #[must_use]
    pub fn home(mut self, home: Option<PathBuf>) -> Self {
        self.tab.viewers.set_home(home);
        self
    }

    /// This view, calling `wake` whenever a context entry finished loading
    /// apart from drawing, so the run loop draws it (ADR 46).
    #[must_use]
    pub fn wake_on_load(mut self, wake: impl Fn() + Send + Sync + 'static) -> Self {
        self.tab.viewers.wake_with(std::sync::Arc::new(wake));
        self
    }

    /// This view, waiting `wait` for an entry that loads before it shows
    /// the placeholder.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn waiting(mut self, wait: std::time::Duration) -> Self {
        self.tab.viewers.waiting(wait);
        self
    }

    /// This view, showing `loading…` at once while input waits, as
    /// outside tests.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn skipping_waits_for_input(mut self) -> Self {
        self.tab.viewers.skipping_waits_for_input();
        self
    }

    /// How many times the draws waited for a context entry.
    #[cfg(test)]
    pub(crate) fn waits(&self) -> usize {
        self.tab.viewers.wait_count()
    }

    /// Takes whether a key, a paste, a resize or a quit waits to be
    /// handled after the next draw. That draw does not wait for the entry
    /// it shows, as the next one replaces it at once.
    pub fn set_input_pending(&mut self, pending: bool) {
        self.tab.viewers.set_input_pending(pending);
    }

    /// This view, panicking while it loads the image entry whose path is
    /// `path`, for the PTY tests of a panic while loading. Only a debug
    /// build has it.
    #[cfg(debug_assertions)]
    #[must_use]
    pub fn panicking_on_load(mut self, path: std::ffi::OsString) -> Self {
        self.tab.viewers.building(super::viewer::panicking_on(path));
        self
    }

    /// This view, with Talqi drawn in `glyphs` instead of quadrants.
    #[must_use]
    pub fn glyphs(self, glyphs: Glyphs) -> Self {
        View { glyphs, ..self }
    }

    /// Whether the terminal must be cleared before `app` is drawn: an
    /// overlay that the last draw showed over an image entry is closed,
    /// and the protocol leaves the image's cells to the terminal.
    ///
    /// The Sixel and iTerm2 protocols of `ratatui-image` mark the cells an
    /// image covers as skipped, so ratatui never writes them again, also
    /// not where an overlay's text stood over the image. A cleared terminal
    /// is drawn whole, image included. The image entry is the one the last
    /// draw showed under the overlay; a session picked in the list may
    /// have none, and then the clear only costs a full redraw.
    pub fn must_clear(&self, app: &App) -> bool {
        self.overlay_shown
            && self.image_shown
            && app.overlay().is_none()
            && app.invalid_shown().is_none()
            && self.tab.viewers.graphics().cells_are_skipped()
    }

    /// A frame and the deletes after it went out at `at`, and wrote
    /// `wrote` of Kitty commands. Under tmux's `all`, `shown` tells whether
    /// a client shows asqr's session; it is asked only for a frame written
    /// while asqr has no focus (ADR 110).
    pub fn frame_written(&mut self, wrote: Writes, at: Instant, shown: impl FnOnce() -> bool) {
        if self.focus_rule() == FocusRule::AfterHiddenWrites {
            self.focus.frame_written(wrote, at, shown);
        }
    }

    /// asqr lost the focus; the report arrived at `arrived`.
    pub fn focus_lost(&mut self, arrived: Instant) {
        if self.focus_rule() == FocusRule::AfterHiddenWrites {
            self.focus.focus_lost(arrived);
        }
    }

    /// asqr regained the focus; the report arrived at `arrived`. Where tmux
    /// may have dropped Kitty transfers while asqr was out of view, every
    /// image a frame showed is read and sent again as it is next shown, and
    /// the deletes since the last gain are written again; where only
    /// deletes may have been dropped, only those (ADRs 24, 42 and 110).
    pub fn focus_gained(&mut self, arrived: Instant) {
        let lost = match self.focus_rule() {
            FocusRule::Never => return,
            FocusRule::EveryGain => Writes {
                sent: true,
                deleted: true,
            },
            FocusRule::AfterHiddenWrites => self.focus.focus_gained(arrived),
        };
        if lost.sent {
            self.tab.viewers.forget_images();
        }
        // Forgetting the images drops their ids, and the deletes that
        // follow belong to the repeat too.
        self.tab
            .viewers
            .kitty_book()
            .focus_gained(lost.sent || lost.deleted);
    }

    fn focus_rule(&self) -> FocusRule {
        self.tab.viewers.graphics().focus_rule()
    }

    /// asqr took the terminal back from the person's editor (ADR 74): the
    /// alternate screen was left and entered anew, which clears it, and a
    /// terminal may keep its Kitty images per screen. Every image is read
    /// and sent again as it is next shown, under new ids, and the old ones
    /// are deleted after that frame.
    pub fn screen_regained(&mut self) {
        self.tab.viewers.forget_images();
    }

    /// The book of the Kitty ids of the images of context entries. Every
    /// image of a frame that went hands its id on there, for the terminal
    /// to delete once the frame is on the screen (ADR 42).
    pub fn kitty_book(&self) -> &KittyBook {
        self.tab.viewers.kitty_book()
    }
}

/// Draws `app` into `frame`. Under `NO_COLOR` the colours go after
/// every way the drawing can end, the message of a too small
/// terminal included.
pub fn draw(frame: &mut Frame, app: &App, view: &mut View) -> Drawn {
    let drawn = draw_screen(frame, app, view);
    if view.no_color {
        theme::strip_colours(frame.buffer_mut());
    }
    drawn
}

/// Fills `frame` with the message that asqr needs more room and returns
/// true when the frame is below [`MIN_WIDTH`]×[`MIN_HEIGHT`]. Every screen
/// of the TUI, the start picker included, stops there instead of drawing
/// its layout.
pub(super) fn draw_too_small(frame: &mut Frame) -> bool {
    let area = frame.area();
    if area.width >= MIN_WIDTH && area.height >= MIN_HEIGHT {
        return false;
    }
    let text = format!(
        "asqr needs at least {MIN_WIDTH}×{MIN_HEIGHT}; this terminal is {}×{}.",
        area.width, area.height
    );
    frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: true }), area);
    true
}

fn draw_screen(frame: &mut Frame, app: &App, view: &mut View) -> Drawn {
    // Whatever returns early draws no pane and no overlay.
    view.overlay_shown = false;
    view.image_shown = false;
    // Every frame lets the viewers of sessions that left go, also one that
    // shows no tab: the images of the last session to leave are deleted
    // once the frame without them is on the screen.
    view.tab.retain(app.sessions());
    // Every frame takes in what finished loading, also one that shows no
    // pane, so a panic of a load ends asqr on the frame it woke.
    view.tab.viewers.collect();
    let area = frame.area();
    if draw_too_small(frame) {
        return Drawn {
            row_cut: Some(None),
            ..Drawn::default()
        };
    }

    // Every place that renders Markdown draws it in this look, the
    // one place the colours are decided before drawing rather than taken
    // off the finished screen.
    let look = MarkdownLook::new(view.no_color);

    // The header gives its rows to the tab's area until that has the rows
    // a context pane below the question needs.
    let spare = area.height.saturating_sub(FRAME_ROWS + MIN_BELOW_HEIGHT);
    let header_lines = app
        .active()
        .map(|state| {
            header_lines(
                state,
                usize::from(area.width),
                usize::from(spare),
                look,
                view.tab.reading,
            )
        })
        .unwrap_or_default();
    // The empty queue keeps a header row, below which Talqi's place is
    // measured.
    let header_height = match app.active() {
        Some(_) => u16::try_from(header_lines.len()).expect("at most five header lines"),
        None => 1,
    };

    let [title, header, tabs, main, status, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(header_height),
        Constraint::Length(2),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(area);

    // A replay counts the sessions waiting in its queue; it is no waiting
    // session itself.
    let waiting = if app
        .active()
        .is_some_and(|state| state.replay_info().is_some())
    {
        app.replay_waiting()
    } else {
        app.sessions().len()
    };
    match app.active() {
        Some(state) => title_bar(
            state,
            &view.queue,
            waiting,
            usize::from(title.width),
            view.tab.reading,
        )
        .render(title, frame.buffer_mut()),
        None => draw_title(title, frame.buffer_mut(), &view.queue, waiting),
    }
    frame.render_widget(status_line(app, app.active(), status.width), status);
    // What an overlay dims (ADR 84): every row above the status line. The
    // status line and the key bar say what the overlay's keys do.
    let behind = Rect {
        height: status.y.saturating_sub(area.y),
        ..area
    };

    let overlay = app.overlay();
    let (mut drawn, hints, image) = match app.active() {
        None => {
            let empty = EmptyQueue {
                queue: view.named_queue(),
                glyphs: view.glyphs,
                talqi: app.invalid_shown().is_none(),
                // Dimming adds `DIM` and leaves background colours as they
                // are, and the outline sets none, so it is what Talqi is
                // behind an overlay.
                outline: view.no_color || overlay.is_some(),
            };
            frame.render_widget(empty, main);
            (Drawn::default(), empty_queue_hints(), None)
        }
        Some(state) => {
            frame.render_widget(Paragraph::new(header_lines), header);
            frame.render_widget(tab_bar(state), tabs);

            let main = main.inner(ratatui::layout::Margin::new(1, 0));
            let (pane, field_shape, row_cut) =
                if state.full_screen() && state.shown_context().is_some() {
                    let pane = draw_pane(
                        main,
                        frame.buffer_mut(),
                        state,
                        &mut view.tab.viewers,
                        look,
                        Ledge::Beside,
                    );
                    (pane, None, None)
                } else {
                    let (pane, shape, cut) =
                        draw_tab(main, frame.buffer_mut(), state, &mut view.tab, look);
                    (pane, shape, Some(cut))
                };
            let (pane_page, image) = match pane {
                Some(DrawnPane {
                    page,
                    loading,
                    image,
                    diff,
                }) => (
                    Some(PanePage {
                        page,
                        loading,
                        diff,
                    }),
                    image,
                ),
                None => (None, None),
            };
            view.image_shown = pane_page.is_some()
                && matches!(state.shown_entry(), Some((_, ContextEntry::Image(_))));

            // The intro's hints depend on what of it fits, so they come
            // with its draw below.
            let hints = match overlay {
                Some(Overlay::Intro(_)) => Vec::new(),
                Some(Overlay::SessionList(_)) => {
                    key_hints(state, true, pane_page.map(|shown| shown.page))
                }
                Some(Overlay::Help | Overlay::Queues | Overlay::Settings) | None => with_diff_hint(
                    key_hints(state, false, pane_page.map(|shown| shown.page)),
                    state,
                    pane_page.and_then(|shown| shown.diff),
                ),
            };
            let drawn = Drawn {
                intro_page: Some(Extent::default()),
                pane_page: Some(pane_page),
                field_shape,
                row_cut,
                invalid_dialog: false,
                session_shown: overlay.is_none(),
                image_sent: 0,
            };
            (drawn, hints, image)
        }
    };
    // Whatever stands over the screen dims it first, once (ADR 84).
    let image_area = image.as_ref().map(PlacedImage::area);
    if overlay.is_some() || app.invalid_shown().is_some() {
        dim_behind(frame.buffer_mut(), behind, image_area);
    }

    // The intro overlay leaves the key bar free, which says how to scroll
    // and close it, so it is drawn before the key bar: what of it fits
    // decides the hints. It covers the status line.
    let hints = match overlay.zip(app.active()) {
        Some((Overlay::Intro(scroll), state)) => {
            let [above_keys, _] =
                Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(area);
            let intro = state.session().intro.as_deref();
            let intro = intro.expect("the intro overlay is open only on an intro");
            let page = draw_intro(above_keys, frame.buffer_mut(), intro, scroll, look);
            drawn.intro_page = Some(page);
            intro_hints(page)
        }
        _ => hints,
    };

    // The switcher takes every key, over a session and over the empty
    // queue. Any key closes the dialog of an invalid session, and only
    // that, so the keys of what stands behind it would not do what they
    // say.
    let details = app
        .active()
        .filter(|state| state.details_open())
        .and_then(|state| state.shown_file().zip(state.replay_info()));
    let hints = match (app.invalid_shown(), app.switcher(), app.settings_pane()) {
        (Some(_), _, _) => dialog_hints(),
        _ if details.is_some() => dialog_hints(),
        (None, Some(switcher), _) => switcher_hints(switcher),
        (None, None, Some(pane)) => settings_hints(app.settings().lock(pane.setting()).is_some()),
        (None, None, None) => hints,
    };
    let key_bar = match app.active() {
        None => key_line_with_version(&hints, keys.width, view.version),
        Some(_) => key_line(&hints, keys.width),
    };
    frame.render_widget(key_bar, keys);

    // These overlays use the whole screen, key bar included, so they fit
    // the smallest one. They open only over a session; the switcher also
    // over the empty queue.
    match overlay.zip(app.active()) {
        Some((Overlay::Help, state)) => draw_help(area, frame.buffer_mut(), state, view.version),
        Some((Overlay::SessionList(cursor), _)) => {
            draw_session_list(area, frame.buffer_mut(), app, cursor);
        }
        Some((Overlay::Intro(_) | Overlay::Queues | Overlay::Settings, _)) | None => {}
    }
    if let Some(switcher) = app.switcher() {
        draw_switcher(area, frame.buffer_mut(), switcher);
    }
    if let Some((file, info)) = details {
        details::draw_details(behind, frame.buffer_mut(), file, info);
    }
    if let Some(pane) = app.settings_pane() {
        draw_settings(
            behind,
            frame.buffer_mut(),
            pane,
            app.settings(),
            view.tab.viewers.home(),
        );
    }
    view.overlay_shown = overlay.is_some();

    // The dialog of an invalid session shows over everything, also over
    // the empty queue, and leaves the status line and the key bar free, as
    // they say what happened and that any key closes it.
    if let Some(invalid) = app.invalid_shown() {
        let [above, _] = Layout::vertical([Constraint::Fill(1), Constraint::Length(2)]).areas(area);
        draw_invalid(above, frame.buffer_mut(), invalid);
        view.overlay_shown = true;
        drawn.invalid_dialog = true;
        drawn.session_shown = false;
    }

    // Text from the session can hold the character Kitty places images
    // with; once everything is drawn, only the image's own cells keep it
    // (ADR 67).
    disarm_placeholders(frame.buffer_mut(), image.as_ref());

    // The overlays drew over the Kitty image's placeholders, and the
    // image's cells beside them, or its data, are lost to the terminal
    // until they are mended (ADR 48).
    if let Some(image) = &image {
        image.mend(frame.buffer_mut());
    }
    drawn.image_sent = image
        .as_ref()
        .and_then(PlacedImage::transmission)
        .map_or(0, str::len);

    drawn
}

/// The title bar of the empty queue: the queue and how many sessions wait
/// (the bar beside a session is the header's). A queue too long
/// for the bar gives way to the count, shortened from its start. The bar
/// has no fill: `asqr` stands out in the primary colour, and the queue
/// and the count are secondary, as in the bar beside a session.
fn draw_title(area: Rect, buf: &mut Buffer, queue: &str, waiting: usize) {
    let count = format!(
        " · {waiting} session{} waiting",
        if waiting == 1 { "" } else { "s" }
    );
    let (name, prefix) = (" asqr", " · queue: ");
    let room =
        usize::from(area.width).saturating_sub(columns(name) + columns(prefix) + columns(&count));
    Line::from(vec![
        Span::styled(name, theme::app_name()),
        Span::styled(
            format!("{prefix}{}", shorten_from_left(queue, room)),
            theme::secondary(),
        ),
        Span::styled(count, theme::secondary()),
    ])
    .render(area, buf);
}

/// The dialog of the invalid session `invalid`, which lists its errors.
fn draw_invalid(area: Rect, buf: &mut Buffer, invalid: &Invalid) {
    let problem =
        Problem::warning("asqr answered it with an error result, so the agent learns why:")
            .with_details(invalid.errors.clone());
    draw_dialog(
        area,
        buf,
        &format!("Session {} is invalid", invalid.id),
        &problem,
    );
}

/// The status line: the app's notice, else the line of the invalid
/// session whose dialog shows, else the message of the session shown, if
/// there is one. A notice matters most over an empty queue: a session file
/// that cannot be read leaves the queue as it is, and the notice is all
/// that says why. The line is the problem component's (ADR 49).
fn status_line(app: &App, state: Option<&SessionState>, width: u16) -> Line<'static> {
    let invalid = app.invalid_shown().map(|invalid| {
        Notice::new(
            Tone::Warning,
            format!("{} is invalid and was answered with an error", invalid.id),
        )
    });
    // The switcher's question about a removal comes before any notice, as
    // the key bar answers it; the dialog of an invalid session stands over
    // the switcher and has the next key, so the question waits behind it.
    let question = app
        .switcher()
        .and_then(Switcher::confirming)
        .filter(|_| app.invalid_shown().is_none())
        .map(confirm_question);
    let notice = question
        .as_ref()
        .or(app.current_notice())
        .or(invalid.as_ref())
        .or_else(|| state.and_then(SessionState::message));
    match notice {
        Some(notice) => problem::status_line(notice, width),
        // At rest the line says how many sessions wait where no asqr
        // watches (ADR 86), and names `w` where it opens the switcher: over
        // a question that has the keys, and nothing over it. The empty
        // queue's key bar names it there.
        None if state.is_some_and(|state| state.replay_info().is_some()) => {
            let state = state.expect("a replay is a session");
            replay_status_line(state, app.replay_waiting())
        }
        None => {
            let key = app.overlay().is_none()
                && state.is_some_and(|state| state.focus() == Focus::None && !state.pane_focused());
            other_queues_line(app.elsewhere(), key, width).unwrap_or_default()
        }
    }
}

/// The status line of a replay at rest, in the warning colour: what it is,
/// when it ended and how, that it is read-only, and what the colours of
/// the screen mean or, while sessions wait, where to answer them.
fn replay_status_line(state: &SessionState, waiting: usize) -> Line<'static> {
    let replay = state
        .replay_info()
        .expect("only a replay has a replay line");
    let ended = match replay.outcome {
        HistoryOutcome::Sent => format!("sent {}", replay.finished),
        HistoryOutcome::Rejected => format!("rejected {}", replay.finished),
        HistoryOutcome::Error => format!("error {}", replay.finished),
        HistoryOutcome::Withdrawn => format!("withdrawn {}", replay.finished),
        HistoryOutcome::NoResult => format!("no result, archived {}", replay.finished),
    };
    let mut parts = vec!["◷ replay".to_owned(), ended, "read-only".to_owned()];
    if waiting > 0 {
        parts.push(format!(
            "{waiting} waiting, answer in the asqr that watches the queue"
        ));
    } else {
        match replay.outcome {
            HistoryOutcome::Sent | HistoryOutcome::Rejected => {
                parts.push("only your answers stand out".to_owned());
            }
            HistoryOutcome::Withdrawn => parts.push("dim is your unsent draft".to_owned()),
            HistoryOutcome::Error | HistoryOutcome::NoResult => {}
        }
    }
    Line::styled(parts.join(" · "), theme::warning())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::style::{Color, Modifier, Style};

    use super::super::empty::emblem_screen_areas;
    use super::super::test_support::{self, Gate, find, find_from, look_at, row, style_at};
    use super::*;
    use crate::format::{Session, result_answers};
    use crate::graphics::{Graphics, Passthrough, testing};
    use crate::tui::{Focus, Invalid, Notice, SessionState, Tone};

    const EXAMPLE: &str = include_str!("../../../examples/sessions/alt-rework-batch.json");
    const RELEASE: &str = include_str!("../../../examples/sessions/release-checklist.json");

    fn app(sessions: &[(&str, &str)]) -> App {
        let mut app = App::default();
        for (id, json) in sessions {
            let session: Session = serde_json::from_str(json).expect("example parses");
            app.add(SessionState::new(*id, session, None));
        }
        app
    }

    /// A session of one single question, with `fields` merged into the
    /// session, the question and the option `a`, as JSON objects of
    /// their own.
    fn app_with_fields(
        session: serde_json::Value,
        question: serde_json::Value,
        option: serde_json::Value,
    ) -> App {
        let mut question_json = serde_json::json!({"id": "q", "text": "Pick one", "kind": "single",
            "options": [{"id": "a", "label": "Apples"}]});
        question_json
            .as_object_mut()
            .expect("an object")
            .extend(question.as_object().expect("an object").clone());
        question_json["options"][0]
            .as_object_mut()
            .expect("an object")
            .extend(option.as_object().expect("an object").clone());
        let mut session_json =
            serde_json::json!({"asqr": 2, "id": "s", "questions": [question_json]});
        session_json
            .as_object_mut()
            .expect("an object")
            .extend(session.as_object().expect("an object").clone());
        app(&[("s", &session_json.to_string())])
    }

    /// Whether some row of the screen holds `text`.
    fn shows(backend: &TestBackend, text: &str) -> bool {
        test_support::rows(backend.buffer())
            .iter()
            .any(|row| row.contains(text))
    }

    // A numbered item with an unclosed fence, before a bullet. It renders as
    // Markdown: the fence markers are not shown and the bullet is.
    const UNCLOSED_FENCE_MARKDOWN: &str = "1. ~~~\n*";

    #[test]
    fn an_intro_with_an_unclosed_fence_renders_in_the_header() {
        let app = app_with_fields(
            serde_json::json!({"intro": UNCLOSED_FENCE_MARKDOWN}),
            serde_json::json!({}),
            serde_json::json!({}),
        );

        let screen = screen(&app, 80, 30);
        assert!(!shows(&screen, "~~~"));
        // The header keeps the first lines of an intro, so the bullet is cut.
        assert!(shows(&screen, "1."));
    }

    #[test]
    fn a_question_text_with_an_unclosed_fence_renders() {
        let app = app_with_fields(
            serde_json::json!({}),
            serde_json::json!({"text": UNCLOSED_FENCE_MARKDOWN}),
            serde_json::json!({}),
        );

        let screen = screen(&app, 80, 30);
        assert!(!shows(&screen, "~~~"));
        assert!(shows(&screen, "•"));
    }

    #[test]
    fn an_option_label_with_an_unclosed_fence_renders() {
        let app = app_with_fields(
            serde_json::json!({}),
            serde_json::json!({}),
            serde_json::json!({"label": UNCLOSED_FENCE_MARKDOWN}),
        );

        let screen = screen(&app, 80, 30);
        assert!(!shows(&screen, "~~~"));
        assert!(shows(&screen, "•"));
    }

    #[test]
    fn an_option_description_with_an_unclosed_fence_renders() {
        let app = app_with_fields(
            serde_json::json!({}),
            serde_json::json!({}),
            serde_json::json!({"description": UNCLOSED_FENCE_MARKDOWN}),
        );

        let screen = screen(&app, 80, 30);
        assert!(!shows(&screen, "~~~"));
        assert!(shows(&screen, "•"));
    }

    fn keys(app: &mut App, keys: &str) {
        for c in keys.chars() {
            app.handle(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
    }

    fn special(app: &mut App, code: KeyCode) {
        app.handle(KeyEvent::new(code, KeyModifiers::NONE));
    }

    fn screen(app: &App, width: u16, height: u16) -> TestBackend {
        screen_of_queue(app, "default", width, height)
    }

    /// The screen with the question's text no wider than `reading`.
    fn screen_reading(app: &App, reading: ReadingWidth, width: u16, height: u16) -> TestBackend {
        screen_in(
            app,
            &mut View::for_tests("default", PaneLayout::Auto, Images::half_blocks())
                .reading_width(reading),
            width,
            height,
        )
    }

    /// The columns each reading width lets the question's text take, `None`
    /// for the whole width.
    const READING_WIDTHS: [(ReadingWidth, Option<u16>); 4] = [
        (ReadingWidth::Columns80, Some(80)),
        (ReadingWidth::Columns100, Some(100)),
        (ReadingWidth::Columns120, Some(120)),
        (ReadingWidth::Full, None),
    ];

    fn screen_of_queue(app: &App, queue: &str, width: u16, height: u16) -> TestBackend {
        screen_in(
            app,
            &mut View::for_tests(queue, PaneLayout::Auto, Images::half_blocks()),
            width,
            height,
        )
    }

    /// Draws `app` with `view`, then hands it what the draw showed of the
    /// pane, as the run loop does after each frame.
    fn screen_handing_on_pane(
        app: &mut App,
        view: &mut View,
        width: u16,
        height: u16,
    ) -> TestBackend {
        let (backend, drawn) = measured_in(app, view, width, height);
        if let Some(page) = drawn.pane_page {
            app.set_pane_page(page);
        }
        backend
    }

    /// The screen drawn with `view`, which keeps what it remembers for the
    /// next draw.
    fn screen_in(app: &App, view: &mut View, width: u16, height: u16) -> TestBackend {
        measured_in(app, view, width, height).0
    }

    /// The screen drawn with `view`, and what the draw measured.
    fn measured_in(app: &App, view: &mut View, width: u16, height: u16) -> (TestBackend, Drawn) {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("test terminal");
        let mut drawn = Drawn::default();
        terminal
            .draw(|frame| drawn = draw(frame, app, view))
            .expect("draws");
        (terminal.backend().clone(), drawn)
    }

    fn title_line(backend: &TestBackend) -> String {
        row(backend.buffer(), 0)
    }

    // -----------------------------------------------------------------
    // Sizes
    // -----------------------------------------------------------------

    #[test]
    fn the_intro_shows_under_the_title_as_far_as_there_is_room() {
        let long_intro = RELEASE.replace(
            "Three decisions before the release. Skip what you cannot decide `yet`.",
            "Three decisions before the release. Skip what you cannot decide `yet`. \
             The **channels** question takes several answers, and the highlights \
             line goes into the release notes as it is typed, so write it the way \
             it should read on the blog. Nothing is published before you submit.",
        );
        let app = app(&[("release", &long_intro)]);

        for (width, height) in [(60, 15), (80, 24)] {
            insta::assert_snapshot!(
                format!("intro_{width}x{height}"),
                screen(&app, width, height)
            );
        }
    }

    /// The release session with a title and an intro that run far past the
    /// reading width.
    fn long_header() -> App {
        let session = RELEASE
            .replace(
                r#""title": "Release 0.2.0""#,
                r#""title": "Release 0.2.0 of the queue watcher, the new session format and the reworked review tab with its note field and the layout that keeps questions readable""#,
            )
            .replace(
                "Three decisions before the release. Skip what you cannot decide `yet`.",
                &"Three decisions before the release, each with its own question. ".repeat(4),
            );
        app(&[("release", &session)])
    }

    #[test]
    fn the_header_wraps_at_the_reading_width_and_the_tab_bar_does_not() {
        let backend = screen(&long_header(), 160, 30);
        let lines = test_support::rows(backend.buffer());

        // The `from` line and the intro's two lines.
        for (row, line) in lines.iter().enumerate().take(4).skip(1) {
            let used = line.trim_end().chars().count();
            assert!(used <= 101, "header row {row} ends at {used}:\n{backend}");
        }
        // The title stops where the header's text does, and the count
        // stands at the right end of the whole bar.
        let title_end = lines[0].find('…').expect("the title is cut");
        assert_eq!(lines[0][..title_end].chars().count(), 100, "{backend}");
        assert!(lines[0].ends_with("default · 1 waiting "), "{backend}");
        insta::assert_snapshot!("header_wrapped_160x30", backend);

        let questions: Vec<String> = (1..=20)
            .map(|n| format!(r#"{{"id": "question-{n}", "text": "?", "kind": "text"}}"#))
            .collect();
        let many_tabs = app(&[(
            "tabs",
            &format!(r#"{{"asqr": 2, "questions": [{}]}}"#, questions.join(",")),
        )]);
        let tab_bar = test_support::rows(screen(&many_tabs, 160, 30).buffer())[2].clone();
        assert!(
            tab_bar.trim_end().chars().count() > 150,
            "the tab bar uses the full width: {tab_bar}"
        );
    }

    #[test]
    fn a_long_intro_takes_two_lines_and_ends_in_more() {
        let backend = screen(&long_header(), 80, 24);
        let buf = backend.buffer();

        // The release session keeps its `from`, which takes the first
        // line under the title.
        assert_eq!(row(buf, 1), "       from release script", "{backend}");
        assert!(
            row(buf, 2).starts_with("       Three decisions"),
            "{backend}"
        );
        assert!(row(buf, 3).ends_with("… i: more"), "{backend}");
        assert_eq!(row(buf, 4), "", "{backend}");
        assert!(row(buf, 5).contains("Go?"), "{backend}");
    }

    /// The release session under `title`.
    fn titled(title: &str) -> App {
        let session = RELEASE.replace(
            r#""title": "Release 0.2.0""#,
            &format!(r#""title": {title:?}"#),
        );
        app(&[("release", &session)])
    }

    #[test]
    fn the_title_bar_names_the_session_beside_asqr() {
        let backend = screen(&app(&[("release", RELEASE)]), 80, 24);
        let buf = backend.buffer();

        // ` asqr` and two blanks put the title in column 7, where the lines
        // under it start; the queue and the count end a column before the
        // edge, as the bar starts a column after it.
        assert_eq!(
            test_support::rows(buf)[0],
            format!(" asqr  Release 0.2.0{}default · 1 waiting ", " ".repeat(40))
        );
        assert_eq!(look_at(buf, "asqr"), (Color::Cyan, Modifier::BOLD));
        assert_eq!(look_at(buf, "Release"), (Color::Reset, Modifier::BOLD));
        assert_eq!(look_at(buf, "default"), (Color::Reset, Modifier::DIM));
        assert_eq!(look_at(buf, "1 waiting"), (Color::Reset, Modifier::DIM));
        assert!(
            (0..80).all(|x| !buf[(x, 0)].modifier.contains(Modifier::REVERSED)),
            "{backend}"
        );
    }

    #[test]
    fn a_long_title_drops_the_queue_then_ends_in_an_ellipsis() {
        // At 80 columns ` asqr  `, the title, two blanks and
        // `default · 1 waiting ` take 7 + 51 + 2 + 20 = 80 columns.
        let fits = "a".repeat(51);
        let row = title_line(&screen(&titled(&fits), 80, 24));
        assert!(row.ends_with("default · 1 waiting"), "{row}");
        assert!(row.contains(&fits), "{row}");

        let queue_goes = "a".repeat(52);
        let row = title_line(&screen(&titled(&queue_goes), 80, 24));
        assert!(!row.contains("default"), "{row}");
        assert!(
            row.ends_with(&format!("{queue_goes}{}1 waiting", " ".repeat(11))),
            "{row}"
        );

        // Without the queue the title gets what the count leaves, 61
        // columns, and is cut there.
        let row = title_line(&screen(&long_header(), 80, 24));
        let title = row[" asqr  ".len()..].split("  ").next().expect("a title");
        assert_eq!(title.chars().count(), 61, "{row}");
        assert!(title.ends_with('…'), "{row}");
        assert!(row.ends_with(" 1 waiting"), "{row}");
    }

    #[test]
    fn from_follows_and_the_intro_hang_under_the_title() {
        let backend = screen(&app(&[("batch", EXAMPLE)]), 110, 32);
        let buf = backend.buffer();

        assert_eq!(
            row(buf, 1),
            "       from claude-code, torchsnap mascots · follows alt-rework-3-batch-00",
            "{backend}"
        );
        assert_eq!(look_at(buf, "from claude"), (Color::Reset, Modifier::DIM));
        assert_eq!(
            row(buf, 2),
            "       Pick the best line per mascot. More sends it back with new variations.",
            "{backend}"
        );
        assert_eq!(look_at(buf, "Pick"), (Color::Reset, Modifier::empty()));
        assert_eq!(row(buf, 3), "", "{backend}");
        assert!(row(buf, 4).contains("☐ 301"), "{backend}");
    }

    #[test]
    fn a_session_that_continues_a_draft_says_so_under_from_and_follows() {
        let session: Session = serde_json::from_str(EXAMPLE).expect("example parses");
        let mut draft = crate::format::SessionResult::draft("batch", "", Vec::new());
        draft.carried_from = Some(crate::format::CarriedFrom {
            id: "alt-rework-3-batch-00".into(),
            title: Some("Alt rework 3, batch 0".into()),
        });
        let mut app = App::default();
        app.add(SessionState::new("batch", session, Some(&draft)));

        let backend = screen(&app, 110, 32);
        let buf = backend.buffer();

        assert_eq!(
            row(buf, 2),
            r#"       continues your draft of "Alt rework 3, batch 0""#,
            "{backend}"
        );
        assert_eq!(look_at(buf, "continues"), (Color::Reset, Modifier::DIM));
    }

    /// A follow-up whose title and `from` are too long to share a line
    /// with its `follows` id at 80 columns, with an intro of three lines
    /// at that width and a question with code as its context: the session
    /// that showed the context pane only as a hint at 80×24.
    fn follow_up() -> App {
        let json = serde_json::json!({
            "asqr": 2,
            "title": "Review the retry change, round 2",
            "intro": "Second round on retrying failed requests in the fetcher. The backoff now stops at two seconds and the README section from round one is in. Three points are still open.",
            "from": "claude-code, fetcher retries",
            "follows": "01M51VZTB20Y36XSFZ43GMZMZF",
            "questions": [{"id": "merge", "header": "Merge?", "text": "Merge the change?", "kind": "single",
                "context": [{"type": "code", "title": "fetch.rs",
                             "content": "pub fn fetch(url: &str) -> Response {\n    retry(|| get(url))\n}\n"}],
                "options": [{"id": "yes", "label": "Merge"}, {"id": "no", "label": "Not yet"}]}]
        });
        app(&[("round-2", &json.to_string())])
    }

    #[test]
    fn a_follow_up_at_80x24_keeps_its_context_pane() {
        let backend = screen(&follow_up(), 80, 24);
        let buf = backend.buffer();
        let text = backend.to_string();

        assert!(row(buf, 1).starts_with("       from"), "{backend}");
        // The rule under the tab bar on row 6 leaves the tab 15 rows, the
        // fewest a context pane below the question needs.
        assert!(row(buf, 6).contains('━'), "{backend}");
        assert!(text.contains("1 pub fn fetch"), "{backend}");
        assert!(!text.contains("▸ code: fetch.rs"), "{backend}");
    }

    #[test]
    fn the_header_gives_way_to_the_context_pane_row_by_row() {
        let app = follow_up();
        let header = |backend: &TestBackend| {
            let buf = backend.buffer();
            assert!(row(buf, 1).starts_with("       from "), "{backend}");
            assert!(row(buf, 2).starts_with("       Second round"), "{backend}");
        };

        // First the blank line goes.
        let backend = screen(&app, 80, 23);
        header(&backend);
        assert!(row(backend.buffer(), 4).contains("Merge?"), "{backend}");
        assert!(backend.to_string().contains("1 pub fn fetch"), "{backend}");

        // Then the intro's second line.
        let backend = screen(&app, 80, 22);
        header(&backend);
        assert!(row(backend.buffer(), 2).ends_with("… i: more"), "{backend}");
        assert!(row(backend.buffer(), 3).contains("Merge?"), "{backend}");
        assert!(backend.to_string().contains("1 pub fn fetch"), "{backend}");

        // The `from` line and one line of the intro stay, and the tab's
        // 14 rows leave the context its hint.
        let backend = screen(&app, 80, 21);
        header(&backend);
        assert!(row(backend.buffer(), 3).contains("Merge?"), "{backend}");
        assert!(
            backend.to_string().contains("▸ code: fetch.rs"),
            "{backend}"
        );
    }

    #[test]
    fn a_session_without_header_text_has_only_the_blank_line() {
        let json = r#"{"asqr": 2, "questions": [{"id": "q", "text": "?", "kind": "text"}]}"#;
        let app = app(&[("bare", json)]);

        let backend = screen(&app, 80, 24);
        assert_eq!(row(backend.buffer(), 1), "", "{backend}");
        assert!(row(backend.buffer(), 2).contains("☐ q"), "{backend}");

        // On the smallest screen the blank line goes as well.
        let backend = screen(&app, 60, 15);
        assert!(row(backend.buffer(), 1).contains("☐ q"), "{backend}");
    }

    /// A session whose intro takes far more lines than a 60×15 screen.
    fn longer_intro() -> App {
        let intro = (1..=8)
            .map(|round| {
                format!(
                    "- Round {round} asked about the **queue watcher** and the review tab, \
                     and the answers went into the plan."
                )
            })
            .collect::<Vec<_>>()
            .join("\\n");
        app(&[(
            "release",
            &RELEASE.replace(
                "Three decisions before the release. Skip what you cannot decide `yet`.",
                &intro,
            ),
        )])
    }

    /// Draws `app` with `view`, then hands the app what the intro overlay
    /// showed, as the running app does after every draw.
    fn drawn(app: &mut App, view: &mut View, width: u16, height: u16) -> TestBackend {
        let (backend, drawn) = measured_in(app, view, width, height);
        if let Some(page) = drawn.intro_page {
            app.set_intro_page(page);
        }
        if let Some(cut) = drawn.row_cut {
            app.set_row_cut(cut);
        }
        app.set_field_shape(drawn.field_shape);
        backend
    }

    #[test]
    fn i_shows_the_whole_intro_and_scrolls_it_on_a_small_screen() {
        let mut app = longer_intro();
        let mut view = View::for_tests("default", PaneLayout::Auto, Images::half_blocks());
        keys(&mut app, "i");
        insta::assert_snapshot!("intro_overlay_top", drawn(&mut app, &mut view, 60, 15));

        keys(&mut app, "jjj");
        insta::assert_snapshot!("intro_overlay_scrolled", drawn(&mut app, &mut view, 60, 15));

        keys(&mut app, "G");
        insta::assert_snapshot!("intro_overlay_end", drawn(&mut app, &mut view, 60, 15));

        keys(&mut app, "i");
        let (backend, closed) = measured_in(&app, &mut view, 60, 15);
        assert!(!backend.to_string().contains("Intro"), "{backend}");
        assert_eq!(closed.intro_page, Some(Extent::default()));
    }

    #[test]
    fn an_intro_that_fits_shows_without_a_position() {
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "i");
        insta::assert_snapshot!(screen(&app, 80, 24));
    }

    #[test]
    fn a_question_adapts_to_every_terminal_size() {
        let app = app(&[("release", RELEASE)]);
        for (width, height) in [(60, 15), (80, 24), (120, 40), (200, 50)] {
            insta::assert_snapshot!(
                format!("question_{width}x{height}"),
                screen(&app, width, height)
            );
        }
    }

    /// An info item with a table of results in its context, then a
    /// question.
    const WITH_INFO: &str = r#"{"asqr": 2, "title": "Release 0.3.0",
        "intro": "The checks so far, then one decision.",
        "questions": [
        {"id": "checks", "header": "Checks", "kind": "info",
         "text": "All checks passed. Two flaky tests passed on a retry:\n\n- `fetch::retries_on_timeout`\n- `queue::drops_in_order`",
         "context": [{"type": "markdown", "title": "Results",
                      "content": "| suite | result |\n|---|---|\n| unit | 1210 passed |\n| cli | 19 passed |\n| pty | 18 passed |\n"}]},
        {"id": "go", "header": "Go?", "text": "Publish 0.3.0 now?", "kind": "single",
         "options": [{"id": "yes", "label": "Publish now"}, {"id": "later", "label": "Later"}]}]}"#;

    #[test]
    fn an_info_item_shows_its_text_and_context_and_a_row_to_move_on() {
        let app = app(&[("release", WITH_INFO)]);

        insta::assert_snapshot!("info_item_80x24", screen(&app, 80, 24));
        insta::assert_snapshot!("info_item_120x30", screen(&app, 120, 30));
    }

    #[test]
    fn the_review_marks_an_info_item_and_shows_only_its_note() {
        let mut app = app(&[("release", WITH_INFO)]);
        keys(&mut app, "nlooks good");
        special(&mut app, KeyCode::Enter);
        keys(&mut app, "ll");

        insta::assert_snapshot!("review_with_info_item_80x24", screen(&app, 80, 24));
    }

    #[test]
    fn the_review_shows_labels_and_text_cut_to_the_line() {
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "223");
        special(&mut app, KeyCode::Enter);
        keys(
            &mut app,
            "Queue scans are faster and the review shows what you picked",
        );
        special(&mut app, KeyCode::Enter);

        insta::assert_snapshot!(screen(&app, 60, 15));
    }

    #[test]
    fn the_review_adapts_to_every_terminal_size() {
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "ll");
        special(&mut app, KeyCode::Esc);
        keys(&mut app, "l");
        for (width, height) in [(60, 15), (100, 30)] {
            insta::assert_snapshot!(
                format!("review_{width}x{height}"),
                screen(&app, width, height)
            );
        }
    }

    #[test]
    fn a_small_screen_keeps_the_cursor_row_in_view() {
        let options: Vec<String> = (1..=12)
            .map(|n| format!(r#"{{"id": "o{n}", "label": "Option {n}", "description": "What option {n} means."}}"#))
            .collect();
        let json = format!(
            r#"{{"asqr": 2, "questions": [{{"id": "q", "text": "Which one?", "kind": "single", "custom": true,
                "options": [{}]}}]}}"#,
            options.join(",")
        );
        let mut app = app(&[("many", &json)]);
        for _ in 0..12 {
            special(&mut app, KeyCode::Down);
        }
        insta::assert_snapshot!(screen(&app, 60, 15));

        // A wrapped own answer counts with all its lines.
        keys(&mut app, LONG_OWN_ANSWER);
        insta::assert_snapshot!("cursor_row_wrapped_typed", screen(&app, 60, 15));
        special(&mut app, KeyCode::Esc);
        insta::assert_snapshot!("cursor_row_wrapped_left", screen(&app, 60, 15));
    }

    #[test]
    fn a_long_session_scrolls_the_tab_bar_to_the_current_tab() {
        let questions: Vec<String> = (1..=40)
            .map(|n| format!(r#"{{"id": "q{n}", "text": "Question {n}?", "kind": "single", "options": [{{"id": "a", "label": "A"}}]}}"#))
            .collect();
        let json = format!(r#"{{"asqr": 2, "questions": [{}]}}"#, questions.join(","));
        let mut app = app(&[("long", &json)]);
        for _ in 0..30 {
            special(&mut app, KeyCode::Right);
        }
        insta::assert_snapshot!(screen(&app, 80, 16));
    }

    #[test]
    fn narrow_screens_put_descriptions_below_the_label() {
        let json = r#"{"asqr": 2, "questions": [{"id": "q", "text": "Which approach?", "kind": "single",
            "options": [
                {"id": "a", "label": "Rewrite the parser from scratch", "description": "Cleanest result, takes the longest."},
                {"id": "b", "label": "Patch the tokenizer", "description": "Quick, but the grammar stays odd."}]}]}"#;
        let app = app(&[("approach", json)]);

        insta::assert_snapshot!("descriptions_below_60x15", screen(&app, 60, 15));
        insta::assert_snapshot!("descriptions_beside_120x15", screen(&app, 120, 15));
    }

    #[test]
    fn an_option_with_an_empty_description_still_shows() {
        let json = r#"{"asqr": 2, "questions": [{"id": "q", "text": "Which one?", "kind": "single",
            "options": [
                {"id": "a", "label": "Alpha option", "description": ""},
                {"id": "b", "label": "Beta option", "description": "   "},
                {"id": "c", "label": "Gamma option", "description": "Has a description."}]}]}"#;
        let app = app(&[("probe", json)]);

        let text = format!("{:?}", screen(&app, 120, 20));
        assert!(text.contains("Gamma option"), "control option shows");
        assert!(
            text.contains("Alpha option"),
            "option with empty description shows"
        );
        assert!(
            text.contains("Beta option"),
            "option with blank description shows"
        );
    }

    // -----------------------------------------------------------------
    // Markdown in the intro, question texts and option descriptions
    // -----------------------------------------------------------------

    /// A session with `intro` and one question of `text`, whose first
    /// option is labelled `label` and described by `description`.
    fn markdown_session(intro: &str, text: &str, label: &str, description: &str) -> App {
        let json = serde_json::json!({
            "asqr": 2,
            "title": "Markdown",
            "intro": intro,
            "questions": [{"id": "q", "text": text, "kind": "single", "options": [
                {"id": "a", "label": label, "description": description},
                {"id": "b", "label": "Beta"}
            ]}]
        });
        app(&[("markdown", &json.to_string())])
    }

    const PLAN: &str = "## Plan\n\nRun `cargo test` **now**, see [docs](https://example.com).\n\n> Quoted\n\n```rust\nlet x = 1;\n```";

    #[test]
    fn a_question_text_renders_full_markdown_in_patines_styles() {
        let backend = screen(&markdown_session("Intro", PLAN, "Alpha", ""), 100, 30);
        let buffer = backend.buffer();
        let text = backend.to_string();

        for source in ["##", "**", "```", "[docs]", "> Quoted"] {
            assert!(!text.contains(source), "{source} shows:\n{backend}");
        }
        let heading = find(backend.buffer(), "Plan");
        assert!(
            buffer[heading]
                .modifier
                .contains(Modifier::BOLD | Modifier::UNDERLINED),
            "a level-two heading"
        );
        let code = find(backend.buffer(), "cargo test");
        assert_eq!(buffer[code].fg, Color::Indexed(3), "inline code in yellow");
        assert!(
            !buffer[code].modifier.contains(Modifier::REVERSED),
            "inline code is not reversed"
        );
        assert!(
            buffer[find(backend.buffer(), "now")]
                .modifier
                .contains(Modifier::BOLD)
        );
        assert!(
            buffer[find(backend.buffer(), "docs")]
                .modifier
                .contains(Modifier::UNDERLINED)
        );
        assert!(
            buffer[find(backend.buffer(), "(https://example.com)")]
                .modifier
                .contains(Modifier::DIM)
        );
        let (x, y) = find(backend.buffer(), "│ Quoted");
        assert_eq!(
            (buffer[(x, y)].fg, buffer[(x, y)].modifier),
            (Color::Indexed(4), Modifier::empty()),
            "the bar in blue"
        );
        assert_eq!(
            buffer[(x + 2, y)].modifier,
            Modifier::empty(),
            "the quoted text upright and not dim"
        );
        let (x, y) = find(backend.buffer(), "let x = 1;");
        assert_eq!(x, 3, "the block is indented by two after the margin");
        assert_eq!(
            buffer[(x, y)].fg,
            Color::Indexed(5),
            "a highlighted keyword"
        );
    }

    #[test]
    fn a_wide_code_line_in_a_question_wraps_behind_a_marker() {
        let code = "let total = first + second + third + fourth + fifth + sixth + seventh;";
        let backend = screen(
            &markdown_session("Intro", &format!("```\n{code}\n```"), "Alpha", ""),
            60,
            24,
        );
        let buffer = backend.buffer();

        let (x, y) = find(backend.buffer(), "let total");
        assert_eq!(x, 3);
        let first = &test_support::rows(backend.buffer())[usize::from(y)];
        let second = &test_support::rows(backend.buffer())[usize::from(y) + 1];
        assert!(second.starts_with("   ↪ "), "{backend}");
        assert!(
            buffer[(3, y + 1)].modifier.contains(Modifier::DIM),
            "the marker"
        );
        let shown = format!(
            "{}{}",
            first[3..].trim_end(),
            second["   ↪ ".len()..].trim_end()
        );
        assert_eq!(shown, code, "nothing is cut:\n{backend}");
        assert!(!backend.to_string().contains('›'), "{backend}");
    }

    #[test]
    fn the_intro_is_in_the_text_colour_over_its_markdown_styles() {
        let app = markdown_session("Round **two** of `layout`.", "Which?", "Alpha", "");
        let backend = screen(&app, 80, 24);
        let buffer = backend.buffer();

        let two = find(backend.buffer(), "two");
        assert_eq!(buffer[two].modifier, Modifier::BOLD, "{backend}");
        let layout = find(backend.buffer(), "layout");
        assert_eq!(buffer[layout].fg, Color::Indexed(3));
        assert!(!buffer[layout].modifier.contains(Modifier::DIM));
        assert!(!backend.to_string().contains('`'), "{backend}");
    }

    #[test]
    fn the_intro_overlay_shows_the_markdown_styles_without_dim() {
        let mut app = markdown_session("Round **two** of `layout`.", "Which?", "Alpha", "");
        keys(&mut app, "i");
        let backend = screen(&app, 80, 24);
        let buffer = backend.buffer();

        let (_, y) = find(backend.buffer(), "│ Round two");
        let two = find_from(backend.buffer(), y, "two");
        assert!(buffer[two].modifier.contains(Modifier::BOLD), "{backend}");
        assert!(!buffer[two].modifier.contains(Modifier::DIM), "{backend}");
        let (layout, _) = find_from(backend.buffer(), y, "layout");
        assert_eq!(buffer[(layout, y)].fg, Color::Indexed(3));
    }

    const STEPS: &str = "Keeps **all** of it:\n\n- `first` step\n- second step";

    #[test]
    fn a_description_beside_its_label_renders_markdown_under_its_own_start() {
        let backend = screen(
            &markdown_session("Intro", "Which?", "Alpha", STEPS),
            120,
            20,
        );
        let buffer = backend.buffer();
        let lines = test_support::rows(backend.buffer());

        // The margin, then "❯ ( ) 1. Alpha" and two blanks.
        let (x, y) = find(backend.buffer(), "Keeps all of it:");
        assert_eq!(x, 17, "{backend}");
        assert!(
            lines[usize::from(y)].contains("Alpha"),
            "on the label's row"
        );
        assert!(
            buffer[find(backend.buffer(), "all")]
                .modifier
                .contains(Modifier::BOLD)
        );
        assert_eq!(
            find(backend.buffer(), "• first step"),
            (17, y + 2),
            "{backend}"
        );
        assert_eq!(
            find(backend.buffer(), "• second step"),
            (17, y + 3),
            "{backend}"
        );
        assert_eq!(buffer[(19, y + 2)].fg, Color::Indexed(3), "inline code");
        assert!(lines[usize::from(y) + 4].contains("Beta"), "{backend}");
    }

    #[test]
    fn a_description_below_its_label_renders_markdown_from_column_six() {
        let label = "Rewrite the parser from scratch, every part of it";
        let backend = screen(&markdown_session("Intro", "Which?", label, STEPS), 60, 24);

        let (_, label_row) = find(backend.buffer(), label);
        assert_eq!(
            find(backend.buffer(), "Keeps all of it:"),
            (7, label_row + 1),
            "{backend}"
        );
        assert_eq!(
            find(backend.buffer(), "• first step"),
            (7, label_row + 3),
            "{backend}"
        );
    }

    #[test]
    fn a_wide_code_line_in_a_description_wraps_inside_the_description_column() {
        let description = format!("```\n{}\n```", "word ".repeat(30));
        let backend = screen(
            &markdown_session("Intro", "Which?", "Alpha", &description),
            120,
            20,
        );

        let (x, y) = find(backend.buffer(), "word word");
        assert_eq!(x, 19, "the block's indent inside the description column");
        assert_eq!(
            find_from(backend.buffer(), y + 1, "↪"),
            (19, y + 1),
            "{backend}"
        );
        assert!(!backend.to_string().contains('›'), "{backend}");
    }

    #[test]
    fn single_newlines_break_and_raw_html_shows_as_written() {
        let text = "First line\nsecond line, which returns a Vec<String>\n\n<details>\nmore\n</details>\n\n- an item\n  that goes on";
        let description = "Short.\nKeeps <b>tags</b>.";
        let app = markdown_session("One\ntwo", text, "Alpha", description);

        insta::assert_snapshot!("newlines_and_html_80x24", screen(&app, 80, 24));
    }

    // -----------------------------------------------------------------
    // Option labels
    // -----------------------------------------------------------------

    /// A label as long as a review remark, which the fields' Markdown
    /// wraps at every width asqr supports.
    const LONG_LABEL: &str = "The retry loop in fetch never gives up after a timeout, \
        so a server that stops answering keeps the whole queue waiting until someone \
        kills the process by hand, and the log only says that a request was sent again.";

    /// A single question: "Short" and then `label`, both
    /// with a description.
    fn long_label_app(label: &str) -> App {
        let json = serde_json::json!({
            "asqr": 2,
            "questions": [{"id": "q", "text": "Which remark do you agree with?", "kind": "single",
                "options": [
                    {"id": "a", "label": "Short", "description": "A short one."},
                    {"id": "b", "label": label, "description": "The long one."}
                ]}]
        });
        app(&[("labels", &json.to_string())])
    }

    /// The text of `backend` with every run of blanks and line ends made
    /// one blank, so wrapped text reads as one line.
    fn flowing(backend: &TestBackend) -> String {
        test_support::rows(backend.buffer())
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn a_long_label_wraps_under_its_start_and_shows_in_full() {
        let mut app = long_label_app(LONG_LABEL);
        special(&mut app, KeyCode::Down);

        for (width, height) in [(80, 24), (60, 15)] {
            let backend = screen(&app, width, height);
            assert!(
                flowing(&backend).contains(&format!("2. {LONG_LABEL} The long one.")),
                "{width}x{height}:\n{backend}"
            );
            let (_, label) = find(backend.buffer(), "( ) 2.");
            let next = row(backend.buffer(), label + 1);
            assert_eq!(
                next.len() - next.trim_start().len(),
                10,
                "the label's next line starts under its start, {width}x{height}:\n{backend}"
            );
            let (x, described) = find(backend.buffer(), "The long one.");
            assert_eq!(x, 7, "{width}x{height}:\n{backend}");
            assert!(
                row(backend.buffer(), described - 1).ends_with("again."),
                "the description follows the label's last line, {width}x{height}:\n{backend}"
            );
            insta::assert_snapshot!(format!("long_label_{width}x{height}"), backend);
        }
    }

    #[test]
    fn a_label_renders_its_markdown() {
        let mut app = long_label_app("Keep `retry` as *is*");
        let backend = screen(&app, 80, 24);
        let buffer = backend.buffer();

        let text = backend.to_string();
        assert!(!text.contains('`') && !text.contains('*'), "{backend}");
        let retry = &buffer[find(buffer, "retry")];
        assert_eq!(retry.fg, Color::Indexed(3), "inline code in yellow");
        assert!(retry.modifier.contains(Modifier::BOLD), "{backend}");
        let (x, y) = find(buffer, "as is");
        assert_eq!(
            buffer[(x + 3, y)].modifier,
            Modifier::ITALIC | Modifier::BOLD,
            "emphasis inside the bold label"
        );
        insta::assert_snapshot!("markdown_label_80x24", backend);

        special(&mut app, KeyCode::Down);
        let backend = screen(&app, 80, 24);
        assert_eq!(
            look_at(backend.buffer(), "retry"),
            (Color::Yellow, Modifier::REVERSED | Modifier::BOLD),
            "under the fill the code is one colour with the row"
        );
    }

    #[test]
    fn the_review_renders_a_labels_markdown_and_cuts_it_to_the_line() {
        let label = format!("Keep `retry` as *is*, {}", "and more ".repeat(8));
        let mut app = long_label_app(&label);
        special(&mut app, KeyCode::Down);
        special(&mut app, KeyCode::Enter);
        let backend = screen(&app, 60, 15);
        let buffer = backend.buffer();

        let (_, y) = find(buffer, "☒ q  Keep retry as is, and more");
        assert!(row(buffer, y).ends_with('…'), "{backend}");
        assert!(!backend.to_string().contains('`'), "{backend}");
        assert_eq!(
            look_at(buffer, "retry"),
            (Color::Indexed(3), Modifier::DIM),
            "the code's yellow, dim like the summary"
        );
        insta::assert_snapshot!("review_markdown_label_60x15", backend);
    }

    #[test]
    fn a_label_of_two_lines_moves_the_descriptions_below() {
        let json = r#"{"asqr": 2, "questions": [{"id": "q", "text": "Which one?", "kind": "single",
            "options": [
                {"id": "a", "label": "Short\nsecond line"},
                {"id": "b", "label": "Beta", "description": "Described here."}]}]}"#;
        let backend = screen(&app(&[("lines", json)]), 80, 24);

        let (_, beta) = find(backend.buffer(), "( ) 2. Beta");
        assert_eq!(
            find(backend.buffer(), "Described here."),
            (7, beta + 1),
            "{backend}"
        );
    }

    #[test]
    fn a_label_taller_than_the_question_shows_its_first_line_whole() {
        let label = [LONG_LABEL; 3].join(" ");
        let json = serde_json::json!({
            "asqr": 2,
            "questions": [{"id": "q", "text": "Which one?", "kind": "single",
                "options": [{"id": "a", "label": label}]}]
        });
        let backend = screen(&app(&[("tall", &json.to_string())]), 60, 15);

        let (_, start) = find(backend.buffer(), "❯ ( ) 1. The retry loop");
        assert!(
            row(backend.buffer(), start).ends_with("gives up after a"),
            "no marker covers the end of the label's first line:\n{backend}"
        );
        assert!(
            row(backend.buffer(), 12).contains("↓ more"),
            "the rest of the label lies below the area:\n{backend}"
        );
        assert_eq!(
            start, 4,
            "the line above the option tops the area:\n{backend}"
        );
        insta::assert_snapshot!("tall_label_60x15", backend);
    }

    /// One question at 60×15: `text` above two options, the first of them
    /// labelled `label`, with a note when `note`.
    fn small_question(text: &str, label: &str, note: bool) -> App {
        let json = serde_json::json!({
            "asqr": 2,
            "questions": [{"id": "q", "text": text, "kind": "single", "note": note,
                "options": [{"id": "a", "label": label}, {"id": "b", "label": "Other"}]}]
        });
        app(&[("tall", &json.to_string())])
    }

    /// Presses `code` `times` times on `app`, drawing at 60×15 before each
    /// key as the running app does, and returns the screen after the last.
    fn pressed(app: &mut App, view: &mut View, code: KeyCode, times: usize) -> TestBackend {
        for _ in 0..times {
            drawn(app, view, 60, 15);
            special(app, code);
        }
        drawn(app, view, 60, 15)
    }

    #[test]
    fn a_tall_label_scrolls_line_by_line() {
        let mut app = small_question("Which one?", &[LONG_LABEL; 3].join(" "), false);
        let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks());

        let backend = pressed(&mut app, &mut view, KeyCode::Down, 2);

        assert_eq!(app.active().expect("waiting").row(), 0, "{backend}");
        insta::assert_snapshot!("tall_label_scrolled_60x15", backend);
    }

    #[test]
    fn a_long_question_text_scrolls_back_to_its_start() {
        let text = format!("Start of the text. {}", LONG_LABEL.repeat(4));
        let mut app = small_question(&text, "Short", false);
        let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks());
        let at_rest = drawn(&mut app, &mut view, 60, 15);
        assert!(
            !at_rest.to_string().contains("Start of the text"),
            "{at_rest}"
        );

        let backend = pressed(&mut app, &mut view, KeyCode::Up, 20);

        assert!(
            row(backend.buffer(), 3).starts_with(" Start of the text"),
            "{backend}"
        );
        insta::assert_snapshot!("long_question_text_scrolled_60x15", backend);
    }

    #[test]
    fn opening_the_note_after_scrolling_into_the_text_shows_the_note() {
        let text = format!("Start of the text. {}", LONG_LABEL.repeat(4));
        let mut app = small_question(&text, "Short", true);
        let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks());
        pressed(&mut app, &mut view, KeyCode::Up, 20);

        keys(&mut app, "n");
        let backend = drawn(&mut app, &mut view, 60, 15);

        assert!(backend.to_string().contains("Notes:"), "{backend}");
    }

    #[test]
    fn a_note_taller_than_the_area_keeps_its_cursor_in_view_on_a_tall_option() {
        let mut app = small_question("Which one?", &[LONG_LABEL; 3].join(" "), true);
        let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks());
        keys(&mut app, "n");
        type_lines(&mut app, &mut view, 60, 15, 20);

        let backend = drawn(&mut app, &mut view, 60, 15);
        let (_, y) = find(backend.buffer(), "line 20");
        assert!((3..13).contains(&y), "{backend}");
    }

    #[test]
    fn an_escaped_review_note_reached_from_below_shows_its_start() {
        let mut app = small_question("Which one?", "Short", false);
        let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks());
        keys(&mut app, "l");
        special(&mut app, KeyCode::Down);
        type_lines(&mut app, &mut view, 60, 15, 20);
        special(&mut app, KeyCode::Down);
        drawn(&mut app, &mut view, 60, 15);
        special(&mut app, KeyCode::Up);
        drawn(&mut app, &mut view, 60, 15);
        special(&mut app, KeyCode::Esc);

        let backend = drawn(&mut app, &mut view, 60, 15);
        assert!(backend.to_string().contains("line 1 "), "{backend}");
    }

    #[test]
    fn a_question_with_an_image_placeholder_at_60_columns() {
        insta::assert_snapshot!(screen(&app(&[("batch", EXAMPLE)]), 60, 24));
    }

    #[test]
    fn a_small_terminal_says_what_it_needs() {
        insta::assert_snapshot!(screen(&App::default(), 40, 10));
    }

    #[test]
    fn an_empty_queue_says_so() {
        // 17 rows leave the main area 11; Talqi needs 26 of them.
        insta::assert_snapshot!(screen(&App::default(), 80, 17));
    }

    #[test]
    fn a_long_queue_path_gives_way_to_the_count() {
        let path = "/private/tmp/some/deeply/nested/scratch/directory/of/a/session/queue";
        let app = App::default();

        assert_eq!(
            title_line(&screen_of_queue(&app, path, 60, 15)),
            " asqr · queue: …/of/a/session/queue · 0 sessions waiting"
        );
        assert_eq!(
            title_line(&screen_of_queue(&app, &"x".repeat(80), 60, 15)),
            format!(" asqr · queue: …{} · 0 sessions waiting", "x".repeat(23)),
            "a name without separators is cut anywhere"
        );
        assert_eq!(
            title_line(&screen_of_queue(&app, "default", 60, 15)),
            " asqr · queue: default · 0 sessions waiting",
            "a title that fits stays as it is"
        );
    }

    /// The view of the queue `asqr-todos`, chosen with `--queue`.
    fn chosen_view<'a>() -> View<'a> {
        View::for_tests("asqr-todos", PaneLayout::Auto, Images::half_blocks()).chosen_queue(true)
    }

    #[test]
    fn a_chosen_queue_is_named_on_the_empty_queue() {
        let mut view = chosen_view();
        insta::assert_snapshot!(screen_in(&App::default(), &mut view, 80, 17));
    }

    /// A queue given by `--dir` shows its path absolute, with `~` for the
    /// home folder, in the title bar and the sentence both.
    #[test]
    fn a_dir_queue_path_is_named_on_the_empty_queue() {
        let mut view = View::for_tests(
            "~/projects/clients/.asqr",
            PaneLayout::Auto,
            Images::half_blocks(),
        )
        .chosen_queue(true);
        insta::assert_snapshot!(screen_in(&App::default(), &mut view, 80, 17));
    }

    /// The name takes no row of Talqi's: he shows from 32 rows for every
    /// queue, and below them the sentence names the queue alone.
    #[test]
    fn talqi_still_shows_from_32_rows_with_a_chosen_queue() {
        let first = "Nothing to answer in queue asqr-todos.";
        let next = "New sessions show up here as soon as they arrive.";

        let large = screen_in(&App::default(), &mut chosen_view(), 80, 32);
        let rect = emblem_rect(80, 32).expect("room for Talqi");
        assert_drawn(large.buffer(), Glyphs::Quadrant, false, rect);
        assert_eq!(find(large.buffer(), first).1, 27);
        assert_eq!(find(large.buffer(), next).1, 28);

        let small = screen_in(&App::default(), &mut chosen_view(), 80, 31);
        assert_eq!(emblem_rect(80, 31), None);
        let (_, top) = find(small.buffer(), first);
        assert_eq!(find(small.buffer(), next).1, top + 1);
    }

    #[test]
    fn the_queue_name_is_bold_without_colour_under_no_color() {
        let mut view = chosen_view().no_color(true);
        let backend = screen_in(&App::default(), &mut view, 80, 17);

        assert_eq!(
            look_at(backend.buffer(), "asqr-todos."),
            (Color::Reset, Modifier::BOLD)
        );
    }

    /// A path typed with a trailing slash, as shell completion leaves it,
    /// keeps its last component; only the slash at its end must not count
    /// as the place to cut.
    #[test]
    fn a_trailing_slash_keeps_the_last_component() {
        let last = "q".repeat(60);
        let shortened = shorten_from_left(&format!("/data/{last}/"), 55);

        assert_eq!(shortened, format!("…{}/", "q".repeat(53)));
    }

    #[test]
    fn a_view_names_its_queue_only_when_it_was_chosen() {
        let view = || View::for_tests("asqr-todos", PaneLayout::Auto, Images::half_blocks());

        assert_eq!(view().named_queue(), None);
        assert_eq!(view().chosen_queue(false).named_queue(), None);
        assert_eq!(view().chosen_queue(true).named_queue(), Some("asqr-todos"));
    }

    #[test]
    fn an_empty_queue_still_shows_notices() {
        let mut app = App::default();
        app.notice(
            Tone::Warning,
            "broken is invalid and was answered with an error: questions[0].min",
        );

        insta::assert_snapshot!(screen(&app, 80, 17));
    }

    /// Where Talqi stands on the empty queue of a screen of
    /// `width`×`height`: in the main area, below the title bar, an empty
    /// header row and the two rows of the tab bar, above the status line
    /// and the key bar.
    fn emblem_rect(width: u16, height: u16) -> Option<Rect> {
        emblem_screen_areas(Rect::new(0, 4, width, height - 6)).0
    }

    /// Checks that `buf` holds `template` at `rect`, as it is drawn into
    /// an empty buffer.
    fn assert_drawn(buf: &Buffer, glyphs: Glyphs, outline: bool, rect: Rect) {
        let mut expected = Buffer::empty(buf.area);
        glyphs.template(outline).render(rect, &mut expected);
        for position in rect.positions() {
            assert_eq!(buf[position], expected[position], "{position:?}");
        }
    }

    /// Talqi's 22 rows, a blank row and the sentence's 3 rows take 26 rows
    /// of the main area, which a screen of 32 rows has.
    #[test]
    fn the_empty_queue_shows_talqi_from_32_rows() {
        let small = screen(&App::default(), 80, 31);
        let large = screen(&App::default(), 80, 32);

        assert_eq!(emblem_rect(80, 31), None);
        for cell in small.buffer().content() {
            let rgb = colours(cell)
                .iter()
                .any(|colour| matches!(colour, Color::Rgb(..)));
            assert!(!rgb && !emblem_glyph(cell), "{cell:?}");
        }
        find(small.buffer(), "Nothing to answer");
        let rect = emblem_rect(80, 32).expect("room for Talqi");
        assert_eq!(rect, Rect::new(18, 4, 44, 22));
        assert_drawn(large.buffer(), Glyphs::Quadrant, false, rect);
        assert_eq!(find(large.buffer(), "Nothing to answer").1, 27);
    }

    /// A view draws Talqi in quadrants unless it is given other glyphs,
    /// with colours and without.
    #[test]
    fn the_view_draws_talqi_in_the_glyphs_it_is_given() {
        let rect = emblem_rect(80, 40).expect("room for Talqi");
        for no_color in [false, true] {
            let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks())
                .no_color(no_color)
                .glyphs(Glyphs::Sextant);
            let sextants = screen_in(&App::default(), &mut view, 80, 40);
            assert_drawn(sextants.buffer(), Glyphs::Sextant, no_color, rect);
        }
    }

    #[test]
    fn notices_show_over_the_empty_queue_with_talqi() {
        let mut app = App::default();
        app.notice(
            Tone::Warning,
            "broken is invalid and was answered with an error",
        );

        let backend = screen(&app, 80, 32);

        let buf = backend.buffer();
        let rect = emblem_rect(80, 32).expect("room for Talqi");
        assert_drawn(buf, Glyphs::Quadrant, false, rect);
        assert_eq!(
            row(buf, 30),
            "! broken is invalid and was answered with an error"
        );
    }

    // -----------------------------------------------------------------
    // Fields
    // -----------------------------------------------------------------

    /// An own answer for the release session's channels question that
    /// needs several lines in every supported width.
    const LONG_OWN_ANSWER: &str = "a mailing list, the release channel, the team chat \
        and a short post on the project page, written by whoever has the time on the day";

    /// The release session with `LONG_OWN_ANSWER` typed into the own answer
    /// of its channels question, the field still focused.
    fn typed_own_answer() -> App {
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "ljjj");
        keys(&mut app, LONG_OWN_ANSWER);
        app
    }

    #[test]
    fn the_own_answer_wraps_under_its_start_while_typed() {
        let app = typed_own_answer();
        for (width, height) in [(60, 15), (80, 24), (120, 24)] {
            insta::assert_snapshot!(
                format!("own_answer_typed_{width}x{height}"),
                screen(&app, width, height)
            );
        }
    }

    #[test]
    fn a_left_own_answer_shows_completely_on_wrapped_lines() {
        let mut app = typed_own_answer();
        special(&mut app, KeyCode::Up);
        for (width, height) in [(60, 15), (80, 24), (120, 24)] {
            insta::assert_snapshot!(
                format!("own_answer_left_{width}x{height}"),
                screen(&app, width, height)
            );
        }
    }

    /// The reversed cells in the tab's area, which lies between the tab bar
    /// and the status line: the text cursor, or a highlighted row.
    fn reversed_cells_in_tab(backend: &TestBackend) -> Vec<(u16, u16, String)> {
        let buffer = backend.buffer();
        (5..buffer.area.height - 2)
            .flat_map(|y| (0..buffer.area.width).map(move |x| (x, y)))
            .filter(|&position| buffer[position].modifier.contains(Modifier::REVERSED))
            .map(|(x, y)| (x, y, buffer[(x, y)].symbol().to_owned()))
            .collect()
    }

    #[test]
    fn the_text_cursor_shows_on_its_wrapped_line() {
        let mut app = typed_own_answer();
        // Back to the `c` of "channel", the first word that does not fit
        // on the first line at 60 columns.
        let channel = LONG_OWN_ANSWER.find("channel").expect("the word is there");
        for _ in channel..LONG_OWN_ANSWER.chars().count() {
            special(&mut app, KeyCode::Left);
        }
        let backend = screen(&app, 60, 24);
        let buffer = backend.buffer();

        let cursor = reversed_cells_in_tab(&backend);
        assert_eq!(cursor.len(), 1, "only the cursor is reversed:\n{backend}");
        let (x, y, symbol) = &cursor[0];
        assert_eq!(symbol, "c", "{backend}");
        // The text starts after the margin and the 24 columns of
        // "❯ [x] ✎ Somewhere else: ", and the second line under it.
        assert_eq!(*x, 25, "{backend}");
        assert_eq!(buffer[(*x, y - 1)].symbol(), "a", "{backend}");
    }

    #[test]
    fn up_and_down_move_the_text_cursor_through_the_rows_on_screen() {
        // The text fills its last row at 60 columns, so the cursor after it
        // shows on a row of its own.
        let mut app = typed_own_answer();
        let mut view = View::for_tests("default", PaneLayout::Auto, Images::half_blocks());
        let mut cursor = |app: &mut App| {
            let backend = drawn(app, &mut view, 60, 24);
            let cells = reversed_cells_in_tab(&backend);
            assert_eq!(cells.len(), 1, "only the cursor is reversed:\n{backend}");
            (cells[0].0, cells[0].1)
        };
        let (x, y) = cursor(&mut app);

        special(&mut app, KeyCode::Up);
        let (above, row_above) = cursor(&mut app);
        assert_eq!(row_above, y - 1, "one row up, still in the field");
        assert!(above <= x, "at the column it was in, or before");
        special(&mut app, KeyCode::Down);

        assert_eq!(cursor(&mut app), (x, y), "back where it was");
    }

    /// A single question whose own answer has `label` and holds the
    /// typed `LONG_OWN_ANSWER`, the field still focused.
    fn own_answer_labelled(label: &str) -> App {
        let json = format!(
            r#"{{"asqr": 2, "questions": [{{"id": "q", "text": "Name it", "kind": "single",
                "custom": {{"label": {label:?}}}, "options": [{{"id": "a", "label": "asqr"}}]}}]}}"#
        );
        let mut app = app(&[("name", &json)]);
        keys(&mut app, "j");
        keys(&mut app, LONG_OWN_ANSWER);
        app
    }

    #[test]
    fn a_head_leaving_less_than_20_columns_wraps_the_text_under_the_pointer() {
        // The head is the pointer, the mark and `✎ ` (8 columns), the
        // label and `: `; the text area of a 60-column screen is 58 wide.
        for (label_length, indent) in [(28, 38), (29, 4)] {
            let backend = screen(&own_answer_labelled(&"x".repeat(label_length)), 60, 24);
            let lines = test_support::rows(backend.buffer());

            let head = lines
                .iter()
                .position(|line| line.contains('✎'))
                .expect("the own answer is on screen");
            let wrapped = &lines[head + 1];
            let leading = wrapped.chars().take_while(|c| *c == ' ').count();
            assert_eq!(
                leading,
                1 + indent,
                "a label of {label_length} wraps after {indent}:\n{backend}"
            );
        }
    }

    #[test]
    fn a_long_own_answer_label_keeps_the_text_readable() {
        let app = own_answer_labelled("Your own suggestion for the name of it");
        insta::assert_snapshot!(screen(&app, 60, 15));
    }

    /// The release session on its review, the cursor on `row` below
    /// Submit: 1 for the session note, 2 for Reject.
    fn review_row_below_submit(row: usize) -> App {
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "ll");
        special(&mut app, KeyCode::Esc);
        keys(&mut app, "l");
        for _ in 0..row {
            special(&mut app, KeyCode::Down);
        }
        app
    }

    #[test]
    fn a_long_session_note_wraps_under_its_start() {
        let mut app = review_row_below_submit(1);
        keys(
            &mut app,
            "fine to ship once the changelog names the new format and the skill is updated",
        );
        insta::assert_snapshot!("session_note_typed_60x15", screen(&app, 60, 15));

        special(&mut app, KeyCode::Up);
        insta::assert_snapshot!("session_note_left_60x24", screen(&app, 60, 24));
    }

    #[test]
    fn a_long_reject_reason_wraps_under_its_start() {
        let mut app = review_row_below_submit(2);
        keys(
            &mut app,
            "the release waits for the security fix, which lands next week at the earliest",
        );
        insta::assert_snapshot!("reject_reason_typed_60x15", screen(&app, 60, 15));

        // Up past the session note, which would take the focus, to Submit.
        special(&mut app, KeyCode::Up);
        special(&mut app, KeyCode::Up);
        insta::assert_snapshot!("reject_reason_left_60x24", screen(&app, 60, 24));
    }

    #[test]
    fn the_session_note_and_the_reject_reason_show_their_lines() {
        let mut app = review_row_below_submit(1);
        keys(&mut app, "fine to ship");
        ctrl_j(&mut app);
        keys(&mut app, "once the changelog names the new format");
        special(&mut app, KeyCode::Down);
        keys(&mut app, "stale");
        ctrl_j(&mut app);
        keys(&mut app, "ask again");
        insta::assert_snapshot!(screen(&app, 60, 24));
    }

    #[test]
    fn line_breaks_in_an_own_answer_show_as_marks_in_the_review() {
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "ljjjblog");
        ctrl_j(&mut app);
        keys(&mut app, "post");
        special(&mut app, KeyCode::Esc);
        keys(&mut app, "l");
        special(&mut app, KeyCode::Esc);
        keys(&mut app, "l");

        let backend = screen(&app, 80, 24);

        find(backend.buffer(), "\"blog ⏎ post\"");
    }

    #[test]
    fn a_text_answer_shows_its_lines_and_the_counter() {
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "ll");
        keys(&mut app, "Ship the queue watcher");
        app.handle(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL));
        keys(&mut app, "and the new format.");
        insta::assert_snapshot!(screen(&app, 80, 24));
    }

    #[test]
    fn a_note_is_written_in_its_line() {
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "nafter the weekend");
        insta::assert_snapshot!(screen(&app, 80, 24));
    }

    /// The colour of the counter of the release session's highlights,
    /// whose target ends at 120.
    fn counter_colour(app: &App) -> Color {
        let backend = screen(app, 80, 24);
        backend.buffer()[find(backend.buffer(), "/120")].fg
    }

    #[test]
    fn the_counter_colour_follows_the_length() {
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "lla");
        assert_eq!(counter_colour(&app), Color::Green);

        keys(&mut app, &"b".repeat(125));
        assert_eq!(
            counter_colour(&app),
            Color::Yellow,
            "above the target of 120"
        );

        keys(&mut app, &"c".repeat(20));
        assert_eq!(counter_colour(&app), Color::Red, "above warn at 140");
    }

    // -----------------------------------------------------------------
    // Overlays and feedback
    // -----------------------------------------------------------------

    #[test]
    fn the_help_fits_the_smallest_screen() {
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "?");
        insta::assert_snapshot!(screen(&app, 60, 15));
    }

    #[test]
    fn the_session_list_shows_every_waiting_session() {
        let mut app = app(&[("batch", EXAMPLE), ("release", RELEASE)]);
        keys(&mut app, "Lj");
        insta::assert_snapshot!(screen(&app, 80, 24));
    }

    #[test]
    fn a_session_list_taller_than_the_screen_fills_it_and_scrolls_to_the_cursor() {
        let sessions: Vec<(String, String)> = (0..20)
            .map(|n| {
                let title = format!("s{n:02}");
                let json = RELEASE.replace("Release 0.2.0", &title);
                (title, json)
            })
            .collect();
        let sessions: Vec<(&str, &str)> = sessions
            .iter()
            .map(|(id, json)| (id.as_str(), json.as_str()))
            .collect();
        let mut app = app(&sessions);
        keys(&mut app, &format!("L{}", "j".repeat(15)));

        // Twenty sessions and the border want 22 rows; the frame takes the
        // screen's 15, 56 columns wide in the middle, and the 13 rows inside
        // end with the cursor's session.
        let backend = screen(&app, 60, 15);
        let buf = backend.buffer();
        assert_eq!(find(buf, "╭ Waiting sessions"), (2, 0), "{backend}");
        assert_eq!(find(buf, "╰"), (2, 14), "{backend}");
        assert_eq!(find(buf, "╮"), (57, 0), "{backend}");
        assert_eq!(find(buf, "s03"), (6, 1), "{backend}");
        assert_eq!(find(buf, "❯ s15"), (4, 13), "{backend}");
    }

    // -----------------------------------------------------------------
    // The screen behind an overlay
    // -----------------------------------------------------------------

    /// The cell of `asqr` in the title line, which every screen has and no
    /// overlay at 120×40 covers.
    fn app_name_cell(backend: &TestBackend) -> &ratatui::buffer::Cell {
        &backend.buffer()[(1, 0)]
    }

    #[test]
    fn the_screen_behind_the_help_is_dim_and_loses_its_focus_fill() {
        let mut app = app(&[("release", RELEASE)]);
        let before = screen(&app, 120, 40);
        let pointer = find(before.buffer(), "❯");
        assert!(
            before.buffer()[pointer]
                .modifier
                .contains(Modifier::REVERSED),
            "the row under the cursor has the focus fill"
        );

        keys(&mut app, "?");
        let backend = screen(&app, 120, 40);

        let cell = &backend.buffer()[pointer];
        assert_eq!(cell.symbol(), "❯", "the help leaves the row in view");
        assert!(cell.modifier.contains(Modifier::DIM), "{cell:?}");
        assert!(!cell.modifier.contains(Modifier::REVERSED), "{cell:?}");
        assert_eq!(cell.fg, Color::Reset, "{cell:?}");
    }

    #[test]
    fn the_screen_behind_the_session_list_is_dim() {
        let mut app = app(&[("batch", EXAMPLE), ("release", RELEASE)]);
        keys(&mut app, "L");

        let backend = screen(&app, 120, 40);

        assert!(app_name_cell(&backend).modifier.contains(Modifier::DIM));
    }

    #[test]
    fn the_screen_behind_the_intro_is_dim() {
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "i");

        let backend = screen(&app, 120, 40);

        assert!(app_name_cell(&backend).modifier.contains(Modifier::DIM));
    }

    #[test]
    fn the_screen_behind_the_invalid_dialog_is_dim() {
        let mut app = App::default();
        app.report_invalid(invalid("broken", &ERRORS));

        let backend = screen(&app, 120, 40);

        assert!(app_name_cell(&backend).modifier.contains(Modifier::DIM));
    }

    #[test]
    fn the_screen_behind_an_overlay_is_dim_under_no_color() {
        let mut app = app(&[("release", RELEASE)]);
        let mut view =
            View::for_tests("default", PaneLayout::Auto, Images::half_blocks()).no_color(true);
        let pointer = find(screen_in(&app, &mut view, 120, 40).buffer(), "❯");
        keys(&mut app, "?");

        let backend = screen_in(&app, &mut view, 120, 40);

        let cell = &backend.buffer()[pointer];
        assert!(cell.modifier.contains(Modifier::DIM), "{cell:?}");
        assert!(!cell.modifier.contains(Modifier::REVERSED), "{cell:?}");
    }

    #[test]
    fn the_status_line_and_the_key_bar_are_not_dimmed() {
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "?");
        app.notice(Tone::Info, "news");

        let backend = screen(&app, 120, 40);
        let buf = backend.buffer();

        let status = &buf[find(buf, "news")];
        assert!(!status.modifier.contains(Modifier::DIM), "{status:?}");
        // The key bar's first key, under the help `any key`.
        let key = &buf[(1, 39)];
        assert_eq!(key.symbol(), "a");
        assert!(!key.modifier.contains(Modifier::DIM), "{key:?}");
    }

    #[test]
    fn an_intro_reaching_the_status_line_shows_its_own_cells_there() {
        let intro = (1..=40)
            .map(|line| format!("Line {line}"))
            .collect::<Vec<_>>()
            .join("\\n\\n");
        let session = RELEASE.replace(
            "Three decisions before the release. Skip what you cannot decide `yet`.",
            &intro,
        );
        let mut app = app(&[("release", &session)]);
        keys(&mut app, "i");

        let backend = screen(&app, 80, 24);
        let buf = backend.buffer();

        // The intro takes every row above the key bar, the status line's
        // included, and its frame there is its own.
        let corner = find(buf, "╰");
        assert_eq!(corner.1, 22, "{backend}");
        assert_eq!(buf[corner].fg, Color::Cyan);
        assert!(!buf[corner].modifier.contains(Modifier::DIM));
    }

    #[test]
    fn dimming_keeps_the_colours_of_the_cells_behind() {
        let mut app = app(&[("release", RELEASE)]);
        let before = screen(&app, 120, 40);
        keys(&mut app, "?");

        let backend = screen(&app, 120, 40);

        let cell = app_name_cell(&backend);
        assert_eq!(cell.fg, app_name_cell(&before).fg);
        assert!(cell.modifier.contains(Modifier::BOLD | Modifier::DIM));
    }

    /// The fills of asqr's own other than the focus lose their reversal
    /// behind an overlay and show as dim text, in their colour where there
    /// are colours.
    #[test]
    fn dimming_takes_the_fill_of_the_submit_button_off() {
        // On the review the cursor stands on the submit button, whose fill
        // is its own and not the focus.
        let one = r#"{"asqr": 2, "questions": [{"id": "q", "text": "?", "kind": "single",
            "options": [{"id": "a", "label": "A"}]}]}"#;
        let mut app = app(&[("one", one)]);
        keys(&mut app, "1?");

        for (no_color, colour) in [(false, Color::Cyan), (true, Color::Reset)] {
            let mut view =
                View::for_tests("q", PaneLayout::Auto, Images::half_blocks()).no_color(no_color);
            let backend = screen_in(&app, &mut view, 120, 40);
            let buf = backend.buffer();

            let button = &buf[find(buf, "[ Submit ]")];
            assert_eq!(
                (button.fg, button.modifier),
                (colour, Modifier::BOLD | Modifier::DIM),
                "no_color {no_color}"
            );
        }
    }

    fn waiting_in_work(count: usize) -> Vec<crate::queue::WaitingQueue> {
        vec![crate::queue::WaitingQueue {
            name: "work".into(),
            waiting: count,
        }]
    }

    /// Over a session whose question has the keys, `w` opens the queue
    /// switcher, and the line names it.
    #[test]
    fn the_status_line_names_sessions_waiting_elsewhere_and_w() {
        let mut app = app(&[("release", RELEASE)]);
        app.set_elsewhere(waiting_in_work(2));

        let backend = screen(&app, 80, 24);

        assert_eq!(
            row(backend.buffer(), 22).trim_end(),
            "2 sessions wait in work   w  queues"
        );
        assert_eq!(
            look_at(backend.buffer(), "w  queues"),
            (Color::Cyan, Modifier::BOLD)
        );
    }

    /// In a field `w` types, and the help takes every key: the line names
    /// no key there.
    #[test]
    fn the_line_shows_no_w_where_w_does_not_open_the_switcher() {
        let text = r#"{"asqr": 2, "questions": [{"id": "t", "text": "?", "kind": "text"}]}"#;
        let mut typing = app(&[("text", text)]);
        typing.set_elsewhere(waiting_in_work(2));
        assert_eq!(typing.active().map(SessionState::focus), Some(Focus::Field));
        let backend = screen(&typing, 80, 24);
        assert_eq!(
            row(backend.buffer(), 22).trim_end(),
            "2 sessions wait in work",
            "a field"
        );

        let mut helped = app(&[("release", RELEASE)]);
        helped.set_elsewhere(waiting_in_work(2));
        keys(&mut helped, "?");
        let backend = screen(&helped, 120, 40);
        assert_eq!(
            row(backend.buffer(), 38).trim_end(),
            "2 sessions wait in work",
            "the help"
        );
    }

    #[test]
    fn the_empty_queue_names_sessions_waiting_elsewhere() {
        let mut app = App::default();
        app.set_elsewhere(waiting_in_work(1));

        let backend = screen(&app, 80, 24);

        assert_eq!(
            row(backend.buffer(), 22).trim_end(),
            "1 session waits in work"
        );
    }

    // -----------------------------------------------------------------
    // The queue switcher
    // -----------------------------------------------------------------

    /// The queues of the mockups: `asqr-todo`, `asqr-todos` watched with
    /// two sessions, `default` with one, `ntropy` taken in tmux `ntropy`.
    fn queues(place: crate::tui::Place) -> crate::tui::QueueChoice {
        let root = std::path::Path::new("/data/asqr");
        let row = |name: &str, waiting, watched| crate::tui::QueueRow {
            location: crate::queue::QueueLocation::named(root, name),
            label: name.to_owned(),
            agent_dir: None,
            waiting,
            watched,
            empty: false,
        };
        crate::tui::QueueChoice {
            rows: vec![
                row("asqr-todo", 0, false),
                row("asqr-todos", 2, true),
                row("default", 1, false),
            ],
            taken: vec![crate::tui::TakenQueue {
                label: "ntropy".into(),
                session: Some("ntropy".into()),
            }],
            root: Some(root.to_path_buf()),
            place,
        }
    }

    fn in_tmux_asqr() -> crate::tui::Place {
        crate::tui::Place::Tmux("asqr".into())
    }

    #[test]
    fn the_switcher_opens_over_a_session_with_its_keys_below() {
        let mut app = app(&[("release", RELEASE)]);
        app.open_queues(queues(in_tmux_asqr()));

        let backend = screen_of_queue(&app, "asqr-todos", 80, 24);
        let buf = backend.buffer();

        insta::assert_snapshot!("switcher_over_a_session", backend);
        assert_eq!(
            row(buf, 23).trim_end(),
            " ↑/↓  move   enter  switch   backspace  remove   esc/q  close"
        );
        assert_eq!(
            look_at(buf, "backspace"),
            (Color::Reset, Modifier::DIM),
            "the watched queue is refused, so the key shows dim"
        );
        assert!(
            buf[find(buf, "Release")].modifier.contains(Modifier::DIM),
            "the screen behind is dim"
        );
    }

    #[test]
    fn the_switcher_opens_over_the_empty_queue() {
        let mut app = App::default();
        app.open_queues(queues(in_tmux_asqr()));

        let backend = screen_of_queue(&app, "asqr-todos", 80, 24);
        let buf = backend.buffer();

        insta::assert_snapshot!("switcher_over_the_empty_queue", backend);
        assert!(
            row(buf, 23)
                .starts_with(" ↑/↓  move   enter  switch   backspace  remove   esc/q  close")
        );
        assert!(row(buf, 23).ends_with("asqr 0.0.0"), "{backend}");
    }

    #[test]
    fn a_key_the_new_queue_row_refuses_shows_in_the_status_line() {
        let mut app = app(&[("release", RELEASE)]);
        app.open_queues(queues(in_tmux_asqr()));
        keys(&mut app, "jjweekly-review ");

        let backend = screen_of_queue(&app, "asqr-todos", 80, 24);
        let buf = backend.buffer();

        insta::assert_snapshot!("switcher_typing_refused", backend);
        assert_eq!(
            row(buf, 22).trim_end(),
            "! a queue name has letters, digits, -, _ and . and does not start with ."
        );
        assert_eq!(row(buf, 23).trim_end(), " enter  create   esc  stop typing");
    }

    #[test]
    fn outside_tmux_the_switcher_tells_the_agents_the_queue_under_the_cursor() {
        let mut app = app(&[("release", RELEASE)]);
        app.open_queues(queues(crate::tui::Place::Outside));
        insta::assert_snapshot!(
            "switcher_outside_tmux",
            screen_of_queue(&app, "asqr-todos", 80, 24)
        );

        keys(&mut app, "j");
        insta::assert_snapshot!(
            "switcher_outside_tmux_on_default",
            screen_of_queue(&app, "asqr-todos", 80, 24)
        );
    }

    #[test]
    fn the_key_bar_names_backspace_on_a_queue_it_removes() {
        let mut app = app(&[("release", RELEASE)]);
        app.open_queues(queues(in_tmux_asqr()));
        keys(&mut app, "k");

        let backend = screen_of_queue(&app, "asqr-todos", 80, 24);

        insta::assert_snapshot!("switcher_on_a_queue_it_removes", backend);
        assert_eq!(
            row(backend.buffer(), 23).trim_end(),
            " ↑/↓  move   enter  switch   backspace  remove   esc/q  close"
        );
    }

    #[test]
    fn a_narrow_switcher_bar_leaves_out_close_before_backspace() {
        let mut app = app(&[("release", RELEASE)]);
        app.open_queues(queues(in_tmux_asqr()));
        keys(&mut app, "k");

        let backend = screen_of_queue(&app, "asqr-todos", 60, 24);

        assert_eq!(
            row(backend.buffer(), 23).trim_end(),
            " ↑/↓  move   enter  switch   backspace  remove"
        );
    }

    #[test]
    fn the_key_bar_names_backspace_delete_on_an_empty_queue() {
        let mut app = app(&[("release", RELEASE)]);
        let mut choice = queues(in_tmux_asqr());
        choice.rows[0].empty = true;
        app.open_queues(choice);
        keys(&mut app, "k");

        let backend = screen_of_queue(&app, "asqr-todos", 80, 24);
        let buf = backend.buffer();

        assert_eq!(
            row(buf, 23).trim_end(),
            " ↑/↓  move   enter  switch   backspace  delete   esc/q  close"
        );
        assert_eq!(look_at(buf, "backspace"), (Color::Cyan, Modifier::BOLD));
    }

    #[test]
    fn backspace_on_an_empty_queue_asks_to_delete_it() {
        let mut app = app(&[("release", RELEASE)]);
        let mut choice = queues(in_tmux_asqr());
        choice.rows[0].empty = true;
        app.open_queues(choice);
        keys(&mut app, "k");
        special(&mut app, KeyCode::Backspace);

        let backend = screen_of_queue(&app, "asqr-todos", 80, 24);
        let buf = backend.buffer();

        assert_eq!(
            row(buf, 22).trim_end(),
            "! delete queue asqr-todo? It holds nothing."
        );
        assert_eq!(
            row(buf, 23).trim_end(),
            " enter/y  delete   any other key  keep"
        );
    }

    #[test]
    fn the_removal_question_shows_in_the_status_line_and_its_keys_below() {
        let mut app = app(&[("release", RELEASE)]);
        app.open_queues(queues(in_tmux_asqr()));
        keys(&mut app, "k");
        special(&mut app, KeyCode::Backspace);

        let backend = screen_of_queue(&app, "asqr-todos", 80, 24);
        let buf = backend.buffer();

        insta::assert_snapshot!("switcher_asks_before_it_removes", backend);
        assert_eq!(
            row(buf, 22).trim_end(),
            "! remove queue asqr-todo from the lists? Its history stays."
        );
        assert_eq!(buf[(0, 22)].fg, Color::Yellow, "a warning");
        assert_eq!(
            row(buf, 23).trim_end(),
            " enter/y  remove   any other key  keep"
        );
    }

    #[test]
    fn the_removal_question_wins_over_a_notice() {
        let mut app = app(&[("release", RELEASE)]);
        app.open_queues(queues(in_tmux_asqr()));
        keys(&mut app, "k");
        special(&mut app, KeyCode::Backspace);
        app.notice(Tone::Info, "a session arrived");

        let backend = screen_of_queue(&app, "asqr-todos", 80, 24);

        assert_eq!(
            row(backend.buffer(), 22).trim_end(),
            "! remove queue asqr-todo from the lists? Its history stays."
        );
    }

    #[test]
    fn a_queue_where_sessions_wait_is_refused_with_the_command() {
        let mut app = app(&[("release", RELEASE)]);
        let mut choice = queues(in_tmux_asqr());
        choice.rows[0].waiting = 3;
        app.open_queues(choice);
        keys(&mut app, "k");
        special(&mut app, KeyCode::Backspace);

        let backend = screen_of_queue(&app, "asqr-todos", 80, 24);

        insta::assert_snapshot!("switcher_refuses_a_queue_where_sessions_wait", backend);
        assert_eq!(
            row(backend.buffer(), 22).trim_end(),
            "! 3 sessions wait in asqr-todo; asqr queues remove --force asqr-todo removes it"
        );
    }

    #[test]
    fn after_a_removal_the_switcher_shows_what_is_left() {
        let mut app = app(&[("release", RELEASE)]);
        app.open_queues(queues(in_tmux_asqr()));
        keys(&mut app, "k");
        special(&mut app, KeyCode::Backspace);
        keys(&mut app, "y");
        let mut left = queues(in_tmux_asqr());
        left.rows.remove(0);
        app.removed(
            "asqr-todo",
            &Ok(crate::queue::Removed::Now { rejected: vec![] }),
        );
        app.refresh_queues(left);

        let backend = screen_of_queue(&app, "asqr-todos", 80, 24);

        insta::assert_snapshot!("switcher_after_a_removal", backend);
        assert_eq!(
            row(backend.buffer(), 22).trim_end(),
            "✔ removed queue asqr-todo"
        );
    }

    #[test]
    fn a_notice_wins_over_the_sessions_waiting_elsewhere() {
        let mut app = app(&[("release", RELEASE)]);
        app.set_elsewhere(waiting_in_work(2));
        app.notice(Tone::Info, "news");

        let backend = screen(&app, 80, 24);

        assert_eq!(row(backend.buffer(), 22).trim_end(), "news");
    }

    #[test]
    fn messages_and_notices_show_in_the_status_line() {
        // `o` on a question without context is refused with a message.
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "lo");
        insta::assert_snapshot!("message", screen(&app, 80, 24));

        app.notice(
            Tone::Warning,
            "batch-01 collided with an unread result and was archived",
        );
        insta::assert_snapshot!("notice", screen(&app, 80, 24));
    }

    #[test]
    fn a_multi_counts_its_picks_beside_the_hint_and_takes_one_past_max() {
        // The channels question has one default ticked; with `max` 2 a
        // third pick goes through and the count turns yellow.
        let mut app = app(&[("release", &RELEASE.replace(r#""max": 3"#, r#""max": 2"#))]);
        let hint_row = |backend: &TestBackend| {
            test_support::rows(backend.buffer())
                .into_iter()
                .find(|line| line.contains("pick up to"))
                .map(|line| line.trim_end().to_owned())
        };
        keys(&mut app, "l");
        let backend = screen(&app, 80, 24);
        assert_eq!(
            hint_row(&backend).as_deref(),
            Some(" pick up to 2 items · 1 picked"),
            "{backend}"
        );
        assert_eq!(
            style_at(backend.buffer(), "1 picked").fg,
            Some(Color::Green)
        );

        keys(&mut app, "23");
        let backend = screen(&app, 80, 24);
        assert_eq!(
            hint_row(&backend).as_deref(),
            Some(" pick up to 2 items · 3 picked"),
            "{backend}"
        );
        assert_eq!(
            style_at(backend.buffer(), "3 picked").fg,
            Some(Color::Yellow)
        );
        assert_eq!(app.active().and_then(SessionState::message), None);
    }

    #[test]
    fn the_empty_queue_has_a_yellow_notice_and_the_queues_and_quit_in_the_key_bar() {
        let mut app = App::default();
        let backend = screen(&app, 80, 20);
        assert_eq!(row(backend.buffer(), 18), "", "{backend}");

        app.notice(
            Tone::Warning,
            "broken is invalid and was answered with an error",
        );
        let backend = screen(&app, 80, 20);
        let buf = backend.buffer();
        assert_eq!(
            row(buf, 18),
            "! broken is invalid and was answered with an error",
            "{backend}"
        );
        assert_eq!(style_at(buf, "broken").fg, Some(Color::Yellow));
        assert_eq!(
            row(buf, 19),
            format!(
                " w  queues   ,  settings   q  quit{}asqr 0.0.0",
                " ".repeat(35)
            ),
            "{backend}"
        );
        assert_eq!(look_at(buf, "w  queues"), (Color::Cyan, Modifier::BOLD));
        assert_eq!(look_at(buf, "q  quit"), (Color::Cyan, Modifier::BOLD));
    }

    /// The view the terminal gets draws as a test's does; only how long
    /// it waits for context entries and the version it names differ.
    #[test]
    fn the_terminal_s_view_draws_the_empty_queue() {
        let mut view = View::new("default", PaneLayout::Auto, Images::half_blocks());

        let backend = screen_in(&App::default(), &mut view, 80, 24);

        assert_eq!(
            title_line(&backend),
            " asqr · queue: default · 0 sessions waiting"
        );
        // The package's own version, also on the smallest screen.
        let version = format!("asqr {}", env!("CARGO_PKG_VERSION"));
        assert!(row(backend.buffer(), 23).ends_with(&version), "{backend}");
        let smallest = screen_in(&App::default(), &mut view, 60, 15);
        assert!(row(smallest.buffer(), 14).ends_with(&version), "{smallest}");
    }

    #[test]
    fn the_empty_queue_names_the_version_at_the_right_end_of_the_key_bar() {
        let backend = screen(&App::default(), 60, 15);
        let buf = backend.buffer();

        assert!(
            row(buf, 14).starts_with(" w  queues   ,  settings   q  quit"),
            "{backend}"
        );
        // One blank stands between the version and the right edge.
        assert_eq!(find(buf, "asqr 0.0.0"), (49, 14), "{backend}");
        assert_eq!(look_at(buf, "asqr 0.0.0"), (Color::Reset, Modifier::DIM));
    }

    #[test]
    fn the_title_line_has_no_fill_and_names_asqr_in_the_primary_colour() {
        // The empty queue's bar; the one beside a session has a test of
        // its own.
        let backend = screen(&App::default(), 80, 24);
        let buf = backend.buffer();

        assert_eq!(
            title_line(&backend),
            " asqr · queue: default · 0 sessions waiting"
        );
        assert_eq!(look_at(buf, "asqr"), (Color::Cyan, Modifier::BOLD));
        let secondary = (Color::Reset, Modifier::DIM);
        assert_eq!(look_at(buf, " · queue"), secondary);
        assert_eq!(look_at(buf, "default"), secondary);
        assert_eq!(look_at(buf, " · 0 sessions"), secondary, "the count too");
        assert!(
            (0..80).all(|x| !buf[(x, 0)].modifier.contains(Modifier::REVERSED)),
            "{backend}"
        );
    }

    #[test]
    fn one_focus_fill_shows_at_a_time() {
        let mut app = long_context();
        let mut view = View::for_tests("default", PaneLayout::Auto, Images::half_blocks());
        let filled = |backend: &TestBackend, row: u16| {
            (0..80)
                .filter(|&x| {
                    let cell = &backend.buffer()[(x, row)];
                    cell.modifier.contains(Modifier::REVERSED) && cell.fg == Color::Yellow
                })
                .count()
        };

        let backend = screen_handing_on_pane(&mut app, &mut view, 80, 24);
        let (option, header) = (
            row_starting_with(&backend, "❯ ( ) 1. Yes"),
            row_containing(&backend, " Thirty lines "),
        );
        assert_eq!(filled(&backend, option), 12, "the option:\n{backend}");
        assert_eq!(filled(&backend, header), 0, "the header:\n{backend}");

        special(&mut app, KeyCode::Tab);
        let backend = screen_handing_on_pane(&mut app, &mut view, 80, 24);
        assert_eq!(filled(&backend, option), 0, "the option:\n{backend}");
        assert!(row(backend.buffer(), option).contains("❯ ( ) 1. Yes"));
        assert_eq!(
            filled(&backend, header),
            " Thirty lines ".len(),
            "the name and its blanks:\n{backend}"
        );
    }

    #[test]
    fn a_notice_shows_over_the_session_message_and_the_key_bar_stays() {
        // `o` on a question without context is refused with a message.
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "lo");
        let message = app
            .active()
            .and_then(SessionState::message)
            .expect("o is refused")
            .text
            .clone();
        let key_bar =
            " ↑/↓  move   space  toggle   enter  next   ←/→  question   ?  help   q  quit";

        let backend = screen(&app, 80, 24);
        let buf = backend.buffer();
        assert_eq!(row(buf, 22), format!("! {message}"), "{backend}");
        assert_eq!(style_at(buf, &message).fg, Some(Color::Yellow));
        assert_eq!(row(buf, 23), key_bar, "{backend}");

        app.notice(
            Tone::Warning,
            "batch-01 collided with an unread result and was archived",
        );
        let backend = screen(&app, 80, 24);
        let buf = backend.buffer();
        assert_eq!(
            row(buf, 22),
            "! batch-01 collided with an unread result and was archived",
            "{backend}"
        );
        assert_eq!(style_at(buf, "batch-01").fg, Some(Color::Yellow));
        assert_eq!(row(buf, 23), key_bar, "{backend}");
    }

    #[test]
    fn the_status_line_prefers_the_notice_to_the_session_message() {
        let text = |line: Line| line.to_string();
        let mut app = app(&[("release", RELEASE)]);
        let state = app.active().cloned();
        assert_eq!(text(status_line(&app, None, 80)), "");
        assert_eq!(text(status_line(&app, state.as_ref(), 80)), "");

        keys(&mut app, "lo");
        let state = app.active().cloned();
        let line = status_line(&app, state.as_ref(), 80);
        assert_eq!(text(line.clone()), "! nothing to open here");
        assert_eq!(line.style.fg, Some(Color::Yellow));
        assert_eq!(
            text(status_line(&app, None, 80)),
            "",
            "without a session only a notice shows"
        );

        app.notice(
            Tone::Warning,
            "batch-01 collided with an unread result and was archived",
        );
        let expected = "! batch-01 collided with an unread result and was archived";
        let line = status_line(&app, state.as_ref(), 80);
        assert_eq!(text(line.clone()), expected);
        assert_eq!(line.style.fg, Some(Color::Yellow));
        assert_eq!(text(status_line(&app, None, 80)), expected);
    }

    #[test]
    fn the_status_line_colours_a_notice_by_its_tone() {
        let mut app = App::default();
        let tones = [
            (Tone::Info, Style::new(), "news"),
            (Tone::Warning, Style::new().fg(Color::Yellow), "! news"),
            (Tone::Error, Style::new().fg(Color::Red), "✗ news"),
            (Tone::Success, Style::new().fg(Color::Green), "news"),
        ];
        for (tone, style, text) in tones {
            app.notice(tone, "news");
            let line = status_line(&app, None, 80);
            assert_eq!(line.to_string(), text, "{tone:?}");
            assert_eq!(line.style, style, "{tone:?}");
        }
    }

    #[test]
    fn the_status_line_cuts_a_name_to_the_room_the_rest_leaves() {
        let mut app = App::default();
        app.show(Notice::naming(
            Tone::Success,
            "✔ sent \"",
            "Release 0.2.0",
            "\" · 1 answered, 1 skipped",
        ));
        let text = |width: u16| status_line(&app, None, width).to_string();

        assert_eq!(text(80), "✔ sent \"Release 0.2.0\" · 1 answered, 1 skipped");
        // `✔ sent "` and `" · 1 answered, 1 skipped` take 33 columns.
        assert_eq!(text(40), "✔ sent \"Releas…\" · 1 answered, 1 skipped");
        assert_eq!(text(34), "✔ sent \"…\" · 1 answered, 1 skipped");
        assert_eq!(
            text(33),
            "✔ sent \"\" · 1 answered, 1 skipped",
            "no room for the name"
        );
        assert_eq!(
            status_line(&app, None, 40).style,
            Style::new().fg(Color::Green)
        );
    }

    #[test]
    fn the_status_line_marks_errors_and_warnings() {
        let mut app = App::default();
        app.notice(Tone::Error, "cannot save the draft of batch: disk full");

        let line = status_line(&app, None, 80);

        assert_eq!(line.spans[0], Span::styled("✗ ", Style::new().bold()));
        assert_eq!(
            line.to_string(),
            "✗ cannot save the draft of batch: disk full"
        );
        assert_eq!(line.style.fg, Some(Color::Red), "the line keeps its colour");

        let mut app = app_with_message();
        let state = app.active().cloned();
        let line = status_line(&app, state.as_ref(), 80);
        assert_eq!(line.spans[0], Span::styled("! ", Style::new().bold()));
        assert_eq!(line.style.fg, Some(Color::Yellow));
        app.show(Notice::naming(Tone::Success, "✔ sent \"", "batch", "\""));
        assert_eq!(status_line(&app, None, 80).to_string(), "✔ sent \"batch\"");
    }

    /// The release session after `o` on a question without context, which
    /// leaves a warning message.
    fn app_with_message() -> App {
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "lo");
        app
    }

    #[test]
    fn the_status_line_cuts_a_name_to_the_room_the_mark_and_the_rest_leave() {
        let mut app = App::default();
        app.show(Notice::naming(
            Tone::Warning,
            "kept \"",
            "Release 0.2.0",
            "\" aside",
        ));

        let line = status_line(&app, None, 20).to_string();

        // `! `, `kept "` and `" aside` take 15 columns, which leaves the
        // name 5.
        assert_eq!(line, "! kept \"Rele…\" aside");
        assert_eq!(columns(&line), 20);
    }

    #[test]
    fn the_status_line_shows_the_line_of_the_dialog_in_front() {
        let mut app = App::default();
        app.report_invalid(invalid("broken", &["one"]));
        app.report_invalid(invalid("garbage", &["two"]));

        let line = status_line(&app, None, 80);
        assert_eq!(
            line.to_string(),
            "! broken is invalid and was answered with an error"
        );
        assert_eq!(line.style.fg, Some(Color::Yellow));

        app.notice(Tone::Error, "cannot read the inbox: gone");
        assert_eq!(
            status_line(&app, None, 80).to_string(),
            "✗ cannot read the inbox: gone",
            "a newer notice wins"
        );

        // A frame showed the first dialog, so the key closes it.
        app.set_dialog_shown(true);
        app.handle(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        assert_eq!(
            status_line(&app, None, 80).to_string(),
            "! garbage is invalid and was answered with an error"
        );
    }

    // -----------------------------------------------------------------
    // The dialog of an invalid session
    // -----------------------------------------------------------------

    fn invalid(id: &str, errors: &[&str]) -> Invalid {
        Invalid {
            id: id.to_owned(),
            errors: errors.iter().map(|error| (*error).to_owned()).collect(),
        }
    }

    const ERRORS: [&str; 2] = [
        "questions[0].options[1].id: duplicate id \"yes\"",
        "questions[1].min: 3 is more than the 1 options, so no answer could ever be given to it",
    ];

    #[test]
    fn the_dialog_lists_every_error_of_an_invalid_session() {
        let mut empty = App::default();
        empty.report_invalid(invalid("broken", &ERRORS));
        insta::assert_snapshot!("invalid_dialog_80x24", screen(&empty, 80, 24));

        let mut waiting = app(&[("release", RELEASE)]);
        waiting.report_invalid(invalid("broken", &ERRORS));
        insta::assert_snapshot!("invalid_dialog_60x15", screen(&waiting, 60, 15));
    }

    /// The frame hands on whether the pane's entry still loaded, so the
    /// scroll keys leave the place the person scrolled it to.
    #[test]
    fn the_frame_says_whether_the_pane_s_entry_still_loads() {
        let app = app(&[("batch", EXAMPLE)]);
        let gate = Gate::default();
        let mut view = View::for_tests("default", PaneLayout::Auto, Images::half_blocks())
            .waiting(std::time::Duration::ZERO);
        let theirs = gate.clone();
        view.tab
            .viewers
            .building(std::sync::Arc::new(move |_, _, _, _| {
                theirs.wait();
                Box::new(super::super::viewer::Placeholder::note("empty"))
            }));

        let (_, loading) = measured_in(&app, &mut view, 120, 40);
        gate.open();
        let pane = loading.pane_page.flatten().expect("a pane shows");
        assert!(pane.loading);

        let mut loaded = View::for_tests("default", PaneLayout::Auto, Images::half_blocks());
        let (_, shown) = measured_in(&app, &mut loaded, 120, 40);
        assert!(!shown.pane_page.flatten().expect("a pane shows").loading);
    }

    /// The app lets a key close the dialog only after a frame showed it,
    /// so the frame says whether it did.
    #[test]
    fn the_frame_says_whether_it_showed_the_dialog() {
        let shown = |app: &App, width, height| {
            let mut view = View::for_tests("default", PaneLayout::Auto, Images::half_blocks());
            measured_in(app, &mut view, width, height).1.invalid_dialog
        };
        let mut with_dialog = app(&[("release", RELEASE)]);
        with_dialog.report_invalid(invalid("broken", &ERRORS));
        let mut over_the_empty_queue = App::default();
        over_the_empty_queue.report_invalid(invalid("broken", &ERRORS));

        assert!(shown(&with_dialog, 80, 24));
        assert!(shown(&over_the_empty_queue, 80, 24));
        assert!(!shown(&with_dialog, 40, 10), "too small for asqr");
        assert!(!shown(&app(&[("release", RELEASE)]), 80, 24), "no dialog");
    }

    #[test]
    fn the_dialog_is_framed_in_yellow_with_a_bold_mark() {
        let mut app = App::default();
        app.report_invalid(invalid("broken", &ERRORS));

        let backend = screen(&app, 80, 24);
        let buf = backend.buffer();

        let (x, y) = find(buf, "! Session broken is invalid");
        assert_eq!(look_at(buf, "! Session"), (Color::Yellow, Modifier::BOLD));
        assert_eq!(
            buf[(x + 2, y)].modifier,
            Modifier::BOLD,
            "the title is bold"
        );
        assert_eq!(buf[(x - 2, y)].symbol(), "╭");
        assert_eq!(buf[(x - 2, y)].fg, Color::Yellow, "{backend}");
        assert_eq!(look_at(buf, "• questions[0]").0, Color::Yellow);
        assert_eq!(
            look_at(buf, "questions[0]"),
            (Color::Reset, Modifier::empty()),
            "the error in the text colour"
        );
        assert_eq!(
            look_at(buf, "any key closes"),
            (Color::Yellow, Modifier::DIM)
        );
    }

    #[test]
    fn a_dialog_taller_than_the_screen_says_how_many_more() {
        let errors: Vec<String> = (1..=30).map(|n| format!("error {n}")).collect();
        let mut app = App::default();
        app.report_invalid(Invalid {
            id: "broken".to_owned(),
            errors,
        });

        let backend = screen(&app, 60, 15);
        let buf = backend.buffer();
        let text = backend.to_string();

        // The dialog leaves the status line and the key bar free: 13 rows,
        // 11 inside its frame. The headline takes 2, a blank row 1, and the
        // row that counts the rest 1, which leaves 7 errors.
        assert!(row(buf, 0).contains('╭'), "{backend}");
        assert!(row(buf, 12).trim_start().starts_with('╰'), "{backend}");
        assert!(text.contains("• error 7 "), "{backend}");
        assert!(!text.contains("• error 8 "), "{backend}");
        assert!(text.contains("… 23 more"), "{backend}");
        assert_eq!(
            row(buf, 13),
            "! broken is invalid and was answered with an error"
        );

        // An error of two rows that does not fit goes whole into the count.
        let mut errors: Vec<String> = (1..=6).map(|n| format!("error {n}")).collect();
        errors.push(format!("error 7 {}", "long ".repeat(12)));
        errors.extend((8..=30).map(|n| format!("error {n}")));
        let mut app = App::default();
        app.report_invalid(Invalid {
            id: "broken".to_owned(),
            errors,
        });
        let text = screen(&app, 60, 15).to_string();
        assert!(text.contains("• error 6 "), "{text}");
        assert!(!text.contains("error 7"), "{text}");
        assert!(text.contains("… 24 more"), "{text}");
    }

    #[test]
    fn a_dialog_that_fits_shows_every_error_without_a_count() {
        let errors: Vec<String> = (1..=8).map(|n| format!("error {n}")).collect();
        let mut app = App::default();
        app.report_invalid(Invalid {
            id: "broken".to_owned(),
            errors,
        });

        let text = screen(&app, 60, 15).to_string();

        assert!(text.contains("• error 8 "), "{text}");
        assert!(!text.contains("more"), "{text}");
    }

    #[test]
    fn the_key_bar_offers_any_key_to_close_the_dialog() {
        let mut app = app(&[("release", RELEASE)]);
        app.report_invalid(invalid("broken", &ERRORS));

        let backend = screen(&app, 80, 24);

        assert_eq!(row(backend.buffer(), 23), " any key  close", "{backend}");
    }

    #[test]
    fn the_version_shows_over_the_empty_queue_while_the_dialog_shows() {
        let mut app = App::default();
        app.report_invalid(invalid("broken", &ERRORS));

        let backend = screen(&app, 80, 24);
        let key_bar = row(backend.buffer(), 23);

        assert!(key_bar.starts_with(" any key  close"), "{backend}");
        assert!(key_bar.ends_with("asqr 0.0.0"), "{backend}");
    }

    #[test]
    fn talqi_gives_way_to_the_dialog_on_the_empty_queue() {
        let mut app = App::default();
        app.report_invalid(invalid("broken", &ERRORS));

        let open = screen(&app, 80, 36);
        for cell in open.buffer().content() {
            let rgb = colours(cell)
                .iter()
                .any(|colour| matches!(colour, Color::Rgb(..)));
            assert!(!rgb && !emblem_glyph(cell), "{cell:?}");
        }
        find(open.buffer(), "Session broken is invalid");

        // That frame showed the dialog, so the key closes it.
        app.set_dialog_shown(true);
        app.handle(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        let closed = screen(&app, 80, 36);
        let rect = emblem_rect(80, 36).expect("room for Talqi");
        assert_drawn(closed.buffer(), Glyphs::Quadrant, false, rect);
    }

    /// The queue switcher is the one overlay over the empty queue. Behind
    /// it Talqi is the dimmed outline, with colours as under `NO_COLOR`.
    #[test]
    fn talqi_is_the_dimmed_outline_behind_the_queue_switcher() {
        for no_color in [false, true] {
            let mut app = App::default();
            app.open_queues(queues(in_tmux_asqr()));
            let mut view = View::for_tests("default", PaneLayout::Auto, Images::half_blocks())
                .no_color(no_color);

            let backend = screen_in(&app, &mut view, 80, 40);
            let buf = backend.buffer();

            // The frame of the switcher covers the middle of Talqi.
            let (left, top) = find(buf, "╭");
            let (_, bottom) = find(buf, "╰");
            let frame = Rect::new(left, top, 80 - 2 * left, bottom + 1 - top);
            let emblem = emblem_rect(80, 40).expect("room for Talqi");
            let mut expected = Buffer::empty(buf.area);
            Glyphs::Quadrant
                .template(true)
                .render(emblem, &mut expected);
            dim_behind(&mut expected, emblem, None);
            for position in emblem.positions().filter(|p| !frame.contains(*p)) {
                assert_eq!(
                    buf[position], expected[position],
                    "{position:?}, no_color {no_color}"
                );
            }
        }
    }

    /// A frame shows the session only with nothing over it and at a size
    /// asqr draws it at.
    #[test]
    fn a_frame_says_whether_it_showed_the_session() {
        let shown = |app: &App, width, height| {
            let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks());
            measured_in(app, &mut view, width, height).1.session_shown
        };
        let opened = |keys_pressed: &str| {
            let mut app = follow_up();
            keys(&mut app, keys_pressed);
            app
        };

        assert!(shown(&follow_up(), 80, 24), "the tab");
        assert!(shown(&opened("z"), 80, 24), "the full-screen view");
        for overlay in ["?", "i", "L"] {
            assert!(!shown(&opened(overlay), 80, 24), "under {overlay}");
        }
        assert!(!shown(&follow_up(), 40, 10), "too small to draw");
        assert!(!shown(&App::default(), 80, 24), "the empty queue");

        let mut app = follow_up();
        app.report_invalid(Invalid {
            id: "broken".into(),
            errors: vec!["no questions".into()],
        });
        assert!(!shown(&app, 80, 24), "under the dialog");
    }

    #[test]
    fn a_reloaded_session_says_so_in_plain_text() {
        let mut app = app(&[("release", RELEASE)]);
        app.set_session_shown(true);
        let replaced: Session = serde_json::from_str(RELEASE).expect("example parses");
        app.add(SessionState::new("release", replaced, None));

        let line = status_line(&app, app.active(), 80);
        assert_eq!(
            line.to_string(),
            "Release 0.2.0 changed on disk and was reloaded"
        );
        assert_eq!(line.style, Style::new());
    }

    #[test]
    fn the_intro_overlay_covers_the_status_line_and_leaves_the_key_bar() {
        let mut app = longer_intro();
        keys(&mut app, "i");
        app.notice(
            Tone::Warning,
            "batch-01 collided with an unread result and was archived",
        );

        // The notice shows only in the margin beside the intro's frame.
        let backend = screen(&app, 60, 15);
        let buf = backend.buffer();
        assert!(row(buf, 13).starts_with("! ╰───"), "{backend}");
        assert!(row(buf, 13).ends_with("╯"), "{backend}");
        assert!(row(buf, 14).starts_with(" ↑/↓  scroll"), "{backend}");
    }

    // -----------------------------------------------------------------
    // Images
    // -----------------------------------------------------------------

    /// A session with one question showing `image`.
    fn with_image(image: &str) -> App {
        app(&[(
            "pictured",
            &format!(
                r#"{{"asqr": 2, "questions": [{{"id": "q", "text": "Which one?", "kind": "single",
                    "context": [{{"type": "image", "path": {image:?}}}], "options": [{{"id": "a", "label": "This one"}}]}}]}}"#
            ),
        )])
    }

    /// A two-colour PNG, so the halfblock rendering is visible.
    fn png() -> tempfile::NamedTempFile {
        png_of(160)
    }

    /// A square two-colour PNG of `size` pixels.
    fn png_of(size: u32) -> tempfile::NamedTempFile {
        let file = tempfile::Builder::new()
            .suffix(".png")
            .tempfile()
            .expect("temp file");
        let image = image::RgbImage::from_fn(size, size, |x, _| {
            if x < size / 2 {
                image::Rgb([255, 0, 0])
            } else {
                image::Rgb([0, 0, 255])
            }
        });
        image.save(file.path()).expect("png is written");
        file
    }

    /// The columns and rows of cells the test image painted: its red and
    /// blue halves show as background colours.
    fn image_cells(
        backend: &TestBackend,
    ) -> (std::ops::RangeInclusive<u16>, std::ops::RangeInclusive<u16>) {
        let buffer = backend.buffer();
        let painted: Vec<(u16, u16)> = (0..buffer.area.height)
            .flat_map(|y| (0..buffer.area.width).map(move |x| (x, y)))
            .filter(|&position| {
                let cell = &buffer[position];
                [cell.bg, cell.fg]
                    .iter()
                    .any(|colour| matches!(colour, Color::Rgb(255, 0, 0) | Color::Rgb(0, 0, 255)))
            })
            .collect();
        assert!(!painted.is_empty(), "the image is drawn");
        let xs = painted.iter().map(|(x, _)| *x);
        let ys = painted.iter().map(|(_, y)| *y);
        (
            xs.clone().min().expect("cells")..=xs.max().expect("cells"),
            ys.clone().min().expect("cells")..=ys.max().expect("cells"),
        )
    }

    #[test]
    fn a_wide_screen_shows_the_image_beside_the_question() {
        let file = png();
        let app = with_image(file.path().to_str().expect("UTF-8 path"));

        let (columns, rows) = image_cells(&screen(&app, 140, 20));

        // The 138 columns inside the margins split into 68 for the
        // question, the separator and the rest for the pane, whose edge and
        // the blank after it stand before the image.
        assert_eq!(
            *columns.start(),
            72,
            "right of the question text: {columns:?}"
        );
        // Without header text the header takes no row at this height, so
        // the tab starts on row 3 and the pane's header takes it.
        assert_eq!(*rows.start(), 4, "under the pane's header: {rows:?}");
    }

    #[test]
    fn a_small_image_grows_to_fill_the_pane() {
        // The 160 pixels of the test image take 16 columns at the half
        // blocks' cell size, far less than the pane has.
        let file = png();
        let app = with_image(file.path().to_str().expect("UTF-8 path"));

        let (columns, rows) = image_cells(&screen(&app, 140, 20));

        assert_eq!(
            rows,
            4..=16,
            "every row of the pane's body, between its rules"
        );
        assert!(columns.end() - columns.start() > 16, "{columns:?}");
    }

    #[test]
    fn a_session_that_comes_back_loads_its_image_afresh() {
        let file = png();
        let mut app = with_image(file.path().to_str().expect("UTF-8 path"));
        let pictured = app.active().expect("the pictured session").clone();
        let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks());
        screen_in(&app, &mut view, 140, 20);

        // A green picture under the same path shows only once the image is
        // read again, so the colours say whether the viewer was kept.
        image::RgbImage::from_pixel(160, 160, image::Rgb([0, 255, 0]))
            .save(file.path())
            .expect("png is written");
        let green = |backend: &TestBackend| {
            backend
                .buffer()
                .content()
                .iter()
                .any(|cell| [cell.bg, cell.fg].contains(&Color::Rgb(0, 255, 0)))
        };
        let backend = screen_in(&app, &mut view, 140, 20);
        assert!(!green(&backend), "a redraw keeps the image as loaded");

        // While the other session is drawn, the pictured one has left the
        // queue; when it arrives again, its image is read from the file.
        app.add(SessionState::new(
            "other",
            serde_json::from_str(RELEASE).expect("parses"),
            None,
        ));
        app.remove("pictured");
        screen_in(&app, &mut view, 140, 20);
        app.add(pictured);
        app.remove("other");
        let backend = screen_in(&app, &mut view, 140, 20);
        assert!(green(&backend), "{backend}");
    }

    /// A session with one question showing `image` with `caption`.
    fn with_captioned_image(image: &str, caption: &str) -> App {
        app(&[(
            "pictured",
            &format!(
                r#"{{"asqr": 2, "questions": [{{"id": "q", "text": "Which draft?", "kind": "single",
                    "context": [{{"type": "image", "title": "Draft 3", "path": {image:?}, "caption": {caption:?}}}],
                    "options": [{{"id": "a", "label": "This one"}}]}}]}}"#
            ),
        )])
    }

    /// Whether `backend` shows anything of a green picture.
    fn shows_green(backend: &TestBackend) -> bool {
        backend
            .buffer()
            .content()
            .iter()
            .any(|cell| [cell.bg, cell.fg].contains(&Color::Rgb(0, 255, 0)))
    }

    #[test]
    fn a_caption_shows_under_its_image_in_the_pane() {
        let file = png();
        let app = with_captioned_image(
            file.path().to_str().expect("UTF-8 path"),
            "Prompt: a chameleon on a branch, warm light",
        );

        let below = screen(&app, 80, 24);
        let (_, rows) = image_cells(&below);
        let (_, caption) = find(below.buffer(), "Prompt: a chameleon");
        assert_eq!(
            caption,
            rows.end() + 2,
            "a blank row between them:\n{below}"
        );
        insta::assert_snapshot!("captioned_image_below_80x24", below);
        insta::assert_snapshot!("captioned_image_beside_120x30", screen(&app, 120, 30));
    }

    #[test]
    fn a_caption_too_long_for_its_image_shows_alone_and_names_z() {
        let file = png();
        let items: Vec<String> = (1..=12).map(|n| format!("- note {n}")).collect();
        let app =
            with_captioned_image(file.path().to_str().expect("UTF-8 path"), &items.join("\n"));

        let backend = screen(&app, 80, 24);

        assert!(
            backend.to_string().contains("z shows the image"),
            "{backend}"
        );
        insta::assert_snapshot!("caption_alone_80x24", backend);
    }

    #[test]
    fn z_from_a_pane_lays_the_same_image_out_alone() {
        let file = png();
        let mut app =
            with_captioned_image(file.path().to_str().expect("UTF-8 path"), "Draft 3 notes");
        let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks());
        let shown = screen_handing_on_pane(&mut app, &mut view, 120, 30);
        assert!(shown.to_string().contains("Draft 3 notes"), "{shown}");

        // A green picture under the same path would show only if the file
        // were read again.
        image::RgbImage::from_pixel(160, 160, image::Rgb([0, 255, 0]))
            .save(file.path())
            .expect("png is written");
        keys(&mut app, "z");
        let full = screen_handing_on_pane(&mut app, &mut view, 120, 30);

        assert!(!shows_green(&full), "the image as read first:\n{full}");
        assert!(
            !full.to_string().contains("Draft 3 notes"),
            "no caption:\n{full}"
        );
        image_cells(&full);
        insta::assert_snapshot!("captioned_image_full_screen_120x30", full);
    }

    /// After a switch, a session of the new queue may have the id of one of
    /// the old queue: what the old one showed is not kept for it.
    #[test]
    fn a_view_set_to_another_queue_reads_its_entries_afresh() {
        let file = png();
        let app = with_captioned_image(file.path().to_str().expect("UTF-8 path"), "Draft 3");
        let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks());
        screen_in(&app, &mut view, 120, 30);
        image::RgbImage::from_pixel(160, 160, image::Rgb([0, 255, 0]))
            .save(file.path())
            .expect("png is written");

        view.set_queue("work", true);
        let switched = screen_in(&app, &mut view, 120, 30);

        assert!(shows_green(&switched), "read again:\n{switched}");
        assert_eq!(view.named_queue(), Some("work"));
        assert!(
            title_line(&switched).ends_with("work · 1 waiting"),
            "{switched}"
        );
        view.set_queue("default", false);
        assert_eq!(view.named_queue(), None);
    }

    #[test]
    fn z_from_the_hint_shows_the_caption_then_the_image_alone() {
        let file = png();
        let mut app =
            with_captioned_image(file.path().to_str().expect("UTF-8 path"), "Draft 3 notes");
        let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks());
        let hint = screen_handing_on_pane(&mut app, &mut view, 80, 19);
        assert!(
            !hint.to_string().contains("Draft 3 notes"),
            "only the hint:\n{hint}"
        );

        keys(&mut app, "z");
        let first = screen_handing_on_pane(&mut app, &mut view, 80, 19);
        assert!(first.to_string().contains("Draft 3 notes"), "{first}");
        assert!(first.to_string().contains(" z  image "), "{first}");
        insta::assert_snapshot!("captioned_image_full_screen_from_the_hint_80x19", first);

        keys(&mut app, "z");
        let second = screen_handing_on_pane(&mut app, &mut view, 80, 19);
        assert!(!second.to_string().contains("Draft 3 notes"), "{second}");

        keys(&mut app, "z");
        let back = screen_handing_on_pane(&mut app, &mut view, 80, 19);
        assert!(
            !back.to_string().contains("Draft 3 notes"),
            "back at the hint:\n{back}"
        );
        assert!(!app.active().expect("waiting").full_screen());
    }

    /// A session with one question showing `image` at its natural size.
    fn with_image_kept_small(image: &str) -> App {
        app(&[(
            "pictured",
            &format!(
                r#"{{"asqr": 2, "questions": [{{"id": "q", "text": "Which one?", "kind": "single",
                    "context": [{{"type": "image", "path": {image:?}, "enlarge": false}}],
                    "options": [{{"id": "a", "label": "This one"}}]}}]}}"#
            ),
        )])
    }

    #[test]
    fn an_image_that_does_not_enlarge_keeps_its_size_in_the_pane_and_full_screen() {
        // The 160 pixels take 16 columns and 8 rows at the half blocks'
        // cell size of 10×20 pixels.
        let file = png();
        let mut app = with_image_kept_small(file.path().to_str().expect("UTF-8 path"));

        let (columns, rows) = image_cells(&screen(&app, 140, 20));
        assert_eq!((columns, rows), (72..=87, 4..=11), "in the pane");

        keys(&mut app, "z");
        let (columns, rows) = image_cells(&screen(&app, 140, 20));
        assert_eq!(
            (columns.end() - columns.start(), rows.end() - rows.start()),
            (15, 7),
            "full screen too"
        );
    }

    #[test]
    fn an_image_that_does_not_enlarge_still_shrinks_to_fit() {
        let file = png_of(2000);
        let app = with_image_kept_small(file.path().to_str().expect("UTF-8 path"));

        let (_, rows) = image_cells(&screen(&app, 140, 20));

        assert_eq!(rows, 4..=16, "the pane's body, no more");
    }

    /// A load that panics ends asqr on the next frame, also one that draws
    /// no pane, as the review does: the run loop draws again once the load
    /// woke it, whatever it shows.
    #[test]
    #[should_panic(expected = "loading a context entry panicked: boom")]
    fn a_panic_while_loading_surfaces_on_a_frame_without_a_pane() {
        let file = png();
        let mut app = with_image(file.path().to_str().expect("UTF-8 path"));
        let woken = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let theirs = std::sync::Arc::clone(&woken);
        let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks())
            .waiting(std::time::Duration::ZERO)
            .wake_on_load(move || {
                theirs.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            });
        let gate = Gate::default();
        let held = gate.clone();
        view.tab
            .viewers
            .building(std::sync::Arc::new(move |_, _, _, _| {
                held.wait();
                panic!("boom")
            }));
        measured_in(&app, &mut view, 140, 24);

        keys(&mut app, "l");
        assert!(app.active().expect("a session").on_review());
        gate.open();
        test_support::wait_until(&woken, 1);
        measured_in(&app, &mut view, 140, 24);
    }

    /// The `z` view shows one entry at another size than the pane; nothing
    /// loads ahead for it.
    #[test]
    fn the_full_screen_view_loads_nothing_ahead() {
        let mut app = app(&[(
            "pictured",
            r#"{"asqr": 2, "questions": [{"id": "q", "text": "Which one?", "kind": "single",
                "context": [{"type": "code", "content": "question"}],
                "options": [{"id": "a", "label": "A"},
                  {"id": "b", "label": "B", "context": [{"type": "code", "content": "b"}]}]}]}"#,
        )]);
        let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks());

        keys(&mut app, "z");
        measured_in(&app, &mut view, 140, 24);

        assert_eq!(view.tab.viewers.pending(), [], "the entry shown is loaded");
        assert_eq!(view.tab.viewers.queued(), []);
    }

    /// A view whose terminal speaks the Kitty protocol.
    fn kitty_view() -> View<'static> {
        View::for_tests("q", PaneLayout::Auto, Images::kitty())
    }

    /// The Kitty ids the deletes after the last frame of `view` name.
    fn deleted(view: &View) -> Vec<u32> {
        view.kitty_book().after_frame().ids().to_vec()
    }

    /// The Kitty ids of the images `view` holds after drawing `app` with
    /// an image shown.
    fn shown_kitty_images(app: &App, view: &mut View) -> Vec<u32> {
        measured_in(app, view, 140, 24);
        assert_eq!(deleted(view), Vec::<u32>::new(), "nothing went yet");
        view.tab.viewers.held_images()
    }

    /// The last session leaving draws the empty queue, which shows no
    /// tab, and its images still go with it in that frame.
    #[test]
    fn the_images_of_the_last_session_are_deleted_after_the_empty_queue_is_drawn() {
        let file = png();
        let mut app = with_image(file.path().to_str().expect("UTF-8 path"));
        let mut view = kitty_view();
        let shown = shown_kitty_images(&app, &mut view);
        assert_eq!(shown.len(), 1, "{shown:?}");

        app.remove("pictured");
        measured_in(&app, &mut view, 140, 24);
        assert_eq!(deleted(&view), shown);

        measured_in(&app, &mut view, 140, 24);
        assert_eq!(deleted(&view), Vec::<u32>::new(), "deleted once");
    }

    #[test]
    fn the_images_of_a_session_are_deleted_after_a_frame_too_small_to_draw() {
        let file = png();
        let mut app = with_image(file.path().to_str().expect("UTF-8 path"));
        let mut view = kitty_view();
        let shown = shown_kitty_images(&app, &mut view);

        app.remove("pictured");
        measured_in(&app, &mut view, 40, 10);

        assert_eq!(deleted(&view), shown);
    }

    /// Where tmux drops Kitty transfers from a hidden pane, the images
    /// forgotten on regaining the focus go with the next draw, which sends
    /// them again.
    #[test]
    fn images_forgotten_on_regaining_the_focus_are_deleted_after_the_next_frame() {
        let file = png();
        let app = with_image(file.path().to_str().expect("UTF-8 path"));
        let mut view = View::for_tests(
            "q",
            PaneLayout::Auto,
            Images::kitty_through(Passthrough::WhileVisible),
        );
        let shown = shown_kitty_images(&app, &mut view);

        view.focus_gained(Instant::now());
        measured_in(&app, &mut view, 140, 24);

        assert_eq!(deleted(&view), shown);
        assert_ne!(view.tab.viewers.held_images(), shown, "sent anew");
    }

    // -----------------------------------------------------------------
    // Overlays over Kitty images
    // -----------------------------------------------------------------

    /// The id the first image of [`kitty_beside`] goes out under. It has a
    /// high byte, which a placeholder names only with its third mark.
    const KITTY_ID: u32 = 0x2A00_0001;

    /// A view whose terminal speaks the Kitty protocol, with the pane
    /// beside the question and ids from [`KITTY_ID`] on.
    fn kitty_beside() -> View<'static> {
        View::for_tests(
            "q",
            PaneLayout::Beside,
            Images::with_ids(Graphics::KITTY, (0..100).map(|n| KITTY_ID + n)),
        )
    }

    /// A session with one question showing `image`, and an intro.
    fn with_image_and_intro(image: &str) -> App {
        app(&[(
            "pictured",
            &format!(
                r#"{{"asqr": 2, "intro": "Fruit", "questions": [{{"id": "q", "text": "Which one?",
                    "kind": "single", "context": [{{"type": "image", "path": {image:?}}}],
                    "options": [{{"id": "a", "label": "This one"}}]}}]}}"#
            ),
        )])
    }

    /// A two-colour PNG of `width`×`height` pixels.
    fn wide_png(width: u32, height: u32) -> tempfile::NamedTempFile {
        let file = tempfile::Builder::new()
            .suffix(".png")
            .tempfile()
            .expect("temp file");
        let image = image::RgbImage::from_fn(width, height, |x, _| {
            if x < width / 2 {
                image::Rgb([255, 0, 0])
            } else {
                image::Rgb([0, 0, 255])
            }
        });
        image.save(file.path()).expect("png is written");
        file
    }

    /// The top left cell of the one Kitty image `buf` shows whole.
    fn kitty_origin(buf: &Buffer) -> (u16, u16) {
        let cells = testing::placeholder_cells(buf);
        let left = cells.iter().map(|(x, _)| *x).min().expect("an image");
        let top = cells.iter().map(|(_, y)| *y).min().expect("an image");
        (left, top)
    }

    /// Asserts that the terminal places every Kitty placeholder in `buf`
    /// at its own cell of the image under [`KITTY_ID`] whose top left cell
    /// is `origin`, and returns how many there are.
    fn assert_kitty_cells_placed(buf: &Buffer, (left, top): (u16, u16), what: &str) -> usize {
        let placed = testing::kitty_positions(buf);
        let lost: Vec<_> = placed
            .iter()
            .filter(|((x, y), position)| *position != Some((y - top, x - left, KITTY_ID)))
            .collect();
        assert!(
            lost.is_empty(),
            "{what}: {} of {} cells misplaced: {lost:?}",
            lost.len(),
            placed.len()
        );
        placed.len()
    }

    /// Whether some placeholder in `buf` right of the image's first column
    /// has no placeholder on its left: a cell beside an overlay.
    fn a_placeholder_follows_a_gap(buf: &Buffer, (left, _): (u16, u16)) -> bool {
        let cells = testing::placeholder_cells(buf);
        cells
            .iter()
            .any(|&(x, y)| x > left && !cells.contains(&(x - 1, y)))
    }

    /// The cells of `buf` that hold a Kitty command.
    fn sending(buf: &Buffer) -> usize {
        buf.content()
            .iter()
            .filter(|cell| cell.symbol().contains("\x1b_G"))
            .count()
    }

    /// A terminal of `width`×`height` that keeps what it shows from one
    /// draw to the next, so each draw sends it only the cells that changed,
    /// as a real terminal gets them.
    fn kept_terminal(width: u16, height: u16) -> Terminal<TestBackend> {
        Terminal::new(TestBackend::new(width, height)).expect("test terminal")
    }

    /// Draws `app` with `view` on `terminal` and hands the app what the
    /// pane and the dialog showed, as the run loop does.
    fn draw_on(terminal: &mut Terminal<TestBackend>, app: &mut App, view: &mut View) {
        let mut drawn = Drawn::default();
        terminal
            .draw(|frame| drawn = draw(frame, app, view))
            .expect("draws");
        if let Some(page) = drawn.pane_page {
            app.set_pane_page(page);
        }
        if let Some(cut) = drawn.row_cut {
            app.set_row_cut(cut);
        }
        app.set_dialog_shown(drawn.invalid_dialog);
        app.set_session_shown(drawn.session_shown);
    }

    /// The help, the intro and the session list over the pane, and the
    /// help over the full-screen view, cover part of the image's rows. The
    /// cells right of each still show their part of the image, and once
    /// it closes, the cells ratatui writes again leave the whole image in
    /// place. The full-screen view takes only the help.
    ///
    /// The overlays are centred, so the images are wide enough to reach
    /// past their right edge: twice as wide as tall fills the pane beside
    /// the question, five times the full-screen view.
    #[test]
    fn an_overlay_over_a_kitty_image_leaves_the_cells_beside_it_in_place() {
        let in_pane = wide_png(400, 200);
        let full = wide_png(1000, 200);
        let in_pane = in_pane.path().to_str().expect("UTF-8 path");
        let full = full.path().to_str().expect("UTF-8 path");
        let cases = [
            ("the help", "?", in_pane, false),
            ("the intro", "i", in_pane, false),
            ("the session list", "L", in_pane, false),
            ("the help in full screen", "?", full, true),
        ];
        for (overlay, key, image, full_screen) in cases {
            let mut app = with_image_and_intro(image);
            if full_screen {
                keys(&mut app, "z");
            }
            let mut view = kitty_beside();
            let mut terminal = kept_terminal(200, 30);

            draw_on(&mut terminal, &mut app, &mut view);
            let origin = kitty_origin(terminal.backend().buffer());
            let whole = assert_kitty_cells_placed(terminal.backend().buffer(), origin, overlay);

            keys(&mut app, key);
            draw_on(&mut terminal, &mut app, &mut view);
            let buf = terminal.backend().buffer();
            let what = format!("under {overlay}");
            let beside = assert_kitty_cells_placed(buf, origin, &what);
            assert!(beside < whole, "{what}: it covers part of the image");
            assert!(
                a_placeholder_follows_a_gap(buf, origin),
                "{what}: cells of the image show right of it"
            );

            special(&mut app, KeyCode::Esc);
            draw_on(&mut terminal, &mut app, &mut view);
            let after = format!("after {overlay}");
            let shown = assert_kitty_cells_placed(terminal.backend().buffer(), origin, &after);
            assert_eq!(shown, whole, "{after}");
        }
    }

    /// The dialog of an invalid session over the pane covers part of the
    /// image's rows, as the overlays do, and leaves the cells beside it and,
    /// once a key closes it, the whole image in place.
    #[test]
    fn a_dialog_over_a_kitty_image_leaves_the_cells_beside_it_in_place() {
        let image = wide_png(400, 200);
        let mut app = with_image_and_intro(image.path().to_str().expect("UTF-8 path"));
        let mut view = kitty_beside();
        let mut terminal = kept_terminal(200, 30);

        draw_on(&mut terminal, &mut app, &mut view);
        let origin = kitty_origin(terminal.backend().buffer());
        let whole = assert_kitty_cells_placed(terminal.backend().buffer(), origin, "before");

        app.report_invalid(invalid("broken", &ERRORS));
        draw_on(&mut terminal, &mut app, &mut view);
        let buf = terminal.backend().buffer();
        let beside = assert_kitty_cells_placed(buf, origin, "under the dialog");
        assert!(beside < whole, "it covers part of the image");
        assert!(
            a_placeholder_follows_a_gap(buf, origin),
            "cells of the image show right of it"
        );

        special(&mut app, KeyCode::Char('x'));
        draw_on(&mut terminal, &mut app, &mut view);
        let shown = assert_kitty_cells_placed(terminal.backend().buffer(), origin, "after");
        assert_eq!(shown, whole);
    }

    /// Behind the help the screen is dim, but a Kitty placeholder's colour
    /// names its image, so the image's cells keep their style.
    #[test]
    fn the_cells_of_a_kitty_image_stay_as_drawn_behind_an_overlay() {
        let image = wide_png(400, 200);
        let mut app = with_image_and_intro(image.path().to_str().expect("UTF-8 path"));
        let mut view = kitty_beside();
        let mut terminal = kept_terminal(200, 30);
        draw_on(&mut terminal, &mut app, &mut view);

        keys(&mut app, "?");
        draw_on(&mut terminal, &mut app, &mut view);
        let buf = terminal.backend().buffer();

        let cells = testing::placeholder_cells(buf);
        assert!(!cells.is_empty(), "the image shows beside the help");
        for (x, y) in cells {
            let cell = &buf[(x, y)];
            assert!(
                !cell.modifier.contains(Modifier::DIM),
                "({x}, {y}): {cell:?}"
            );
        }
        assert!(
            buf[(1, 0)].modifier.contains(Modifier::DIM),
            "the rest is dim"
        );
    }

    /// An image first drawn while the help covers its first cell, as after
    /// a resize or on regaining the focus under tmux with the help open,
    /// still sends its data. The part beside the help shows at once, and
    /// once the help closes the terminal has the whole image.
    #[test]
    fn an_image_first_drawn_under_an_overlay_is_still_sent() {
        let file = png();
        let image = file.path().to_str().expect("UTF-8 path");
        // At 22 rows the help covers the whole image, at 23 and 24 its
        // first cell and the rows below it, but not all of its cells.
        for (width, height) in [(200, 22), (200, 23), (200, 24)] {
            let what = format!("{width}×{height} under the help");
            let mut app = with_image(image);
            let whole = screen_in(&app, &mut kitty_beside(), width, height);
            let origin = kitty_origin(whole.buffer());
            let whole = testing::placeholder_cells(whole.buffer()).len();
            let mut view = kitty_beside();
            let mut terminal = kept_terminal(width, height);
            keys(&mut app, "?");

            draw_on(&mut terminal, &mut app, &mut view);

            let buf = terminal.backend().buffer();
            assert!(
                !testing::placeholder_cells(buf).contains(&origin),
                "{what}: the help covers the image's first cell"
            );
            assert_eq!(sending(buf), 1, "{what}: the image is sent once");
            let shown = assert_kitty_cells_placed(buf, origin, &what);
            assert_eq!(shown == 0, height == 22, "{what}: {shown} cells show");

            special(&mut app, KeyCode::Esc);
            draw_on(&mut terminal, &mut app, &mut view);
            let after = format!("{width}×{height} after the help");
            let shown = assert_kitty_cells_placed(terminal.backend().buffer(), origin, &after);
            assert_eq!(shown, whole, "{after}");
        }
    }

    #[test]
    fn a_narrow_screen_shows_the_image_below_the_question() {
        let file = png();
        let app = with_image(file.path().to_str().expect("UTF-8 path"));

        let (_, rows) = image_cells(&screen(&app, 80, 24));

        // The question takes the six rows it needs, from row 4 on, and the
        // pane's blank row and header rule the next two.
        assert_eq!(*rows.start(), 12, "below the question text: {rows:?}");
    }

    #[test]
    fn the_option_under_the_cursor_shows_its_image_and_keeps_the_room() {
        let file = png();
        let long =
            "a description long enough to reach the right edge of a wide terminal ".repeat(3);
        let mut app = app(&[(
            "browsing",
            &format!(
                r#"{{"asqr": 2, "questions": [{{"id": "q", "text": "Which one?", "kind": "single",
                    "options": [{{"id": "a", "label": "Pictured", "context": [{{"type": "image", "path": {image:?}}}]}},
                                {{"id": "b", "label": "Plain", "description": {long:?}}}]}}]}}"#,
                image = file.path().to_str().expect("UTF-8 path"),
            ),
        )]);

        let (columns, _) = image_cells(&screen(&app, 140, 20));
        assert_eq!(*columns.start(), 72, "beside the options: {columns:?}");

        keys(&mut app, "j");
        let backend = screen(&app, 140, 20);
        let buffer = backend.buffer();
        let right_side_used = (4..buffer.area.height - 2)
            .flat_map(|y| (69..buffer.area.width).map(move |x| (x, y)))
            .any(|position| buffer[position].symbol() != " ");
        assert!(
            !right_side_used,
            "the text keeps its width while the area stays empty:\n{}",
            backend
        );
    }

    #[test]
    fn z_shows_the_image_full_screen() {
        let file = png();
        let mut app = with_image(file.path().to_str().expect("UTF-8 path"));
        keys(&mut app, "z");

        let (columns, rows) = image_cells(&screen(&app, 80, 20));

        assert!(
            *columns.start() < 30,
            "the whole width is used: {columns:?}"
        );
        assert!(
            rows.end() - rows.start() >= 10,
            "it fills the height: {rows:?}"
        );
    }

    #[test]
    fn a_missing_or_unreadable_image_shows_a_placeholder() {
        insta::assert_snapshot!(
            "missing_image",
            screen(&with_image("/nonexistent/x.png"), 80, 24)
        );

        let file = tempfile::Builder::new()
            .suffix(".png")
            .tempfile()
            .expect("temp file");
        std::fs::write(file.path(), "not a picture").expect("written");
        let text = screen(&with_image(file.path().to_str().expect("UTF-8")), 80, 24).to_string();
        assert!(text.contains("│ ✗ "), "{text}");
    }

    #[test]
    fn answers_show_on_their_questions_when_coming_back() {
        let mut app = app(&[("release", RELEASE)]);
        // Pick "Publish now", toggle nothing, type an own answer that does
        // not fit its line, then write a text answer and a note.
        keys(
            &mut app,
            "1jjjan own answer much longer than the rest of this line has room",
        );
        special(&mut app, KeyCode::Up);
        insta::assert_snapshot!("own_answer_unfocused_60x15", screen(&app, 60, 15));

        keys(&mut app, "l");
        keys(&mut app, "done");
        special(&mut app, KeyCode::Esc);
        keys(&mut app, "nfirst");
        app.handle(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL));
        keys(&mut app, "second");
        special(&mut app, KeyCode::Esc);
        // Leaving the note returns to the answer field; esc leaves it too.
        special(&mut app, KeyCode::Esc);
        insta::assert_snapshot!("text_answer_unfocused", screen(&app, 80, 24));

        keys(&mut app, "hh");
        insta::assert_snapshot!("single_picked", screen(&app, 80, 24));
        // A wider key bar has room for `backspace`, which clears the pick.
        insta::assert_snapshot!("single_picked_wide", screen(&app, 100, 24));
    }

    #[test]
    fn a_default_option_shows_its_marker_whatever_is_picked() {
        // A default with a two-line Markdown label, the asker's
        // recommendation, and a second question to move on to.
        let json = r#"{"asqr": 2, "title": "Release 0.3.0", "questions": [
            {"id": "channel", "header": "Channel", "kind": "single",
             "text": "Which release channel should this ship on?",
             "options": [
               {"id": "stable", "default": true,
                "label": "**stable**: the `0.3` line, tested for two weeks, ships to every user on the next update"},
               {"id": "beta", "label": "beta"},
               {"id": "nightly", "label": "nightly"}]},
            {"id": "notes", "header": "Notes?", "kind": "text", "text": "Anything for the notes?"}]}"#;
        let mut app = app(&[("release", json)]);

        insta::assert_snapshot!(
            "default_marker_under_the_cursor_60x24",
            screen(&app, 60, 24)
        );

        keys(&mut app, "j");
        insta::assert_snapshot!("default_marker_untouched_80x24", screen(&app, 80, 24));

        // `2` picks beta and moves on; `esc` leaves the text answer's
        // field and `h` comes back.
        keys(&mut app, "2");
        special(&mut app, KeyCode::Esc);
        keys(&mut app, "h");
        insta::assert_snapshot!("default_marker_beta_picked_80x24", screen(&app, 80, 24));
    }

    #[test]
    fn a_left_own_answer_row_stays_highlighted_above_the_notes() {
        let json = r#"{"asqr": 2, "questions": [{"id": "q", "text": "Name it", "kind": "single",
            "custom": true, "options": [{"id": "a", "label": "asqr"}]}]}"#;
        let mut app = app(&[("name", json)]);
        keys(&mut app, "jmine");
        special(&mut app, KeyCode::Esc);
        insta::assert_snapshot!(screen(&app, 60, 15));
    }

    #[test]
    fn an_own_answer_of_blanks_is_no_answer_anywhere() {
        let json = r#"{"asqr": 2, "questions": [{"id": "q", "text": "Name it", "kind": "single",
            "custom": true, "options": [{"id": "a", "label": "asqr"}]}]}"#;
        for (name, blank) in [("blanks", "  "), ("a line break", "\n")] {
            let mut app = app(&[("name", json)]);
            keys(&mut app, "j");
            app.paste(blank);

            let state = app.active().expect("the session");
            assert_eq!(
                state.answers()[0].custom.as_deref(),
                Some(blank),
                "{name}: the draft keeps the text as typed"
            );
            let backend = screen(&app, 60, 15);
            let rows = test_support::rows(backend.buffer());
            let own = rows
                .iter()
                .find(|row| row.contains('✎'))
                .expect("the own answer shows");
            assert!(own.contains("( ) ✎"), "{name}: not chosen\n{backend}");
            // Without header text the tab bar follows the title bar at once.
            assert!(rows[1].contains("☐ q"), "{name}: the tab\n{backend}");
            assert_eq!(state.counts().answered, 0, "{name}");
            assert_eq!(state.counts().skipped, 1, "{name}");
            assert!(
                result_answers(state.session(), &state.answers())[0].skipped,
                "{name}"
            );
        }
    }

    #[test]
    fn an_empty_text_answer_without_focus_shows_a_dash() {
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "ll");
        special(&mut app, KeyCode::Esc);
        insta::assert_snapshot!(screen(&app, 80, 24));
    }

    #[test]
    fn the_dash_of_an_empty_field_or_note_is_dim() {
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "ll");
        special(&mut app, KeyCode::Esc);
        let backend = screen(&app, 80, 24);

        for head in ["❯ ✎ ", "Notes: "] {
            let (x, y) = find(backend.buffer(), &format!("{head}—"));
            let dash = x + u16::try_from(columns(head)).expect("a short head");
            assert!(
                backend.buffer()[(dash, y)].modifier.contains(Modifier::DIM),
                "after {head:?}:\n{backend}"
            );
        }
    }

    #[test]
    fn a_one_line_field_with_a_length_shows_its_counter() {
        let mut app = app(&[("batch", EXAMPLE)]);
        keys(&mut app, "jjjjSnappy in holly");
        let backend = screen(&app, 100, 24);
        insta::assert_snapshot!(backend);

        // The counter ends the question's rows above the image and the
        // note is cut off. The marker keeps clear of the counter on the
        // right and goes to the blank start of its line.
        let (counter, row) = find(backend.buffer(), "15/125");
        assert_eq!(counter, 93, "{backend}");
        assert_eq!(find(backend.buffer(), "↓ more"), (1, row), "{backend}");
    }

    #[test]
    fn the_reject_field_has_its_own_keys() {
        let mut app = review_row_below_submit(2);
        keys(&mut app, "out of date");
        insta::assert_snapshot!(screen(&app, 80, 24));
    }

    #[test]
    fn the_session_note_field_has_its_own_keys() {
        let mut app = review_row_below_submit(1);
        keys(&mut app, "approved");
        insta::assert_snapshot!(screen(&app, 80, 24));
    }

    #[test]
    fn a_diff_entry_shows_its_diff_under_its_title() {
        let review = include_str!("../../../examples/sessions/retry-review.json");
        let titled = app(&[("review", review)]);

        insta::assert_snapshot!("diff_in_pane", screen(&titled, 120, 20));

        // Without a title the header names the file.
        let without_title = review.replace(r#""title": "Retry with backoff","#, "");
        let untitled = app(&[("review", &without_title)]);
        let text = screen(&untitled, 120, 20).to_string();
        assert!(text.contains("fetch.rs"), "{text}");
    }

    #[test]
    fn a_markdown_entry_shows_rendered_under_its_title() {
        let review = include_str!("../../../examples/sessions/retry-review.json");
        let mut titled = app(&[("review", review)]);
        keys(&mut titled, "l");
        insta::assert_snapshot!("markdown_in_pane", screen(&titled, 80, 24));

        // Inline Markdown without a title is named by its kind.
        let without_title = review.replace(r#""title": "short.md", "#, "");
        let mut untitled = app(&[("review", &without_title)]);
        keys(&mut untitled, "l");
        let text = screen(&untitled, 80, 24).to_string();
        assert!(text.contains(" markdown "), "{text}");
    }

    #[test]
    fn a_code_entry_shows_highlighted_with_line_numbers() {
        let app = app(&[(
            "code",
            r#"{"asqr": 2, "questions": [{"id": "q", "text": "Keep the retry?", "kind": "single",
                "context": [{"type": "code", "title": "fetch.rs",
                             "content": "pub fn fetch(url: &str) -> Response {\n    retry(|| get(url))\n}\n"}],
                "options": [{"id": "a", "label": "Yes"}]}]}"#,
        )]);

        let backend = screen(&app, 120, 20);

        insta::assert_snapshot!("code_in_pane", backend);
        let row = row_starting_with(&backend, "Keep the retry?");
        let line = test_support::rows(backend.buffer())[usize::from(row) + 1].clone();
        assert!(line.contains("1 pub fn fetch"), "{backend}");
        let start = line.find("pub fn").expect("the code line");
        let x = line[..start].chars().count() + "pub ".len();
        let x = u16::try_from(x).expect("a narrow screen");
        assert_eq!(
            backend.buffer()[(x, row + 1)].fg,
            Color::Indexed(5),
            "a highlighted keyword:\n{backend}"
        );
    }

    #[test]
    fn z_shows_any_entry_full_screen_with_its_header() {
        let review = include_str!("../../../examples/sessions/retry-review.json");
        let mut app = app(&[("review", review)]);
        keys(&mut app, "lz");
        insta::assert_snapshot!("markdown_full_screen", screen(&app, 80, 24));

        keys(&mut app, "z");
        let text = screen(&app, 80, 24).to_string();
        assert!(text.contains("pick one"), "z goes back:\n{text}");
    }

    /// A question with an own answer and a new file of more lines than
    /// the pane below the question has at 80×24.
    fn long_context() -> App {
        let lines: String = (1..=30).map(|line| format!("line {line}\\n")).collect();
        app(&[(
            "long",
            &format!(
                r#"{{"asqr": 2, "questions": [{{"id": "q", "text": "Merge it?", "kind": "single", "custom": true,
                    "context": [{{"type": "diff", "title": "Thirty lines", "new": {{"content": "{lines}"}}}}],
                    "options": [{{"id": "a", "label": "Yes"}}]}}]}}"#
            ),
        )])
    }

    /// The row of the screen whose text starts with `start` after the
    /// margin.
    fn row_starting_with(backend: &TestBackend, start: &str) -> u16 {
        let row = test_support::rows(backend.buffer())
            .iter()
            .position(|line| line.chars().skip(1).collect::<String>().starts_with(start))
            .unwrap_or_else(|| panic!("no row starts with {start}:\n{backend}"));
        u16::try_from(row).expect("a short screen")
    }

    /// The row of the screen that contains `text`.
    fn row_containing(backend: &TestBackend, text: &str) -> u16 {
        let row = test_support::rows(backend.buffer())
            .iter()
            .position(|line| line.contains(text))
            .unwrap_or_else(|| panic!("no row contains {text}:\n{backend}"));
        u16::try_from(row).expect("a short screen")
    }

    #[test]
    fn the_focused_pane_scrolls_and_shows_its_keys() {
        let mut app = long_context();
        let mut view = View::for_tests("default", PaneLayout::Auto, Images::half_blocks());
        let mut drawn = |app: &mut App| screen_handing_on_pane(app, &mut view, 80, 24);
        insta::assert_snapshot!("pane_unfocused", drawn(&mut app));

        special(&mut app, KeyCode::Tab);
        special(&mut app, KeyCode::PageDown);
        let backend = drawn(&mut app);
        insta::assert_snapshot!("pane_focused_scrolled", backend);
        // Below the question the header rule starts at the margin: `──`,
        // then the name and its blanks in columns 3 to 16, then the rule.
        let header = row_containing(&backend, " Thirty lines ");
        for x in 1..79 {
            let cell = &backend.buffer()[(x, header)];
            let expected = if (3..=16).contains(&x) {
                Modifier::REVERSED
            } else {
                Modifier::empty()
            };
            assert_eq!(
                (cell.fg, cell.modifier & !Modifier::BOLD),
                (Color::Yellow, expected),
                "the focused pane fills its name and draws its rule yellow, column {x}:\n{backend}"
            );
        }

        keys(&mut app, "?");
        insta::assert_snapshot!("pane_help", drawn(&mut app));
    }

    #[test]
    fn a_draw_says_whether_it_showed_a_tab_a_pane_and_a_field() {
        let mut view = View::for_tests("default", PaneLayout::Auto, Images::half_blocks());

        let (_, empty) = measured_in(&App::default(), &mut view, 80, 24);
        assert_eq!(empty.pane_page, None, "an empty queue shows no tab");
        assert_eq!(empty.intro_page, None);
        assert_eq!(empty.field_shape, None);

        let (_, without_pane) = measured_in(&app(&[("release", RELEASE)]), &mut view, 80, 24);
        assert_eq!(without_pane.pane_page, Some(None));
        assert_eq!(without_pane.intro_page, Some(Extent::default()));

        let mut app = long_context();
        keys(&mut app, "j");
        let (_, full) = measured_in(&app, &mut view, 80, 24);
        assert!(matches!(full.pane_page, Some(Some(_))), "the pane showed");
        assert!(full.field_shape.is_some(), "the own answer has the keys");

        let (_, small) = measured_in(&app, &mut view, 40, 10);
        assert_eq!(small.pane_page, None, "nothing of the last frame stays");
        assert_eq!(small.intro_page, None);
        assert_eq!(small.field_shape, None);
    }

    #[test]
    fn a_frame_too_small_for_asqr_keeps_the_pane_focus_and_the_full_screen() {
        let mut app = long_context();
        let mut view = View::for_tests("default", PaneLayout::Auto, Images::half_blocks());
        // What the run loop does after each frame.
        let mut drawn = |app: &mut App, width: u16, height: u16| {
            screen_handing_on_pane(app, &mut view, width, height);
        };
        drawn(&mut app, 80, 24);
        special(&mut app, KeyCode::Tab);
        drawn(&mut app, 80, 24);

        drawn(&mut app, 40, 10);
        drawn(&mut app, 80, 24);
        let state = app.active().expect("a session");
        assert!(state.pane_focused(), "the pane keeps the focus");

        keys(&mut app, "z");
        drawn(&mut app, 80, 24);
        drawn(&mut app, 40, 10);
        drawn(&mut app, 80, 24);
        let state = app.active().expect("a session");
        assert!(state.full_screen(), "the full-screen view stays");
        assert!(state.pane_focused());
    }

    #[test]
    fn the_full_screen_help_says_how_to_leave_the_full_screen() {
        let mut app = long_context();
        let mut view = View::for_tests("default", PaneLayout::Auto, Images::half_blocks());
        screen_handing_on_pane(&mut app, &mut view, 80, 24);
        // Entered from the pane, where "back to the question" would be wrong.
        special(&mut app, KeyCode::Tab);
        keys(&mut app, "z?");
        insta::assert_snapshot!("full_screen_help", screen_in(&app, &mut view, 80, 24));
    }

    #[test]
    fn the_text_cursor_hides_while_the_pane_has_the_focus() {
        let mut app = long_context();
        let mut view = View::for_tests("default", PaneLayout::Auto, Images::half_blocks());
        screen_handing_on_pane(&mut app, &mut view, 80, 24);
        keys(&mut app, "jmine");

        let typing = screen_in(&app, &mut view, 80, 24);
        let own = row_starting_with(&typing, "❯ (•) ✎");
        let reversed_in = |backend: &TestBackend, row: u16| {
            (0..80)
                .filter(|&x| {
                    backend.buffer()[(x, row)]
                        .modifier
                        .contains(Modifier::REVERSED)
                })
                .count()
        };
        assert_eq!(reversed_in(&typing, own), 1, "the cursor:\n{typing}");

        special(&mut app, KeyCode::Tab);
        let focused = screen_in(&app, &mut view, 80, 24);
        assert_eq!(reversed_in(&focused, own), 0, "no cursor:\n{focused}");
        assert!(focused.to_string().contains("mine"), "{focused}");
    }

    #[test]
    fn an_image_placeholder_taller_than_the_pane_scrolls() {
        let path = format!("/nonexistent/{}x.png", "deeper/".repeat(120));
        let mut app = with_image(&path);
        keys(&mut app, "z");

        let mut view = View::for_tests("default", PaneLayout::Auto, Images::half_blocks());
        insta::assert_snapshot!(screen_handing_on_pane(&mut app, &mut view, 80, 16));

        // The session has no header text, so at 16 rows the header takes no
        // row and the tab's area is 78×11: between its rules and right of
        // its edge the pane shows 9 lines of a body 76 columns wide. The
        // card there is 60 wide: its folder, `/nonexistent/` and six
        // `deeper/` on the first of its rows, then eight on each, takes 16
        // rows, so with the reason, the blank row, the name and the frame
        // the card has 21 lines.
        let text = screen_in(&app, &mut view, 80, 16).to_string();
        assert!(text.contains("1–9 of 21"), "{text}");
        assert!(
            text.contains("│ ✗ No such file"),
            "the reason first: {text}"
        );

        keys(&mut app, "G");
        let backend = screen_handing_on_pane(&mut app, &mut view, 80, 16);
        let buf = backend.buffer();
        // The bottom rule on the tab's last row names the last lines, and
        // the card's own frame ends on the body's last row, right of the
        // pane's edge.
        assert!(row(buf, 13).ends_with(" 13–21 of 21 ─"), "{backend}");
        let card_end = row(buf, 12);
        let card_end = card_end.trim_start().strip_prefix('│');
        assert!(
            card_end.is_some_and(|card| card.trim_start().starts_with('╰')),
            "{backend}"
        );
        assert!(
            row(buf, 11)
                .trim_end_matches(['│', ' '])
                .ends_with("deeper/"),
            "{backend}"
        );
    }

    #[test]
    fn a_card_shows_the_home_folder_as_a_tilde() {
        let app = with_image("/home/me/pictures/x.png");
        let mut view = View::for_tests("default", PaneLayout::Auto, Images::half_blocks())
            .home(Some("/home/me".into()));

        let text = screen_in(&app, &mut view, 80, 24).to_string();

        assert!(text.contains("│ ~/pictures/ "), "{text}");
        assert!(!text.contains("/home/me"), "{text}");
    }

    #[test]
    fn a_relative_image_path_shows_a_placeholder() {
        let text = screen(&with_image("images/x.png"), 80, 24).to_string();
        assert!(text.contains("relative path"), "{text}");
    }

    // -----------------------------------------------------------------
    // The reading width and the context layout
    // -----------------------------------------------------------------

    /// A question whose text and first option's description run far past
    /// the reading width, with `context` (a JSON member and its comma, or
    /// nothing) and an own answer.
    fn long_question(context: &str) -> App {
        let text = "A question text that goes on and on, ".repeat(8);
        let description = "a description that would fill a very wide line ".repeat(5);
        app(&[(
            "long",
            &format!(
                r#"{{"asqr": 2, "questions": [{{"id": "q", "text": {text:?}, "kind": "single", "custom": true, {context}
                    "options": [{{"id": "a", "label": "First", "description": {description:?}}}, {{"id": "b", "label": "Second"}}]}}]}}"#
            ),
        )])
    }

    /// The rightmost column with text in the rows of the tab, between the
    /// tab bar and the status line.
    fn rightmost_text_column(backend: &TestBackend) -> u16 {
        let buffer = backend.buffer();
        (4..buffer.area.height - 2)
            .flat_map(|y| (0..buffer.area.width).map(move |x| (x, y)))
            .filter(|&position| buffer[position].symbol() != " ")
            .map(|(x, _)| x)
            .max()
            .expect("the tab has text")
    }

    #[test]
    fn a_question_without_context_stays_within_the_reading_width() {
        let app = long_question("");
        // The text starts after the one-column margin, so its last column
        // is the reading width itself, or the last column inside the
        // margins where the terminal is narrower.
        for (reading, columns) in READING_WIDTHS {
            for width in [104, 120, 160, 230] {
                let backend = screen_reading(&app, reading, width, 30);
                let rightmost = rightmost_text_column(&backend);
                let most = columns.unwrap_or(u16::MAX).min(width - 2);
                assert!(
                    (most - 12..=most).contains(&rightmost),
                    "{reading:?} in {width} columns ends at {rightmost}:\n{backend}"
                );
            }
        }
        insta::assert_snapshot!("reading_width_160x30", screen(&app, 160, 30));
    }

    #[test]
    fn the_review_stays_within_the_reading_width() {
        let mut app = long_question("");
        keys(&mut app, "jj");
        keys(
            &mut app,
            &"an own answer much longer than any line ".repeat(6),
        );
        special(&mut app, KeyCode::Esc);
        keys(&mut app, "l");

        for (reading, columns) in READING_WIDTHS {
            let backend = screen_reading(&app, reading, 200, 24);
            assert_eq!(
                rightmost_text_column(&backend),
                columns.unwrap_or(198),
                "{reading:?}:\n{backend}"
            );
        }
    }

    #[test]
    fn new_settings_show_in_the_next_draw() {
        let file = png();
        let image = file.path().to_str().expect("UTF-8 path");
        let plain = long_question("");
        let pictured = long_question(&format!(
            r#""context": [{{"type": "image", "path": {image:?}}}],"#
        ));
        let mut view = View::for_tests("default", PaneLayout::Auto, Images::half_blocks());
        let rightmost = |view: &mut View| {
            let backend = screen_in(&plain, view, 160, 30);
            rightmost_text_column(&backend)
        };
        let image_start = |view: &mut View| {
            let backend = screen_in(&pictured, view, 230, 40);
            *image_cells(&backend).0.start()
        };
        assert!((88..=100).contains(&rightmost(&mut view)));
        assert_eq!(image_start(&mut view), 104, "beside");

        view.set_settings(&Settings {
            max_question_width: ReadingWidth::Columns80,
            context: PaneLayout::Below,
            ..Settings::default()
        });

        assert!((68..=80).contains(&rightmost(&mut view)), "80 columns");
        assert!(image_start(&mut view) < 10, "below");
    }

    #[test]
    fn the_reading_width_never_moves_context_between_beside_and_below() {
        let file = png();
        let image = file.path().to_str().expect("UTF-8 path");
        let with_context = long_question(&format!(
            r#""context": [{{"type": "image", "path": {image:?}}}],"#
        ));

        // The image starts four columns after the question's width, which
        // is half of the area up to the reading width.
        let cases = [
            (ReadingWidth::Columns80, 160, 82),
            (ReadingWidth::Columns100, 160, 82),
            (ReadingWidth::Columns120, 160, 82),
            (ReadingWidth::Full, 160, 82),
            (ReadingWidth::Columns80, 230, 84),
            (ReadingWidth::Columns100, 230, 104),
            (ReadingWidth::Columns120, 230, 117),
            (ReadingWidth::Full, 230, 117),
        ];
        for (reading, width, start) in cases {
            let backend = screen_reading(&with_context, reading, width, 40);
            let (columns, _) = image_cells(&backend);
            assert_eq!(
                *columns.start(),
                start,
                "{reading:?} in {width}:\n{backend}"
            );
        }
    }

    #[test]
    fn the_header_ends_where_the_question_text_ends() {
        let app = long_header();
        for (reading, columns) in READING_WIDTHS {
            let backend = screen_reading(&app, reading, 160, 30);
            let lines = test_support::rows(backend.buffer());
            let cap = columns.unwrap_or(158);

            for (row, line) in lines.iter().enumerate().take(4).skip(1) {
                let used = line.trim_end().chars().count();
                assert!(
                    used <= usize::from(cap) + 1,
                    "{reading:?} header row {row} ends at {used}:\n{backend}"
                );
            }
            let title_end = lines[0].find('…').expect("the title is cut");
            let title = lines[0][..title_end].chars().count();
            match columns {
                Some(columns) => assert_eq!(title, usize::from(columns), "{reading:?}:\n{backend}"),
                // The count at the right end leaves the title the rest of
                // the bar.
                None => assert!(
                    title > 120,
                    "{reading:?} cuts the title at {title}:\n{backend}"
                ),
            }
        }
    }

    #[test]
    fn the_intro_overlay_keeps_to_100_columns_whatever_the_reading_width() {
        let intro = "A long line of the intro that goes on and on. ".repeat(12);
        let session = format!(
            r#"{{"asqr": 2, "intro": {intro:?}, "questions": [{{"id": "q", "text": "?", "kind": "text"}}]}}"#
        );
        let mut app = app(&[("intro", &session)]);
        // The field has the keys on a text question: leave it first.
        special(&mut app, KeyCode::Esc);
        keys(&mut app, "i");

        let widest = |reading| {
            let backend = screen_reading(&app, reading, 160, 30);
            let frame = test_support::rows(backend.buffer())
                .into_iter()
                .filter(|row| row.contains('│'))
                .map(|row| row.trim_end().chars().count() - row.trim_start().chars().count())
                .max();
            (frame, backend)
        };
        let (narrow, _) = widest(ReadingWidth::Columns80);
        let (full, backend) = widest(ReadingWidth::Full);
        assert_eq!(narrow, full, "{backend}");
    }

    #[test]
    fn a_question_with_context_beside_is_narrower_than_one_without() {
        let file = png();
        let image = file.path().to_str().expect("UTF-8 path");
        let with_context = long_question(&format!(
            r#""context": [{{"type": "image", "path": {image:?}}}],"#
        ));

        // 160 columns leave 158 inside the margins: 78 for the question,
        // the separator and 79 for the pane, its edge and a blank before
        // the image.
        let backend = screen(&with_context, 160, 30);
        let (columns, _) = image_cells(&backend);
        assert_eq!(*columns.start(), 82, "{backend}");
        let text_columns = (4..28)
            .flat_map(|y| (0..79).map(move |x| (x, y)))
            .filter(|&position| backend.buffer()[position].symbol() != " ")
            .map(|(x, _)| x)
            .max();
        assert!(
            text_columns.is_some_and(|column| (70..=78).contains(&column)),
            "the question wraps within its 78 columns: {text_columns:?}"
        );
    }

    #[test]
    fn a_terminal_too_small_for_the_context_shows_a_hint() {
        // The session has no header text, so on a terminal this low the
        // header takes no row, and 80×19 leaves 78×14 for the tab: beside
        // needs 101 columns, below 8 rows for the context with the
        // question at half the height.
        insta::assert_snapshot!(
            "context_hint_80x19",
            screen(&with_image("/pictures/x.png"), 80, 19)
        );
    }

    #[test]
    fn the_context_hint_and_the_cut_intro_put_esc_first_while_a_field_has_the_keys() {
        let mut app = app(&[(
            "pictured",
            r#"{"asqr": 2, "intro": "First line of the intro\nsecond line\nthird line\nfourth line",
                "questions": [{"id": "q", "text": "Which one?", "kind": "single", "custom": true,
                "context": [{"type": "image", "path": "/pictures/x.png"}], "options": [{"id": "a", "label": "This one"}]}]}"#,
        )]);
        let rows = |app: &App| test_support::rows(screen(app, 80, 20).buffer());
        let unfocused = rows(&app);
        assert!(
            unfocused.iter().any(|row| row.contains("… i: more")),
            "{unfocused:#?}"
        );
        assert!(
            unfocused.iter().any(|row| row.contains("· z: full screen")),
            "{unfocused:#?}"
        );

        keys(&mut app, "j");

        let backend = screen(&app, 80, 20);
        let typing = test_support::rows(backend.buffer());
        assert!(
            typing.iter().any(|row| row.contains("… esc, i: more")),
            "{typing:#?}"
        );
        assert!(
            typing
                .iter()
                .any(|row| row.contains("· esc, z: full screen")),
            "{typing:#?}"
        );
        insta::assert_snapshot!("context_hint_in_a_field_80x20", backend);
    }

    #[test]
    fn the_cut_intro_puts_esc_first_in_a_text_answer() {
        let mut app = long_header();
        keys(&mut app, "ll");

        insta::assert_snapshot!("intro_cut_in_a_field_80x24", screen(&app, 80, 24));
    }

    #[test]
    fn at_80_columns_the_bottom_rule_offers_tab_where_the_key_bar_has_no_room() {
        let lines: String = (1..=30).map(|line| format!("line {line}\\n")).collect();
        let app = app(&[(
            "long",
            &format!(
                r#"{{"asqr": 2, "questions": [{{"id": "q", "text": "Merge which?", "kind": "multi", "custom": true,
                    "context": [{{"type": "diff", "title": "Thirty lines", "new": {{"content": "{lines}"}}}}],
                    "options": [{{"id": "a", "label": "This"}}, {{"id": "b", "label": "That"}}]}}]}}"#
            ),
        )]);

        let backend = screen(&app, 80, 24);
        let rows = test_support::rows(backend.buffer());

        let key_bar = rows.last().expect("a key bar");
        assert!(!key_bar.contains("tab"), "no room for tab: {key_bar}");
        // Above the status line and the key bar.
        let bottom = &rows[rows.len() - 3];
        assert!(bottom.trim_end().ends_with(" · tab ──"), "{backend}");
    }

    #[test]
    fn the_smallest_ledge_beside_fits_a_15_row_terminal() {
        let lines: String = (1..=30).map(|line| format!("line {line}\\n")).collect();
        let app = app(&[(
            "low",
            &format!(
                r#"{{"asqr": 2, "from": "code review", "intro": "One line of intro, and a second\nthat the low screen cuts.",
                    "questions": [{{"id": "q", "text": "Merge it?", "kind": "single",
                    "context": [{{"type": "code", "title": "Thirty lines", "content": "{lines}"}}],
                    "options": [{{"id": "a", "label": "Yes"}}]}}]}}"#
            ),
        )]);

        // 15 rows leave the tab 8 under the `from` line and one of the
        // intro: the header rule, 6 rows of body and the bottom rule.
        let backend = screen(&app, 120, 15);
        let rows = test_support::rows(backend.buffer());
        assert!(rows[5].contains("╭─ Thirty lines "), "{backend}");
        assert!(rows[12].contains("╰─"), "{backend}");
        assert!(
            rows[12].trim_end().ends_with(" 1–6 of 30 · tab ─"),
            "{backend}"
        );
        insta::assert_snapshot!("smallest_ledge_beside_120x15", backend);
    }

    #[test]
    fn a_layout_asked_for_wins_while_it_fits() {
        let file = png();
        let app = with_image(file.path().to_str().expect("UTF-8 path"));

        // 140×40 is landscape, where auto puts the image beside.
        let backend = screen_in(
            &app,
            &mut View::for_tests("q", PaneLayout::Below, Images::half_blocks()),
            140,
            40,
        );
        let (columns, rows) = image_cells(&backend);
        assert_eq!(
            (*columns.start(), *rows.start()),
            (1, 12),
            "under the question's six rows, the blank row and the header rule:\n{backend}"
        );

        // 110×70 is portrait, where auto puts the image below; 108 columns
        // inside the margins give the question its 60 and the pane the
        // rest after the separator, the image after the pane's edge and a
        // blank.
        let backend = screen_in(
            &app,
            &mut View::for_tests("q", PaneLayout::Beside, Images::half_blocks()),
            110,
            70,
        );
        let (columns, rows) = image_cells(&backend);
        assert_eq!((*columns.start(), *rows.start()), (64, 5), "{backend}");
    }

    #[test]
    fn a_resize_to_a_nearly_square_shape_keeps_the_arrangement_shown() {
        let file = png();
        let app = with_image(file.path().to_str().expect("UTF-8 path"));
        // 192×106 leaves 190×100 for the tab, a shape of 0.95.
        let (columns, rows) = image_cells(&screen(&app, 192, 106));
        assert_eq!(
            (*columns.start(), *rows.start()),
            (1, 12),
            "shown fresh, it is below"
        );

        let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks());
        screen_in(&app, &mut view, 230, 60);
        let (columns, rows) = image_cells(&screen_in(&app, &mut view, 192, 106));
        assert_eq!(
            (*columns.start(), *rows.start()),
            (98, 5),
            "after beside, it stays beside"
        );
    }

    // -----------------------------------------------------------------
    // The question's height above its context
    // -----------------------------------------------------------------

    /// The entry of every question with context in these tests.
    fn code_entry() -> serde_json::Value {
        serde_json::json!([{"type": "code", "title": "ctx.rs", "content": "fn main() {}\n"}])
    }

    /// A single question with `options` options without descriptions.
    /// Its text, hint and blank line, the options, and the blank line and
    /// `Notes` take `options + 5` rows.
    fn choice(id: &str, options: usize, context: bool) -> serde_json::Value {
        let options: Vec<_> = (1..=options)
            .map(|index| serde_json::json!({"id": format!("o{index}"), "label": format!("Option {index}")}))
            .collect();
        let mut question =
            serde_json::json!({"id": id, "text": "?", "kind": "single", "options": options});
        if context {
            question["context"] = code_entry();
        }
        question
    }

    /// A text question with context and a length. Its text, hint and blank
    /// line, the answer and the row for its counter, and the blank line
    /// and `Notes` take 7 rows while the answer fits one line.
    fn typed(id: &str) -> serde_json::Value {
        serde_json::json!({"id": id, "text": "?", "kind": "text",
                           "length": {"warn": 500}, "context": code_entry()})
    }

    fn shaped(questions: &[serde_json::Value]) -> String {
        serde_json::json!({"asqr": 2, "questions": questions}).to_string()
    }

    /// The rows the question asks for above its context, measured in the
    /// tab area of a 60×30 terminal, or `width` columns of it.
    fn need(app: &App, view: &mut View, width: u16) -> usize {
        let state = app.active().expect("a session is waiting");
        view.tab.question_height.need(
            state,
            Rect::new(1, 5, width, 24),
            MarkdownLook::new(false),
            ReadingWidth::default(),
        )
    }

    fn ctrl_j(app: &mut App) {
        app.handle(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL));
    }

    #[test]
    fn below_the_question_takes_what_the_tallest_question_with_context_needs() {
        // name, questions, rows on every tab
        let cases = [
            (
                "equal questions",
                vec![
                    choice("a", 3, true),
                    choice("b", 3, true),
                    choice("c", 3, true),
                ],
                8,
            ),
            (
                "one tall question",
                vec![
                    choice("a", 2, true),
                    choice("b", 9, true),
                    choice("c", 2, true),
                ],
                14,
            ),
            ("a text question", vec![typed("t"), choice("a", 1, true)], 7),
            (
                "a taller question without context",
                vec![choice("a", 2, true), choice("b", 12, false)],
                7,
            ),
        ];
        for (name, questions, rows) in cases {
            let mut app = app(&[("shape", &shaped(&questions))]);
            let mut view = View::for_tests("q", PaneLayout::Below, Images::half_blocks());
            for tab in 0..questions.len() {
                assert_eq!(need(&app, &mut view, 58), rows, "{name}, tab {tab}");
                special(&mut app, KeyCode::Right);
            }
        }
    }

    #[test]
    fn typing_grows_the_need_at_once_and_it_shrinks_only_after_leaving_the_field() {
        let mut app = app(&[("shape", &shaped(&[typed("t"), choice("a", 1, true)]))]);
        let mut view = View::for_tests("q", PaneLayout::Below, Images::half_blocks());
        assert_eq!(need(&app, &mut view, 58), 7);

        keys(&mut app, "abc");
        assert_eq!(need(&app, &mut view, 58), 7, "the line is not full yet");
        ctrl_j(&mut app);
        assert_eq!(need(&app, &mut view, 58), 8, "a new line grows it at once");
        keys(&mut app, "d");
        ctrl_j(&mut app);
        assert_eq!(need(&app, &mut view, 58), 9);

        special(&mut app, KeyCode::Backspace);
        special(&mut app, KeyCode::Backspace);
        assert_eq!(
            need(&app, &mut view, 58),
            9,
            "deleting lines keeps the height while the field has the keys"
        );
        special(&mut app, KeyCode::Esc);
        assert_eq!(need(&app, &mut view, 58), 8, "leaving the field lowers it");
    }

    #[test]
    fn the_cursor_after_a_full_line_counts_only_while_typing() {
        let mut app = app(&[("shape", &shaped(&[typed("t")]))]);
        let mut view = View::for_tests("q", PaneLayout::Below, Images::half_blocks());

        // `❯ ✎ ` and 54 characters fill the 58 columns, so the cursor's
        // blank starts a line of its own on the screen.
        keys(&mut app, &"x".repeat(54));
        let backend = screen_in(&app, &mut view, 60, 30);
        let rows = test_support::rows(backend.buffer());
        let answer = rows
            .iter()
            .position(|row| row.contains('✎'))
            .expect("the answer is on screen");
        assert_eq!(rows[answer + 1].trim(), "", "{backend}");
        assert_eq!(need(&app, &mut view, 58), 8);
        special(&mut app, KeyCode::Esc);
        assert_eq!(need(&app, &mut view, 58), 7, "without the cursor");
    }

    #[test]
    fn moving_the_focus_into_the_pane_counts_as_leaving_the_field() {
        let mut app = app(&[("shape", &shaped(&[typed("t")]))]);
        let mut view = View::for_tests("q", PaneLayout::Below, Images::half_blocks());
        ctrl_j(&mut app);
        ctrl_j(&mut app);
        assert_eq!(need(&app, &mut view, 58), 9);
        special(&mut app, KeyCode::Backspace);
        assert_eq!(need(&app, &mut view, 58), 9);

        screen_handing_on_pane(&mut app, &mut view, 60, 30);
        special(&mut app, KeyCode::Tab);
        assert!(app.active().is_some_and(SessionState::pane_focused));
        assert_eq!(need(&app, &mut view, 58), 8);
    }

    #[test]
    fn typing_to_an_exact_fill_keeps_the_last_row_in_view() {
        let mut app = app(&[("shape", &shaped(&[typed("t")]))]);
        let mut view = View::for_tests("q", PaneLayout::Below, Images::half_blocks());
        let notes = |backend: &TestBackend| {
            test_support::rows(backend.buffer())
                .iter()
                .any(|row| row.starts_with(" Notes: —"))
        };
        let top = pane_row(&screen_in(&app, &mut view, 80, 24));

        // `❯ ✎ ` and 74 letters fill the 78 columns, so the cursor's blank
        // takes a row of its own, which counts while the field has the
        // keys.
        keys(&mut app, &"x".repeat(74));
        let backend = screen_in(&app, &mut view, 80, 24);
        assert!(notes(&backend), "{backend}");
        assert!(!backend.to_string().contains("↓ more"), "{backend}");
        assert_eq!(pane_row(&backend), top + 1, "{backend}");

        special(&mut app, KeyCode::Backspace);
        let backend = screen_in(&app, &mut view, 80, 24);
        assert_eq!(pane_row(&backend), top + 1, "kept while typing:\n{backend}");
        special(&mut app, KeyCode::Esc);
        let backend = screen_in(&app, &mut view, 80, 24);
        assert_eq!(pane_row(&backend), top, "{backend}");
        assert!(notes(&backend), "{backend}");
    }

    /// A text question typed into until it took 9 rows, then cut back to
    /// 8 while its field keeps the keys.
    fn typed_and_cut_back(id: &str) -> App {
        let mut app = app(&[(id, &shaped(&[typed("t")]))]);
        ctrl_j(&mut app);
        ctrl_j(&mut app);
        special(&mut app, KeyCode::Backspace);
        app
    }

    #[test]
    fn a_resize_a_replaced_file_or_another_session_measure_afresh() {
        let mut app = typed_and_cut_back("shape");
        let mut view = View::for_tests("q", PaneLayout::Below, Images::half_blocks());
        ctrl_j(&mut app);
        assert_eq!(need(&app, &mut view, 58), 9);
        special(&mut app, KeyCode::Backspace);
        assert_eq!(need(&app, &mut view, 58), 9, "kept while typing");
        assert_eq!(need(&app, &mut view, 78), 8, "after a resize");

        ctrl_j(&mut app);
        assert_eq!(need(&app, &mut view, 78), 9);
        special(&mut app, KeyCode::Backspace);
        app.add(SessionState::new(
            "shape",
            serde_json::from_str(&shaped(&[typed("t")])).expect("parses"),
            None,
        ));
        assert_eq!(
            app.active().map(SessionState::focus),
            Some(Focus::Field),
            "the replacement keeps the typed answer, and its field has the keys"
        );
        assert_eq!(need(&app, &mut view, 78), 8, "after the file was replaced");

        let mut other = typed_and_cut_back("other");
        let mut view = View::for_tests("q", PaneLayout::Below, Images::half_blocks());
        ctrl_j(&mut other);
        assert_eq!(need(&other, &mut view, 58), 9);
        other.add(SessionState::new(
            "next",
            serde_json::from_str(&shaped(&[typed("t")])).expect("parses"),
            None,
        ));
        other.remove("other");
        assert_eq!(
            other.active().map(SessionState::focus),
            Some(Focus::Field),
            "the next session's field has the keys"
        );
        assert_eq!(need(&other, &mut view, 58), 7, "in another session");
    }

    #[test]
    fn the_rows_of_the_other_questions_are_kept_per_width_and_revision() {
        let questions = [
            choice("a", 2, true),
            choice("b", 2, true),
            choice("c", 9, false),
        ];
        let mut app = app(&[("shape", &shaped(&questions))]);
        let mut view = View::for_tests("q", PaneLayout::Below, Images::half_blocks());

        assert_eq!(need(&app, &mut view, 58), 7);
        assert_eq!(
            view.tab.question_height.counted(),
            2,
            "only questions with context"
        );
        assert_eq!(need(&app, &mut view, 78), 7);
        assert_eq!(
            view.tab.question_height.counted(),
            2,
            "a resize forgets the old width"
        );

        // The second question grows in the file while the first is shown.
        let taller = [
            choice("a", 2, true),
            choice("b", 6, true),
            choice("c", 9, false),
        ];
        app.add(SessionState::new(
            "shape",
            serde_json::from_str(&shaped(&taller)).expect("parses"),
            None,
        ));
        assert_eq!(need(&app, &mut view, 78), 11);
        screen_in(&app, &mut view, 80, 30);
        assert_eq!(
            view.tab.question_height.counted(),
            2,
            "a draw forgets the replaced revision"
        );
    }

    /// The screen row of the context pane's header, which names `ctx.rs`.
    fn pane_row(backend: &TestBackend) -> usize {
        test_support::rows(backend.buffer())
            .iter()
            .position(|row| row.contains("ctx.rs"))
            .unwrap_or_else(|| panic!("the pane shows:\n{backend}"))
    }

    #[test]
    fn moving_between_questions_keeps_the_split_and_typing_moves_it_by_lines() {
        let questions = [choice("a", 2, true), choice("b", 6, true), typed("t")];
        let mut app = app(&[("shape", &shaped(&questions))]);
        let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks());

        // A 60×40 terminal is portrait, so the context goes below. The
        // tallest question takes 11 rows under the tab bar's 4, and the
        // pane's blank row comes before its header rule.
        let top = pane_row(&screen_in(&app, &mut view, 60, 40));
        assert_eq!(top, 4 + 11 + 1);
        for tab in 1..=2 {
            special(&mut app, KeyCode::Right);
            let backend = screen_in(&app, &mut view, 60, 40);
            assert_eq!(pane_row(&backend), top, "tab {tab}:\n{backend}");
        }

        // The text question needs 7 rows; at 5 lines it needs 11, and
        // only its sixth line moves the split.
        for _ in 0..4 {
            ctrl_j(&mut app);
        }
        assert_eq!(pane_row(&screen_in(&app, &mut view, 60, 40)), top);
        ctrl_j(&mut app);
        assert_eq!(pane_row(&screen_in(&app, &mut view, 60, 40)), top + 1);
    }

    // -----------------------------------------------------------------
    // Marks of rows cut off
    // -----------------------------------------------------------------

    /// A session with an intro and one question with context, five
    /// options, an own answer and a note: 11 rows, more than the 8 the
    /// question gets above its context on a 60×24 or 80×24 terminal.
    fn five_options() -> App {
        let options: Vec<_> = ["Holly", "Snow", "Bells", "Candles", "Stars"]
            .iter()
            .enumerate()
            .map(|(index, label)| {
                serde_json::json!({"id": format!("o{index}"), "label": label,
                                   "description": format!("Snappy in {} again.", label.to_lowercase())})
            })
            .collect();
        let json = serde_json::json!({
            "asqr": 2,
            "title": "Mascot lines",
            "intro": "Pick the line the mascot says.",
            "questions": [{"id": "line", "text": "Which line fits the winter mascot?",
                           "kind": "single", "custom": {"label": "Own line"},
                           "context": code_entry(), "options": options}]
        });
        app(&[("mascot", &json.to_string())])
    }

    /// Whether every cell of `text` on the screen is dim and none reversed,
    /// so a marker never looks like the cursor.
    fn dim_only(backend: &TestBackend, text: &str) -> bool {
        let (x, y) = find(backend.buffer(), text);
        let width = u16::try_from(columns(text)).expect("a short text");
        (x..x + width).all(|x| {
            let modifier = backend.buffer()[(x, y)].modifier;
            modifier.contains(Modifier::DIM) && !modifier.contains(Modifier::REVERSED)
        })
    }

    #[test]
    fn rows_cut_off_above_or_below_the_question_are_marked() {
        for width in [60, 80] {
            let mut app = five_options();
            // The title, the intro and the tab bar leave the question rows
            // 5 to 12, the context starting below them with its blank row.
            let backend = screen(&app, width, 24);
            insta::assert_snapshot!(format!("cut_below_{width}x24"), backend);
            // The marker ends at the right edge of the question's area,
            // which is the screen's but for the margin.
            let right = width - 1 - 6;
            assert_eq!(find(backend.buffer(), "ctx.rs").1, 14, "{backend}");
            assert_eq!(
                find(backend.buffer(), "↓ more"),
                (right, 12),
                "over the blank end of the last row:\n{backend}"
            );
            assert!(dim_only(&backend, "↓ more"), "{backend}");
            assert!(!backend.to_string().contains("↑ more"), "{backend}");

            // On the own answer the question scrolls by a row.
            keys(&mut app, "jjjjj");
            let backend = screen(&app, width, 24);
            insta::assert_snapshot!(format!("cut_both_{width}x24"), backend);
            assert_eq!(find(backend.buffer(), "↑ more"), (right, 5), "{backend}");
            assert_eq!(find(backend.buffer(), "↓ more"), (right, 12), "{backend}");
            assert!(
                find(backend.buffer(), "❯ ( ) ✎ Own line:").1 == 12,
                "{backend}"
            );
            assert!(dim_only(&backend, "↑ more") && dim_only(&backend, "↓ more"));
        }
    }

    #[test]
    fn a_row_full_of_text_keeps_its_start_and_the_marker_covers_its_end() {
        let json = serde_json::json!({
            "asqr": 2,
            "questions": [{"id": "q", "text": "x".repeat(600), "kind": "single",
                           "options": [{"id": "a", "label": "A"}]}]
        });
        let app = app(&[("full", &json.to_string())]);

        // The text fills whole lines of 58 columns, each further one
        // behind `↪`. The option under the cursor ends the 10 rows of the
        // tab on a 60×15 terminal, where a session without header text has
        // no header row, so the text's first lines are cut off above, under
        // a full line.
        let backend = screen(&app, 60, 15);
        let rows = test_support::rows(backend.buffer());
        assert_eq!(find(backend.buffer(), "↑ more"), (53, 3), "{backend}");
        assert_eq!(rows[3], format!(" ↪ {} ↑ more ", "x".repeat(49)));
        assert_eq!(find(backend.buffer(), "↓ more"), (53, 12), "{backend}");
    }

    #[test]
    fn the_review_marks_its_cut_rows_too() {
        let mut app = app(&[("release", RELEASE)]);
        keys(&mut app, "ll");
        special(&mut app, KeyCode::Esc);
        keys(&mut app, "l");

        // The review opens on Submit, whose button ends the 8 rows a 60×15
        // terminal leaves it: its first line and the note and reject rows
        // are cut off.
        let backend = screen(&app, 60, 15);
        assert_eq!(find(backend.buffer(), "[ Submit ]").1, 12, "{backend}");
        assert_eq!(find(backend.buffer(), "↑ more"), (53, 5), "{backend}");
        assert_eq!(
            find(backend.buffer(), "↓ more"),
            (53, 12),
            "beside the button under the cursor:\n{backend}"
        );

        special(&mut app, KeyCode::Down);
        special(&mut app, KeyCode::Down);
        let backend = screen(&app, 60, 15);
        assert_eq!(find(backend.buffer(), "↑ more"), (53, 5), "{backend}");
        assert!(!backend.to_string().contains("↓ more"), "{backend}");
    }

    #[test]
    fn a_question_that_fits_has_no_marks() {
        let backend = screen(&five_options(), 120, 40);
        let text = backend.to_string();
        assert!(
            !text.contains("↑ more") && !text.contains("↓ more"),
            "{text}"
        );
    }

    // -----------------------------------------------------------------
    // A field taller than the question's area
    // -----------------------------------------------------------------

    /// Types `count` lines, `line 1` to `line N`, drawing after each key
    /// so `↑`/`↓` go by the rows on screen.
    fn type_lines(app: &mut App, view: &mut View, width: u16, height: u16, count: usize) {
        for line in 1..=count {
            if line > 1 {
                ctrl_j(app);
            }
            keys(app, &format!("line {line}"));
            drawn(app, view, width, height);
        }
    }

    /// The reversed cells under the tab bar of a screen whose header takes
    /// one row, above the status line: the text cursor while a field has
    /// the keys.
    fn cursor_cells(backend: &TestBackend) -> Vec<(u16, u16, String)> {
        let buffer = backend.buffer();
        (4..buffer.area.height - 2)
            .flat_map(|y| (0..buffer.area.width).map(move |x| (x, y)))
            .filter(|&position| buffer[position].modifier.contains(Modifier::REVERSED))
            .map(|(x, y)| (x, y, buffer[(x, y)].symbol().to_owned()))
            .collect()
    }

    /// A single question with context, an own answer and a note.
    fn own_and_note(id: &str) -> serde_json::Value {
        let mut question = choice(id, 2, true);
        question["custom"] = serde_json::json!(true);
        question
    }

    #[test]
    fn a_field_taller_than_the_area_keeps_its_text_cursor_in_view() {
        // At 80×24 the question gets 9 rows above its context, 4 to 12.
        let mut app = app(&[("shape", &shaped(&[typed("t")]))]);
        let mut view = View::for_tests("q", PaneLayout::Below, Images::half_blocks());
        type_lines(&mut app, &mut view, 80, 24, 30);

        // On the last line, the counter takes the area's last row.
        let backend = drawn(&mut app, &mut view, 80, 24);
        let rows = test_support::rows(backend.buffer());
        assert_eq!(
            cursor_cells(&backend),
            [(12, 11, " ".to_owned())],
            "{backend}"
        );
        assert!(rows[11].starts_with("     line 30"), "{backend}");
        assert!(rows[4].contains("↑ more"), "{backend}");

        // `↑` keeps the cursor on the last row while the view scrolls up,
        // until the start of the field shows.
        for line in (1..30).rev() {
            special(&mut app, KeyCode::Up);
            let backend = drawn(&mut app, &mut view, 80, 24);
            let y = if line <= 9 { 3 + line } else { 12 };
            let y16 = u16::try_from(y).expect("a row");
            assert_eq!(
                cursor_cells(&backend).first().map(|cell| cell.1),
                Some(y16),
                "line {line}:\n{backend}"
            );
            let rows = test_support::rows(backend.buffer());
            assert!(
                rows[y].contains(&format!("line {line}")),
                "line {line}:\n{backend}"
            );
        }
        let backend = drawn(&mut app, &mut view, 80, 24);
        let rows = test_support::rows(backend.buffer());
        assert!(rows[4].starts_with(" ❯ ✎ line 1 "), "{backend}");
        assert!(
            rows[4].contains("↑ more"),
            "the question is above:\n{backend}"
        );
    }

    #[test]
    fn a_tall_note_or_own_answer_keeps_its_text_cursor_in_view() {
        for (name, start) in [("note", "n"), ("own answer", "jj")] {
            let mut app = app(&[("shape", &shaped(&[own_and_note("q")]))]);
            let mut view = View::for_tests("q", PaneLayout::Below, Images::half_blocks());
            keys(&mut app, start);
            type_lines(&mut app, &mut view, 80, 24, 30);

            let backend = drawn(&mut app, &mut view, 80, 24);
            let cursor = cursor_cells(&backend);
            assert_eq!(cursor.len(), 1, "{name}:\n{backend}");
            let (_, y, symbol) = &cursor[0];
            assert_eq!(symbol, " ", "{name}");
            let rows = test_support::rows(backend.buffer());
            assert!(
                rows[usize::from(*y)].contains("line 30"),
                "{name}:\n{backend}"
            );
        }
    }

    #[test]
    fn typing_at_the_end_of_a_tall_field_keeps_its_counter_in_view() {
        let mut own = own_and_note("q");
        own["custom"] = serde_json::json!({"length": {"warn": 500}});
        for (name, question, start) in [("text answer", typed("t"), ""), ("own answer", own, "jj")]
        {
            let mut app = app(&[("shape", &shaped(&[question]))]);
            let mut view = View::for_tests("q", PaneLayout::Below, Images::half_blocks());
            keys(&mut app, start);
            type_lines(&mut app, &mut view, 80, 24, 30);

            // The question's area takes rows 4 to 12; the counter takes the
            // last of them, and the cursor stays on the row above.
            let backend = drawn(&mut app, &mut view, 80, 24);
            let rows = test_support::rows(backend.buffer());
            let cursor = cursor_cells(&backend);
            assert_eq!(cursor.len(), 1, "{name}:\n{backend}");
            assert_eq!(cursor[0].1, 11, "{name}:\n{backend}");
            assert!(rows[11].contains("line 30"), "{name}:\n{backend}");
            // The notes below are cut off, and the marker keeps clear of the
            // counter at the row's right end.
            assert!(rows[12].trim_end().ends_with("/500"), "{name}:\n{backend}");
            assert!(rows[12].contains("↓ more"), "{name}:\n{backend}");
        }
    }

    #[test]
    fn a_text_answer_of_twelve_lines_keeps_the_cursor_on_a_small_screen() {
        let mut app = app(&[("shape", &shaped(&[typed("t")]))]);
        let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks());
        type_lines(&mut app, &mut view, 60, 24, 12);

        let backend = drawn(&mut app, &mut view, 60, 24);
        let cursor = cursor_cells(&backend);
        assert_eq!(
            cursor.len(),
            1,
            "the reversed blank is on screen:\n{backend}"
        );
        assert_eq!(cursor[0].2, " ");
    }

    #[test]
    fn a_marker_never_covers_the_text_cursor() {
        // 74 letters fill the 78 columns after `❯ ✎ `; every line after
        // the first starts 4 columns in.
        let full = "x".repeat(74);
        let mut app = app(&[("shape", &shaped(&[typed("t")]))]);
        let mut view = View::for_tests("q", PaneLayout::Below, Images::half_blocks());
        keys(&mut app, &full);
        ctrl_j(&mut app);
        type_lines(&mut app, &mut view, 80, 24, 29);
        ctrl_j(&mut app);
        keys(&mut app, &full);
        // A line after the full one keeps the counter out of the way: on
        // the text's last line the area's last row would hold the counter.
        ctrl_j(&mut app);
        keys(&mut app, "end");
        drawn(&mut app, &mut view, 80, 24);
        special(&mut app, KeyCode::Up);
        special(&mut app, KeyCode::End);

        // The cursor's blank after the full line shows on a row of its own
        // at the bottom, where `↓ more` takes the blank right end.
        let backend = drawn(&mut app, &mut view, 80, 24);
        assert_eq!(
            cursor_cells(&backend),
            [(5, 12, " ".to_owned())],
            "{backend}"
        );
        assert_eq!(find(backend.buffer(), "↓ more"), (73, 12), "{backend}");

        // On the last letter, the right end holds the cursor, so the marker
        // goes over the start of the row.
        special(&mut app, KeyCode::Left);
        let backend = drawn(&mut app, &mut view, 80, 24);
        assert_eq!(
            cursor_cells(&backend),
            [(78, 12, "x".to_owned())],
            "{backend}"
        );
        assert_eq!(find(backend.buffer(), "↓ more"), (1, 12), "{backend}");

        // The same for `↑ more` on the first row, on the first line's last
        // letter.
        for _ in 0..40 {
            special(&mut app, KeyCode::Up);
            drawn(&mut app, &mut view, 80, 24);
        }
        special(&mut app, KeyCode::End);
        special(&mut app, KeyCode::Left);
        let backend = drawn(&mut app, &mut view, 80, 24);
        assert_eq!(
            cursor_cells(&backend),
            [(78, 4, "x".to_owned())],
            "{backend}"
        );
        assert_eq!(find(backend.buffer(), "↑ more"), (1, 4), "{backend}");
    }

    // -----------------------------------------------------------------
    // Wide characters
    // -----------------------------------------------------------------

    /// Thirty characters of two columns each.
    const WIDE_TEXT: &str = "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほ";

    /// A session in Japanese with an emoji in its title, whose intro runs
    /// past the two lines the header gives it.
    fn wide_session() -> App {
        let intro = "変更点を確認してから公開してください。 ".repeat(6);
        let json = serde_json::json!({
            "asqr": 2,
            "title": "リリース 🎉 の確認",
            "intro": intro,
            "questions": [
                {"id": "go", "header": "公開", "text": "今すぐ**公開**しますか？", "kind": "single",
                 "options": [
                    {"id": "yes", "label": "今すぐ", "description": "タグを作って公開する"},
                    {"id": "later", "label": "Later", "description": "週末の後で公開する"}],
                 "custom": {"label": "別の答え"}},
                {"id": "notes", "header": "メモ", "text": "リリースノートの一文:", "kind": "text"}
            ]
        });
        app(&[("wide", &json.to_string())])
    }

    #[test]
    fn descriptions_line_up_after_a_label_of_wide_characters() {
        let backend = screen(&wide_session(), 100, 24);
        let rows = test_support::rows(backend.buffer());

        // The widest head is `❯ ( ) 1. ` and 今すぐ, 15 columns, and the
        // descriptions start 2 after it, behind the margin of one.
        for description in ["タグを作って公開する", "週末の後で公開する"] {
            let row = rows
                .iter()
                .find(|row| row.contains(description))
                .expect("the description is on screen");
            let start = row.find(description).expect("it is in the row");
            assert_eq!(columns(&row[..start]), 18, "{description}:\n{backend}");
        }
    }

    #[test]
    fn a_head_of_wide_characters_counts_its_columns() {
        // As with 28 and 29 `x`: 14 wide characters leave the text 20
        // columns, and it wraps under its start; 15 leave it 18.
        for (count, indent) in [(14, 38), (15, 4)] {
            let backend = screen(&own_answer_labelled(&"日".repeat(count)), 60, 24);
            let rows = test_support::rows(backend.buffer());

            let head = rows
                .iter()
                .position(|row| row.contains('✎'))
                .expect("the own answer is on screen");
            let leading = rows[head + 1].chars().take_while(|c| *c == ' ').count();
            assert_eq!(
                leading,
                1 + indent,
                "a label of {count} wraps after {indent}:\n{backend}"
            );
        }
    }

    #[test]
    fn an_own_answer_of_wide_characters_wraps_in_columns() {
        let mut app = wide_session();
        keys(&mut app, "jj");
        keys(&mut app, WIDE_TEXT);

        let backend = screen(&app, 60, 24);
        insta::assert_snapshot!("wide_own_answer_60x24", backend);
        let rows = test_support::rows(backend.buffer());
        // The intro's second line, under the title bar and the first.
        assert!(
            rows[2].trim_end().ends_with("… esc, i: more"),
            "the cut intro keeps its marker:\n{backend}"
        );
        // Without blanks, the text is one word longer than the room after
        // the head `❯ (•) ✎ 別の答え: `, so it starts under its start on
        // the next line. Its 18 columns leave 40 of the 58 for 20
        // characters, the last ending at the edge.
        let head = rows
            .iter()
            .position(|row| row.contains('✎'))
            .expect("the own answer is on screen");
        assert_eq!(rows[head].trim_end(), " ❯ (•) ✎ 別の答え:");
        assert_eq!(
            rows[head + 1],
            format!("{}{} ", " ".repeat(19), &WIDE_TEXT[..60]),
            "only the margin follows"
        );
        assert_eq!(rows[head + 2].trim(), &WIDE_TEXT[60..]);

        // The cursor goes back to な, which starts the third line.
        for _ in 0..10 {
            special(&mut app, KeyCode::Left);
        }
        let backend = screen(&app, 60, 24);
        let head = u16::try_from(head).expect("a row on the screen");
        assert_eq!(
            reversed_cells_in_tab(&backend),
            [(19, head + 2, "な".to_owned())],
            "{backend}"
        );
    }

    #[test]
    fn a_text_answer_of_wide_characters_wraps_in_columns() {
        let mut app = wide_session();
        keys(&mut app, "l");
        keys(&mut app, WIDE_TEXT);

        let backend = screen(&app, 60, 24);
        insta::assert_snapshot!("wide_text_answer_60x24", backend);
        // Without blanks, the text is one word longer than the room after
        // `❯ ✎ `, so it starts on the next line, 4 columns in, which leaves
        // 54 of the 58 for 27 characters, the last ending at the edge.
        let rows = test_support::rows(backend.buffer());
        let first = rows
            .iter()
            .position(|row| row.contains('✎'))
            .expect("the answer is on screen");
        assert_eq!(rows[first].trim_end(), " ❯ ✎");
        assert_eq!(
            rows[first + 1],
            format!("     {} ", &WIDE_TEXT[..81]),
            "only the margin follows"
        );
        assert_eq!(rows[first + 2].trim(), &WIDE_TEXT[81..]);
    }

    #[test]
    fn the_review_lines_up_and_cuts_wide_labels_and_answers_in_columns() {
        let json = serde_json::json!({
            "asqr": 2,
            "questions": [
                {"id": "a", "header": "Go", "text": "?", "kind": "text"},
                {"id": "b", "header": "a日本語のとても長い見出し", "text": "?", "kind": "text"}
            ]
        });
        let mut app = app(&[("wide", &json.to_string())]);
        keys(&mut app, "ok");
        special(&mut app, KeyCode::Enter);
        keys(&mut app, WIDE_TEXT);
        special(&mut app, KeyCode::Enter);

        let backend = screen(&app, 60, 24);
        insta::assert_snapshot!("wide_review_60x24", backend);
        let rows = test_support::rows(backend.buffer());
        let row = |start: &str| {
            rows.iter()
                .find(|row| row.contains(start))
                .unwrap_or_else(|| panic!("{start} is on screen:\n{backend}"))
        };
        // The second header takes 25 columns and is cut to 23, as its
        // last character would cross the 24 labels get. Its summary then
        // starts at column 30 of the tab and has 28 columns: the quote,
        // 13 characters and `…`, the last ending at the edge.
        let summary = format!("\"{}…", &WIDE_TEXT[..39]);
        assert_eq!(
            row("見出 ").trim_end(),
            format!("   ☒ a日本語のとても長い見出   {summary}")
        );
        let go = row("\"ok\"");
        let start = go.find("\"ok\"").expect("the first summary");
        assert_eq!(columns(&go[..start]), 31, "{backend}");
    }

    #[test]
    fn a_queue_path_of_wide_characters_is_cut_in_columns() {
        let app = App::default();

        // The path gets 24 columns: `…` and 23 for its end, which hold 11
        // wide characters, as a 12th would cross the edge.
        assert_eq!(
            title_line(&screen_of_queue(
                &app,
                &format!("/q/{}", "日".repeat(20)),
                60,
                15
            )),
            format!(" asqr · queue: …{} · 0 sessions waiting", "日".repeat(11))
        );
        assert_eq!(
            title_line(&screen_of_queue(
                &app,
                &format!("/{}/{}", "日".repeat(15), "本".repeat(8)),
                60,
                15
            )),
            format!(" asqr · queue: …/{} · 0 sessions waiting", "本".repeat(8)),
            "cut at the separator in reach"
        );
    }

    // -----------------------------------------------------------------
    // NO_COLOR
    // -----------------------------------------------------------------

    /// `app` drawn twice at `width`×`height`, with colours and under
    /// NO_COLOR.
    fn with_and_without_colours(app: &App, width: u16, height: u16) -> (Buffer, Buffer) {
        let drawn = |no_color: bool| {
            let mut view =
                View::for_tests("q", PaneLayout::Auto, Images::half_blocks()).no_color(no_color);
            screen_in(app, &mut view, width, height).buffer().clone()
        };
        (drawn(false), drawn(true))
    }

    /// Every colour of `cell`: foreground, background and underline.
    fn colours(cell: &ratatui::buffer::Cell) -> [Color; 3] {
        [cell.fg, cell.bg, cell.underline_color]
    }

    /// Checks that `colourless` is `coloured` with every colour reset: the
    /// same text and the same modifiers. `coloured` has to have a colour,
    /// or there would be nothing to take away.
    fn assert_only_colours_gone(coloured: &Buffer, colourless: &Buffer) {
        assert!(
            coloured
                .content()
                .iter()
                .flat_map(colours)
                .any(|colour| colour != Color::Reset),
            "the screen has colours to take away"
        );
        for (with, without) in coloured.content().iter().zip(colourless.content()) {
            assert_eq!(without.symbol(), with.symbol());
            assert_eq!(without.modifier, with.modifier, "at {:?}", with.symbol());
            assert_eq!(
                colours(without),
                [Color::Reset; 3],
                "at {:?}",
                with.symbol()
            );
        }
    }

    #[test]
    fn without_colours_the_focus_and_the_submit_button_stay_two_fills_told_apart_by_brackets() {
        let mut app = app(&[("release", RELEASE)]);
        // On to the text question, which takes an `l` as typed, then on to
        // the review and up from the button to that question.
        keys(&mut app, "lll");
        special(&mut app, KeyCode::Esc);
        keys(&mut app, "lk");
        let (coloured, colourless) = with_and_without_colours(&app, 80, 24);
        assert_only_colours_gone(&coloured, &colourless);

        let reversed_rows: BTreeSet<u16> = colourless
            .area
            .positions()
            .filter(|&position| colourless[position].modifier.contains(Modifier::REVERSED))
            .map(|position| position.y)
            .collect();
        let (submit, current) = (
            find(&colourless, "[ Submit ]").1,
            find(&colourless, "❯ ☒ Highlights").1,
        );
        assert_eq!(reversed_rows, BTreeSet::from([current, submit]));
        let button: String = (0..80)
            .filter(|&x| {
                colourless[(x, submit)]
                    .modifier
                    .contains(Modifier::REVERSED)
            })
            .map(|x| colourless[(x, submit)].symbol())
            .collect();
        assert_eq!(button, "[ Submit ]");
    }

    /// A quote in each place that renders Markdown: the intro, the question
    /// text, an option's label and description and a Markdown entry in the
    /// pane.
    const QUOTED: &str = r#"{"asqr": 2, "title": "Quotes", "intro": "> intro q",
        "questions": [{"id": "q", "text": "> text q", "kind": "single",
            "options": [{"id": "a", "label": "Alpha", "description": "> described"},
                        {"id": "b", "label": "> quoted label"}],
            "context": [{"type": "markdown", "content": "> context q"}]}]}"#;

    /// Checks the quote bar where `quoted` starts in `buf`, from row `from`
    /// on: blue, or dim without colours, and the text after it upright and
    /// not dim either way. Both carry `around` too, the modifiers of the
    /// text the quote stands in. Returns the row it is on.
    fn assert_quote_bar(
        buf: &Buffer,
        from: u16,
        quoted: &str,
        no_color: bool,
        around: Modifier,
    ) -> u16 {
        let (x, y) = find_from(buf, from, quoted);
        let bar = &buf[(x, y)];
        let expected = if no_color {
            (Color::Reset, Modifier::DIM | around)
        } else {
            (Color::Indexed(4), around)
        };
        assert_eq!(
            (bar.fg, bar.modifier),
            expected,
            "{quoted} (no_color {no_color})"
        );
        assert_eq!(
            buf[(x + 2, y)].modifier,
            around,
            "{quoted} (no_color {no_color})"
        );
        y
    }

    #[test]
    fn every_markdown_quote_has_a_blue_bar_and_a_dim_one_under_no_color() {
        let mut app = app(&[("quotes", QUOTED)]);
        let (coloured, colourless) = with_and_without_colours(&app, 120, 40);
        for (buf, no_color) in [(&coloured, false), (&colourless, true)] {
            for quoted in ["│ intro q", "│ text q", "│ described", "│ context q"] {
                assert_quote_bar(buf, 0, quoted, no_color, Modifier::empty());
            }
            // A label is bold, its quote bar included.
            assert_quote_bar(buf, 0, "│ quoted label", no_color, Modifier::BOLD);
        }

        // The label in the review's summary is dim, like the summary. The
        // review opens on the submit button, so no fill covers the label.
        special(&mut app, KeyCode::Down);
        special(&mut app, KeyCode::Enter);
        let (coloured, colourless) = with_and_without_colours(&app, 120, 40);
        for (buf, no_color) in [(&coloured, false), (&colourless, true)] {
            let review = find(buf, "Review your answers").1;
            assert_quote_bar(buf, review, "│ quoted label", no_color, Modifier::DIM);
        }

        keys(&mut app, "i");
        let (coloured, colourless) = with_and_without_colours(&app, 120, 40);
        for (buf, no_color) in [(&coloured, false), (&colourless, true)] {
            let header = find(buf, "│ intro q").1;
            // The header keeps its copy of the intro above the frame, so
            // the frame's copy is the first one under its title.
            let title = find(buf, "Intro").1;
            let framed = assert_quote_bar(buf, title, "│ intro q", no_color, Modifier::empty());
            assert!(framed > header, "the frame's intro, not the header's");
        }
    }

    /// A callout of another kind in each place that renders Markdown: the
    /// intro, the question text, an option's label and description and a
    /// Markdown entry in the pane.
    const CALLOUTS: &str = r#"{"asqr": 2, "title": "Callouts", "intro": "> [!NOTE]\n> intro body",
        "questions": [{"id": "q", "text": "> [!IMPORTANT]\n> text body", "kind": "single",
            "options": [{"id": "a", "label": "Alpha", "description": "> [!TIP]\n> described body"},
                        {"id": "b", "label": "> [!WARNING]\n> labelled body"}],
            "context": [{"type": "markdown", "content": "> [!CAUTION]\n> context body"}]}]}"#;

    /// Checks the callout whose title row starts with `title` in `buf`,
    /// from row `from` on. Its bar is `colour` or, without colours, dim; its
    /// symbol and title are bold, in `colour` or in none. Both carry
    /// `around`, the modifiers of the text the callout stands in. A `body`
    /// names the text on the row below, which keeps `around` alone. Returns
    /// the row of the title.
    fn assert_callout(
        buf: &Buffer,
        from: u16,
        title: &str,
        (colour, no_color): (Color, bool),
        around: Modifier,
        body: Option<&str>,
    ) -> u16 {
        let (x, y) = find_from(buf, from, title);
        let colour = if no_color { Color::Reset } else { colour };
        let dim = if no_color {
            Modifier::DIM
        } else {
            Modifier::empty()
        };
        let context = format!("{title} (no_color {no_color})");
        assert_eq!(
            (buf[(x, y)].fg, buf[(x, y)].modifier),
            (colour, dim | around),
            "the bar of {context}"
        );
        for offset in [2, 4] {
            assert_eq!(
                (buf[(x + offset, y)].fg, buf[(x + offset, y)].modifier),
                (colour, Modifier::BOLD | around),
                "the symbol and title of {context}"
            );
        }
        if let Some(body) = body {
            let (body_x, body_y) = find_from(buf, y, body);
            assert_eq!(body_y, y + 1, "the body of {context} is below the title");
            assert_eq!(
                (buf[(body_x, body_y)].fg, buf[(body_x, body_y)].modifier),
                (Color::Reset, around),
                "the body of {context}"
            );
        }
        y
    }

    #[test]
    fn every_markdown_callout_has_a_coloured_bar_and_a_dim_one_under_no_color() {
        let blue = Color::Indexed(4);
        let (green, yellow, red) = (Color::Indexed(2), Color::Indexed(3), Color::Indexed(1));
        let magenta = Color::Indexed(5);
        let mut app = app(&[("callouts", CALLOUTS)]);
        let (coloured, colourless) = with_and_without_colours(&app, 120, 40);
        for (buf, no_color) in [(&coloured, false), (&colourless, true)] {
            let none = Modifier::empty();
            assert_callout(
                buf,
                0,
                "┃ ● Note",
                (blue, no_color),
                none,
                Some("intro body"),
            );
            assert_callout(
                buf,
                0,
                "┃ ■ Important",
                (magenta, no_color),
                none,
                Some("text body"),
            );
            assert_callout(
                buf,
                0,
                "┃ ◆ Tip",
                (green, no_color),
                none,
                Some("described body"),
            );
            assert_callout(
                buf,
                0,
                "┃ ✕ Caution",
                (red, no_color),
                none,
                Some("context body"),
            );
            // A label is bold, its callout included.
            let around = Modifier::BOLD;
            assert_callout(
                buf,
                0,
                "┃ ▲ Warning",
                (yellow, no_color),
                around,
                Some("labelled body"),
            );
        }

        // The label in the review's summary is dim and on one row, so the
        // title carries the dim and its body follows on the same row.
        special(&mut app, KeyCode::Down);
        special(&mut app, KeyCode::Enter);
        let (coloured, colourless) = with_and_without_colours(&app, 120, 40);
        for (buf, no_color) in [(&coloured, false), (&colourless, true)] {
            let review = find(buf, "Review your answers").1;
            assert_callout(
                buf,
                review,
                "┃ ▲ Warning",
                (yellow, no_color),
                Modifier::DIM,
                None,
            );
        }
    }

    #[test]
    fn a_callout_in_a_caption_has_a_coloured_bar_and_a_dim_one_under_no_color() {
        let file = png();
        let app = with_captioned_image(
            file.path().to_str().expect("UTF-8 path"),
            "> [!NOTE]\n> caption body",
        );
        let (coloured, colourless) = with_and_without_colours(&app, 120, 40);
        for (buf, no_color) in [(&coloured, false), (&colourless, true)] {
            assert_callout(
                buf,
                0,
                "┃ ● Note",
                (Color::Indexed(4), no_color),
                Modifier::empty(),
                Some("caption body"),
            );
        }
    }

    /// One text question with inline code, a diff and a length.
    const TYPED_OVER_A_DIFF: &str = r#"{"asqr": 2, "questions": [{"id": "q",
        "text": "Keep `retry` as it is?", "kind": "text", "length": {"target": [1, 120], "warn": 140},
        "context": [{"type": "diff", "name": "fetch.rs",
                     "old": {"content": "get(url)\n"}, "new": {"content": "retry(|| get(url))\n"}}]}]}"#;

    #[test]
    fn no_color_takes_the_colours_of_a_counter_a_diff_and_inline_code_and_keeps_the_rest() {
        let mut app = app(&[("typed", TYPED_OVER_A_DIFF)]);
        keys(&mut app, "keep it");

        let (coloured, colourless) = with_and_without_colours(&app, 120, 20);

        assert_eq!(style_at(&coloured, "7/120").fg, Some(Color::Green));
        assert_eq!(style_at(&coloured, "+ retry").fg, Some(Color::Green));
        let inline_code = style_at(&coloured, "retry").fg;
        assert!(
            matches!(inline_code, Some(Color::Indexed(_))),
            "{inline_code:?}"
        );
        assert_only_colours_gone(&coloured, &colourless);
    }

    /// At 80×17 the main area is too small for Talqi, who is drawn in
    /// other glyphs with colours than as the outline under NO_COLOR
    /// (`no_color_shows_talqi_as_the_colourless_outline`).
    #[test]
    fn no_color_takes_the_colour_of_a_notice_over_the_empty_queue() {
        let mut app = App::default();
        app.notice(
            Tone::Warning,
            "broken is invalid and was answered with an error",
        );

        let (coloured, colourless) = with_and_without_colours(&app, 80, 17);

        assert_eq!(style_at(&coloured, "broken").fg, Some(Color::Yellow));
        assert_only_colours_gone(&coloured, &colourless);
    }

    /// NO_COLOR keeps every RGB colour, since only images, Talqi and the
    /// text of an `ansi` entry draw with them: no screen without an image
    /// or an `ansi` entry has one, and on the empty queue only Talqi's
    /// cells do. Under NO_COLOR, Talqi is an outline without colours
    /// (`no_color_shows_talqi_as_the_colourless_outline`), and an `ansi`
    /// entry has none (`no_color_takes_every_colour_of_an_ansi_entry`).
    #[test]
    fn only_images_draw_in_rgb() {
        let review = include_str!("../../../examples/sessions/retry-review.json");
        const CODE: &str = r#"{"asqr": 2, "questions": [{"id": "q", "text": "Keep the retry?",
            "kind": "single", "options": [{"id": "a", "label": "Yes"}],
            "context": [{"type": "code", "title": "fetch.rs",
                         "content": "pub fn fetch(url: &str) -> Response {\n    retry(|| get(url))\n}\n"}]}]}"#;
        let mut notice = App::default();
        notice.notice(
            Tone::Warning,
            "broken is invalid and was answered with an error",
        );
        // Each session, the keys that lead to what it shows, and what that
        // is.
        let shown = [
            (vec![("review", review)], "", "a diff"),
            (vec![("review", review)], "l", "Markdown"),
            (vec![("code", CODE)], "", "code"),
            (vec![("code", CODE)], "l", "the review tab"),
            (vec![("typed", TYPED_OVER_A_DIFF)], "keep it", "a counter"),
            (vec![("release", RELEASE)], "i", "the intro overlay"),
            (vec![("release", RELEASE)], "?", "the help"),
            (
                vec![("review", review), ("release", RELEASE)],
                "L",
                "the session list",
            ),
        ];
        let empty = screen(&notice, 120, 40);
        let talqi = emblem_rect(120, 40).expect("room for Talqi");
        assert_drawn(empty.buffer(), Glyphs::Quadrant, false, talqi);
        for position in empty.buffer().area.positions() {
            let rgb = colours(&empty.buffer()[position])
                .iter()
                .any(|colour| matches!(colour, Color::Rgb(..)));
            assert!(
                !rgb || talqi.contains(position),
                "{position:?} outside Talqi:\n{empty}"
            );
        }

        let mut screens = Vec::new();
        for (sessions, typed, what) in shown {
            let mut app = app(&sessions);
            keys(&mut app, typed);
            screens.push((screen(&app, 120, 30), what));
        }

        for (backend, what) in screens {
            let rgb = backend
                .buffer()
                .content()
                .iter()
                .flat_map(colours)
                .find(|colour| matches!(colour, Color::Rgb(..)));
            assert_eq!(rgb, None, "{what}:\n{backend}");
        }
    }

    /// An `ansi` entry drops its own colours under NO_COLOR, RGB ones
    /// included, which the pass after drawing keeps for images.
    #[test]
    fn no_color_takes_every_colour_of_an_ansi_entry() {
        const ANSI: &str = r#"{"asqr": 2, "questions": [{"id": "q", "text": "Ship it?",
            "kind": "single", "options": [{"id": "a", "label": "Yes"}],
            "context": [{"type": "ansi", "title": "Test run",
                         "content": "\u001b[38;2;255;0;0mzq-red\u001b[0m \u001b[1;31mzq-bold\u001b[0m\n"}]}]}"#;
        let app = app(&[("ansi", ANSI)]);

        let (coloured, colourless) = with_and_without_colours(&app, 120, 30);

        assert_eq!(
            style_at(&coloured, "zq-red").fg,
            Some(Color::Rgb(255, 0, 0))
        );
        assert_eq!(style_at(&coloured, "zq-bold").fg, Some(Color::Indexed(1)));
        for cell in colourless.content() {
            assert_eq!(colours(cell), [Color::Reset; 3], "at {:?}", cell.symbol());
        }
        assert!(
            colourless[find(&colourless, "zq-bold")]
                .modifier
                .contains(Modifier::BOLD)
        );
    }

    #[test]
    fn no_color_keeps_the_rgb_colour_that_names_a_kitty_image() {
        let file = png();
        let app = with_image(file.path().to_str().expect("UTF-8 path"));
        let mut view = kitty_view().no_color(true);

        let backend = screen_in(&app, &mut view, 140, 24);

        let placeholders = testing::placeholder_cells(backend.buffer());
        assert!(!placeholders.is_empty(), "the image is drawn");
        for position in placeholders {
            let cell = &backend.buffer()[position];
            assert!(matches!(cell.fg, Color::Rgb(..)), "{:?}", cell.fg);
        }
    }

    /// Whether `cell` holds a glyph of Talqi's emblem: a sextant, a
    /// quadrant or a half or full block.
    fn emblem_glyph(cell: &ratatui::buffer::Cell) -> bool {
        cell.symbol().chars().all(|symbol| {
            ('\u{1FB00}'..='\u{1FB3B}').contains(&symbol)
                || ('\u{2596}'..='\u{259F}').contains(&symbol)
                || "▀▄█▌▐".contains(symbol)
        })
    }

    /// The empty queue at `width`×`height` under NO_COLOR, with the images
    /// of context entries made by `images`.
    fn empty_without_colours(images: Images, width: u16, height: u16) -> Buffer {
        let mut view = View::for_tests("q", PaneLayout::Auto, images).no_color(true);
        screen_in(&App::default(), &mut view, width, height)
            .buffer()
            .clone()
    }

    /// Under NO_COLOR, Talqi is the outline of the emblem: text without a
    /// colour or a modifier, also where the terminal has an image
    /// protocol, and nothing on the screen has a colour.
    #[test]
    fn no_color_shows_talqi_as_the_colourless_outline() {
        for images in [Images::half_blocks(), Images::kitty()] {
            let buf = empty_without_colours(images, 80, 40);

            let rect = emblem_rect(80, 40).expect("room for Talqi");
            assert_drawn(&buf, Glyphs::Quadrant, true, rect);
            for cell in buf.content() {
                assert_eq!(colours(cell), [Color::Reset; 3], "{cell:?}");
            }
            assert_eq!(testing::placeholder_cells(&buf), []);
        }
    }

    /// At 80×31 the main area has 25 rows, one too few for the outline,
    /// the blank row and the sentence.
    #[test]
    fn no_color_shows_the_sentence_alone_where_the_outline_does_not_fit() {
        let small = empty_without_colours(Images::half_blocks(), 80, 31);
        let large = empty_without_colours(Images::half_blocks(), 80, 32);

        assert!(!small.content().iter().any(emblem_glyph), "{small:?}");
        find(&small, "Nothing to answer");
        assert_drawn(
            &large,
            Glyphs::Quadrant,
            true,
            emblem_rect(80, 32).expect("room for Talqi"),
        );
    }

    #[test]
    fn no_color_keeps_the_rgb_colours_of_half_block_images() {
        let file = png();
        let app = with_image(file.path().to_str().expect("UTF-8 path"));
        let mut view = View::for_tests("q", PaneLayout::Auto, Images::half_blocks()).no_color(true);

        image_cells(&screen_in(&app, &mut view, 140, 20));
    }

    // -----------------------------------------------------------------
    // The Kitty placeholder character in text
    // -----------------------------------------------------------------

    /// The character Kitty places images with.
    const KITTY_PLACEHOLDER: char = '\u{10EEEE}';

    /// The cells of `backend` that hold the Kitty placeholder.
    fn placeholders_shown(backend: &TestBackend) -> Vec<(u16, u16)> {
        testing::placeholder_cells(backend.buffer())
    }

    /// A session of one question with `question`'s fields over a plain
    /// single question, as JSON, and the character checked in it.
    fn holding(question: serde_json::Value) -> App {
        let mut json = serde_json::json!({
            "asqr": 2,
            "questions": [{"id": "q", "text": "Which one?", "kind": "single",
                "options": [{"id": "a", "label": "A"}]}]
        });
        for (key, value) in question.as_object().expect("an object") {
            json["questions"][0][key] = value.clone();
        }
        assert!(json.to_string().contains(KITTY_PLACEHOLDER));
        app(&[("held", &json.to_string())])
    }

    #[test]
    fn a_code_entry_never_puts_the_kitty_placeholder_on_screen() {
        let code = format!("let mark = \"{KITTY_PLACEHOLDER}\";");
        let app = holding(serde_json::json!({
            "context": [{"type": "code", "language": "rust", "content": code}]
        }));
        let backend = screen(&app, 140, 24);

        assert!(backend.to_string().contains("let mark"), "{backend}");
        assert_eq!(placeholders_shown(&backend), [], "{backend}");
    }

    #[test]
    fn an_ansi_entry_never_puts_the_kitty_placeholder_on_screen() {
        let text = format!(
            "\u{1b}[38;2;0;0;1m{KITTY_PLACEHOLDER}\u{1b}[0m rgb \u{1b}[38;5;1m{KITTY_PLACEHOLDER}\u{1b}[0m indexed"
        );
        let app = holding(serde_json::json!({
            "context": [{"type": "ansi", "content": text}]
        }));
        let backend = screen(&app, 140, 24);

        assert!(backend.to_string().contains("indexed"), "{backend}");
        assert_eq!(placeholders_shown(&backend), [], "{backend}");
    }

    #[test]
    fn session_text_never_puts_the_kitty_placeholder_on_screen() {
        let held = |text: &str| format!("{text} {KITTY_PLACEHOLDER}");
        let json = serde_json::json!({
            "asqr": 2,
            "title": held("Title"),
            "intro": held("Intro"),
            "questions": [{"id": "q", "text": held("Question"), "kind": "single",
                "options": [{"id": "a", "label": held("Label"), "description": held("Described")}]}]
        });
        let app = app(&[("held", &json.to_string())]);
        assert!(
            app.active().expect("waiting").session().questions[0]
                .text
                .contains(KITTY_PLACEHOLDER)
        );
        let backend = screen(&app, 80, 24);

        assert!(backend.to_string().contains("Described"), "{backend}");
        assert_eq!(placeholders_shown(&backend), [], "{backend}");
    }

    #[test]
    fn typed_text_never_puts_the_kitty_placeholder_on_screen() {
        let mut app = holding(serde_json::json!({"custom": true,
            "text": format!("Which one? {KITTY_PLACEHOLDER}")}));
        special(&mut app, KeyCode::Down);
        app.paste(&format!("own {KITTY_PLACEHOLDER}"));
        let state = app.active().expect("waiting");
        assert_eq!(
            state.answers()[0].custom.as_deref(),
            Some(format!("own {KITTY_PLACEHOLDER}").as_str()),
            "the answer keeps the character"
        );

        let backend = screen(&app, 80, 24);
        assert!(backend.to_string().contains("own"), "{backend}");
        assert_eq!(placeholders_shown(&backend), [], "{backend}");
    }

    #[test]
    fn the_session_list_never_puts_the_kitty_placeholder_on_screen() {
        let titled = RELEASE.replace(
            r#""title": "Release 0.2.0""#,
            &format!(r#""title": "Release {KITTY_PLACEHOLDER}""#),
        );
        assert!(titled.contains(KITTY_PLACEHOLDER));
        let mut app = app(&[("first", RELEASE), ("second", &titled)]);
        keys(&mut app, "L");
        let backend = screen(&app, 80, 24);

        assert!(
            backend.to_string().contains("Waiting sessions"),
            "{backend}"
        );
        assert_eq!(placeholders_shown(&backend), [], "{backend}");
    }

    #[test]
    fn the_invalid_dialog_never_puts_the_kitty_placeholder_on_screen() {
        let mut app = App::default();
        app.report_invalid(Invalid {
            id: "broken".into(),
            errors: vec![format!("unknown field `{KITTY_PLACEHOLDER}`")],
        });
        app.set_dialog_shown(true);
        let backend = screen(&app, 80, 24);

        assert!(backend.to_string().contains("unknown field"), "{backend}");
        assert_eq!(placeholders_shown(&backend), [], "{backend}");
    }

    #[test]
    fn a_notice_never_puts_the_kitty_placeholder_on_screen() {
        let mut app = App::default();
        let name = format!("Release {KITTY_PLACEHOLDER}");
        app.show(Notice::naming(Tone::Success, "✔ sent \"", &name, "\""));
        let backend = screen(&app, 80, 24);

        assert!(backend.to_string().contains("✔ sent"), "{backend}");
        assert_eq!(placeholders_shown(&backend), [], "{backend}");
    }

    /// Cells of a screen by column and row.
    type Cells = Vec<(u16, u16)>;

    /// The Kitty image of a session beside `text`, drawn at 140×24, with
    /// the help open over it when `help`: the cells the terminal places at
    /// the image under [`KITTY_ID`], and every cell holding the character.
    fn kitty_beside_text(text: &str, help: bool) -> (Cells, Cells) {
        let file = wide_png(400, 200);
        let path = file.path().to_str().expect("UTF-8 path");
        let json = serde_json::json!({
            "asqr": 2,
            "questions": [{"id": "q", "text": text, "kind": "single",
                "context": [{"type": "image", "path": path}],
                "options": [{"id": "a", "label": "A"}]}]
        });
        let mut app = app(&[("pictured", &json.to_string())]);
        let mut view = kitty_beside();
        let mut terminal = kept_terminal(140, 24);
        draw_on(&mut terminal, &mut app, &mut view);
        if help {
            keys(&mut app, "?");
            draw_on(&mut terminal, &mut app, &mut view);
        }
        let buf = terminal.backend().buffer();
        let image = testing::kitty_positions(buf)
            .into_iter()
            .filter(|(_, place)| place.is_some_and(|(.., id)| id == KITTY_ID))
            .map(|(cell, _)| cell)
            .collect();
        (image, testing::placeholder_cells(buf))
    }

    #[test]
    fn text_beside_a_kitty_image_never_puts_a_placeholder_outside_it() {
        let (image, all) = kitty_beside_text(&format!("Which {KITTY_PLACEHOLDER} one?"), false);

        assert!(!image.is_empty(), "the image shows");
        assert_eq!(all, image, "only the image's own cells hold the character");
    }

    #[test]
    fn the_kitty_image_keeps_its_placeholders_beside_text_that_holds_one() {
        for help in [false, true] {
            let (plain, _) = kitty_beside_text("Which one?", help);
            let (held, _) = kitty_beside_text(&format!("Which {KITTY_PLACEHOLDER} one?"), help);

            assert!(!plain.is_empty(), "help: {help}");
            assert_eq!(held, plain, "help: {help}");
        }
    }

    // -----------------------------------------------------------------
    // A diff side by side
    // -----------------------------------------------------------------

    /// A single question whose options `a` and `b` show the same diff: a
    /// line of context, then 30 lines `o01` to `o30` replaced by `n01` to
    /// `n30`. Unified, `n03` is row 33; side by side, row 3 holds `o03`
    /// beside `n03`.
    fn long_replace() -> App {
        let side = |prefix: char| {
            let lines: String = (1..=30).map(|n| format!("{prefix}{n:02}\\n")).collect();
            format!("ctx\\n{lines}")
        };
        let diff = format!(
            r#"[{{"type": "diff", "title": "Thirty lines", "old": {{"content": "{}"}}, "new": {{"content": "{}"}}}}]"#,
            side('o'),
            side('n')
        );
        let json = format!(
            r#"{{"asqr": 2, "questions": [{{"id": "q", "text": "Keep it?", "kind": "single",
                "options": [{{"id": "a", "label": "A", "context": {diff}}},
                            {{"id": "b", "label": "B", "context": {diff}}}]}}]}}"#
        );
        app(&[("replace", &json)])
    }

    /// The first row of the body of the pane `backend` shows, under its
    /// header rule.
    fn first_body_row(backend: &TestBackend) -> String {
        let buf = backend.buffer();
        let header = find(buf, " Thirty lines ").1;
        row(buf, header + 1)
    }

    /// `app` after each of `keys`, drawn at 120×30 after each as the run
    /// loop draws, handing the pane on.
    fn after(app: &mut App, view: &mut View, keys: &[KeyCode]) -> TestBackend {
        let mut backend = screen_handing_on_pane(app, view, 120, 30);
        for key in keys {
            special(app, *key);
            backend = screen_handing_on_pane(app, view, 120, 30);
        }
        backend
    }

    /// The keys that focus the pane and scroll it to `n03`, unified row 33.
    fn to_n03() -> Vec<KeyCode> {
        let mut keys = vec![KeyCode::Tab];
        keys.extend(std::iter::repeat_n(KeyCode::Char('j'), 33));
        keys
    }

    fn view() -> View<'static> {
        View::for_tests("q", PaneLayout::Auto, Images::half_blocks())
    }

    #[test]
    fn s_keeps_the_line_at_the_top() {
        let (mut app, mut view) = (long_replace(), view());
        let scrolled = after(&mut app, &mut view, &to_n03());
        assert!(first_body_row(&scrolled).contains("+ n03"), "{scrolled}");

        let side_by_side = after(&mut app, &mut view, &[KeyCode::Char('s')]);

        let first = first_body_row(&side_by_side);
        assert!(
            first.contains("- o03") && first.contains("+ n03"),
            "{side_by_side}"
        );
    }

    #[test]
    fn s_twice_comes_back_to_the_same_line() {
        let (mut app, mut view) = (long_replace(), view());
        after(&mut app, &mut view, &to_n03());
        let side_by_side = after(&mut app, &mut view, &[KeyCode::Char('s')]);
        assert!(
            first_body_row(&side_by_side).contains("- o03"),
            "{side_by_side}"
        );

        let unified = after(&mut app, &mut view, &[KeyCode::Char('s')]);

        let first = first_body_row(&unified);
        assert!(
            first.contains("+ n03") && !first.contains("o03"),
            "{unified}"
        );
    }

    /// Behind the help, the removed and the added lines of a diff are dim
    /// text in red and green, without the reversal of their fill. The
    /// screen is wide enough for the pane to stand beside the help.
    #[test]
    fn the_changed_lines_of_a_diff_behind_the_help_are_dim_text() {
        // The pane shows `o01` at first and, scrolled to `n03`, the added
        // lines.
        for (no_color, scrolled, text, colour) in [
            (false, false, "o01", Color::Red),
            (false, true, "n04", Color::Green),
            (true, false, "o01", Color::Reset),
            (true, true, "n04", Color::Reset),
        ] {
            let (mut app, mut view) = (long_replace(), view().no_color(no_color));
            screen_handing_on_pane(&mut app, &mut view, 200, 30);
            if scrolled {
                for key in to_n03() {
                    special(&mut app, key);
                    screen_handing_on_pane(&mut app, &mut view, 200, 30);
                }
            }
            keys(&mut app, "?");

            let backend = screen_handing_on_pane(&mut app, &mut view, 200, 30);
            let buf = backend.buffer();

            let cell = &buf[find(buf, text)];
            assert_eq!(
                (cell.fg, cell.modifier),
                (colour, Modifier::DIM),
                "{text}, no_color {no_color}"
            );
        }
    }

    /// The pane drawn with a key waiting behind the draw, which shows
    /// `loading…` for an entry laid out again, as a key held down does.
    fn with_input_pending(app: &mut App, view: &mut View) -> TestBackend {
        view.set_input_pending(true);
        let backend = screen_handing_on_pane(app, view, 120, 30);
        view.set_input_pending(false);
        backend
    }

    /// `long_replace` scrolled to `n03`, switched with `s` and drawn
    /// while it loads, in a view that does not wait for it then.
    fn switched_while_loading() -> (App, View<'static>) {
        let (mut app, mut view) = (long_replace(), view().skipping_waits_for_input());
        after(&mut app, &mut view, &to_n03());
        special(&mut app, KeyCode::Char('s'));
        let loading = with_input_pending(&mut app, &mut view);
        assert!(loading.to_string().contains("loading…"), "{loading}");
        (app, view)
    }

    #[test]
    fn s_twice_around_a_loading_draw_keeps_the_top_line() {
        let (mut app, mut view) = switched_while_loading();

        special(&mut app, KeyCode::Char('s'));
        let unified = screen_handing_on_pane(&mut app, &mut view, 120, 30);

        assert!(first_body_row(&unified).contains("+ n03"), "{unified}");
    }

    #[test]
    fn a_key_while_the_switch_loads_moves_nothing_and_the_top_line_stays() {
        let (mut app, mut view) = switched_while_loading();

        special(&mut app, KeyCode::Char('j'));
        let side_by_side = screen_handing_on_pane(&mut app, &mut view, 120, 30);

        let first = first_body_row(&side_by_side);
        assert!(
            first.contains("- o03") && first.contains("+ n03"),
            "{side_by_side}"
        );
    }

    #[test]
    fn a_diff_left_side_by_side_shows_its_line_unified_on_return() {
        let (mut app, mut view) = (long_replace(), view());
        let mut keys = to_n03();
        // Back to the question's rows and switched there.
        keys.extend([KeyCode::Tab, KeyCode::Char('s')]);
        let switched = after(&mut app, &mut view, &keys);
        assert!(first_body_row(&switched).contains("- o03"), "{switched}");

        // To option B and back to option A.
        let back = after(
            &mut app,
            &mut view,
            &[KeyCode::Char('j'), KeyCode::Char('k')],
        );

        let first = first_body_row(&back);
        assert!(first.contains("+ n03") && !first.contains("o03"), "{back}");
    }

    #[test]
    fn s_in_the_full_screen_view_shows_the_diff_side_by_side() {
        let (mut app, mut view) = (long_replace(), view());

        let side_by_side = after(
            &mut app,
            &mut view,
            &[KeyCode::Char('z'), KeyCode::Char('s')],
        );

        assert!(
            first_body_row(&side_by_side).ends_with(" │  1   ctx"),
            "{side_by_side}"
        );
        insta::assert_snapshot!("diff_side_by_side_full_screen_120x30", side_by_side);
        let unified = after(&mut app, &mut view, &[KeyCode::Char('s')]);
        insta::assert_snapshot!("diff_unified_full_screen_120x30", unified);
    }

    // -----------------------------------------------------------------
    // The settings pane
    // -----------------------------------------------------------------

    const CONFIG: &str = "/home/me/Library/Application Support/asqr/settings.toml";

    /// The screen of the settings pane in `state`, `width`×`height` big.
    /// The states are the ones the pane has: the cursor on each row, a
    /// saved change, a failed one, a row a variable or a flag holds, the
    /// pane over a session, and without a place for the file.
    fn settings_screen(state: &str, width: u16, height: u16) -> TestBackend {
        use crate::settings::{Lock, Locks, SettingsStore};

        let held = |lock, layout| {
            Some(Locks {
                context: Some((layout, lock)),
                ..Locks::default()
            })
        };
        let free = Some(Locks::default());
        let (settings, session, keys_pressed, notice) = match state {
            "default" => (free, false, ",", None),
            "width" => (free, false, ",j", None),
            "context" => (free, false, ",jj", None),
            "changed" => (
                free,
                false,
                ",l",
                Some(Notice::new(
                    Tone::Success,
                    "✔ saved diffs open as: side by side",
                )),
            ),
            "over_a_session" => (free, true, ",", None),
            "locked_variable" => (
                held(Lock::Variable("ASQR_LAYOUT"), PaneLayout::Below),
                false,
                ",jj",
                None,
            ),
            "locked_variable_beside" => (
                held(Lock::Variable("ASQR_LAYOUT"), PaneLayout::Beside),
                false,
                ",jj",
                None,
            ),
            "locked_variable_auto" => (
                held(Lock::Variable("ASQR_LAYOUT"), PaneLayout::Auto),
                false,
                ",jj",
                None,
            ),
            "locked_flag" => (
                held(Lock::Flag("--layout"), PaneLayout::Below),
                false,
                ",jj",
                None,
            ),
            "failed" => (
                free,
                false,
                ",l",
                Some(Notice::new(
                    Tone::Error,
                    "cannot save the setting: settings.toml does not parse (line 1), so it is left as it is; the choice holds until asqr quits",
                )),
            ),
            "keep_files" => (free, false, ",jjj", None),
            "keep_files_locked" => (
                Some(Locks {
                    keep_files: Some((
                        crate::keep::KeepFiles::Exact,
                        Lock::Variable("ASQR_KEEP_FILES"),
                    )),
                    ..Locks::default()
                }),
                false,
                ",jjj",
                None,
            ),
            "no_file" => (None, false, ",", None),
            other => panic!("no state {other}"),
        };
        let store = match settings {
            Some(locks) => SettingsStore::load(Some(PathBuf::from(CONFIG)), locks).store,
            None => SettingsStore::default(),
        };
        let mut app = App::with_settings(store);
        if session {
            let session: Session = serde_json::from_str(EXAMPLE).expect("example parses");
            app.add(SessionState::new("batch", session, None));
        }
        keys(&mut app, keys_pressed);
        if let Some(notice) = notice {
            app.show(notice);
        }
        let mut view = View::for_tests("default", PaneLayout::Auto, Images::half_blocks())
            .home(Some(PathBuf::from("/home/me")));
        screen_in(&app, &mut view, width, height)
    }

    macro_rules! settings_screens {
        ($($test:ident: $state:literal, $width:literal x $height:literal;)*) => {$(
            #[test]
            fn $test() {
                insta::assert_snapshot!(
                    concat!("settings_", $state, "_", $width, "x", $height),
                    settings_screen($state, $width, $height)
                );
            }
        )*};
    }

    settings_screens! {
        settings_default_80x24: "default", 80 x 24;
        settings_default_120x40: "default", 120 x 40;
        settings_width_80x24: "width", 80 x 24;
        settings_width_120x40: "width", 120 x 40;
        settings_context_80x24: "context", 80 x 24;
        settings_context_120x40: "context", 120 x 40;
        settings_changed_80x24: "changed", 80 x 24;
        settings_changed_120x40: "changed", 120 x 40;
        settings_over_a_session_80x24: "over_a_session", 80 x 24;
        settings_over_a_session_120x40: "over_a_session", 120 x 40;
        settings_locked_variable_80x24: "locked_variable", 80 x 24;
        settings_locked_variable_120x40: "locked_variable", 120 x 40;
        settings_locked_variable_beside_80x24: "locked_variable_beside", 80 x 24;
        settings_locked_variable_beside_120x40: "locked_variable_beside", 120 x 40;
        settings_locked_variable_auto_80x24: "locked_variable_auto", 80 x 24;
        settings_locked_variable_auto_120x40: "locked_variable_auto", 120 x 40;
        settings_locked_flag_80x24: "locked_flag", 80 x 24;
        settings_locked_flag_120x40: "locked_flag", 120 x 40;
        settings_failed_80x24: "failed", 80 x 24;
        settings_failed_120x40: "failed", 120 x 40;
        settings_keep_files_80x24: "keep_files", 80 x 24;
        settings_keep_files_120x40: "keep_files", 120 x 40;
        settings_keep_files_locked_80x24: "keep_files_locked", 80 x 24;
        settings_keep_files_locked_120x40: "keep_files_locked", 120 x 40;
        settings_no_file_80x24: "no_file", 80 x 24;
        settings_no_file_120x40: "no_file", 120 x 40;
        settings_locked_variable_60x15: "locked_variable", 60 x 15;
        settings_failed_60x15: "failed", 60 x 15;
    }

    #[test]
    fn the_saved_notice_is_green_and_the_failed_one_red_under_the_pane() {
        let saved = settings_screen("changed", 80, 24);
        assert_eq!(
            look_at(saved.buffer(), "✔ saved diffs open as").0,
            Color::Green
        );
        let failed = settings_screen("failed", 80, 24);
        assert_eq!(
            look_at(failed.buffer(), "cannot save the setting").0,
            Color::Red
        );
    }

    #[test]
    fn the_settings_bar_replaces_the_keys_behind_it_and_drops_the_arrows_on_a_locked_row() {
        let bar = |state| {
            let backend = settings_screen(state, 80, 24);
            let rows = test_support::rows(backend.buffer());
            rows.last().expect("a key bar").trim_end().to_owned()
        };

        assert!(bar("default").starts_with(" ↑/↓  move   ←/→  change   esc  close"));
        assert!(bar("locked_variable").starts_with(" ↑/↓  move   esc  close"));
        assert!(!bar("locked_variable").contains("change"));
    }

    #[test]
    fn the_screen_behind_the_pane_is_dimmed_and_talqi_is_his_outline() {
        let backend = settings_screen("default", 120, 40);
        let buf = backend.buffer();

        assert!(
            buf[find(buf, "asqr · queue")]
                .modifier
                .contains(Modifier::DIM),
            "the title bar is dim"
        );
        assert!(
            !buf[find(buf, "Settings")].modifier.contains(Modifier::DIM),
            "the frame is not"
        );
    }

    #[test]
    fn the_pane_leaves_the_status_line_and_the_key_bar_free_on_the_smallest_screen() {
        let backend = settings_screen("failed", 60, 15);
        let rows = test_support::rows(backend.buffer());

        assert!(rows[13].contains("cannot save the setting"), "{backend}");
        assert!(rows[14].contains("esc  close"), "{backend}");
        assert!(
            rows.iter().any(|row| row.contains("╰")),
            "the frame's bottom edge is drawn: {backend}"
        );
    }

    #[test]
    fn the_empty_queue_names_the_settings_key_in_its_bar() {
        let backend = screen(&App::default(), 80, 24);
        let rows = test_support::rows(backend.buffer());

        assert!(
            rows.last()
                .expect("a key bar")
                .contains("w  queues   ,  settings   q  quit"),
            "{backend}"
        );
    }

    #[test]
    fn a_diff_opens_side_by_side_where_the_setting_says_so_and_s_shows_it_unified() {
        let (mut app, mut view) = (long_replace(), view());
        app.set_diff_layout(crate::tui::DiffLayout::SideBySide);

        let opened = after(&mut app, &mut view, &[KeyCode::Char('z')]);
        assert!(first_body_row(&opened).ends_with(" │  1   ctx"), "{opened}");
        let bar = test_support::rows(opened.buffer())
            .pop()
            .expect("a key bar");
        assert!(bar.contains("s  unified"), "{opened}");

        let unified = after(&mut app, &mut view, &[KeyCode::Char('s')]);
        assert!(
            !first_body_row(&unified).ends_with(" │  1   ctx"),
            "{unified}"
        );
    }
}
