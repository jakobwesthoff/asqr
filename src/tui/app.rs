// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The state across all waiting sessions (spec section 7.9): which one is
//! being answered, the session list behind `L`, the queue switcher behind
//! `w`, the intro overlay behind `i`, and notices about the queue. Sessions are kept in the order they are added, which the running
//! app keeps in queue order.

use std::collections::VecDeque;
use std::ops::Range;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::scroll::scroll;
use super::{
    DiffLayout, EditRequest, Effect, Extent, FieldShape, Offset, Page, PanePage, QueueChoice,
    REFUSED_NAME, RowCut, SessionState, SettingsKey, SettingsPane, Switcher, SwitcherKey,
    TOO_LONG_NAME, deletion_notice, hiding_notice, not_dismissed_notice,
};
use crate::format::{Answer, ContextEntry, SessionResult, same_session_id};
use crate::queue::{DeleteEmptyError, Hidden, HideError, QueueLocation, WaitingQueue};
use crate::settings::{Setting, SettingsStore};

/// How a finished session ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// With the person's note to the whole session, if they wrote one.
    Submitted {
        answers: Vec<Answer>,
        note: Option<String>,
    },
    /// With the reason, the note to the whole session and the answers of
    /// the questions with an answer or a note.
    Rejected {
        reason: Option<String>,
        note: Option<String>,
        answers: Vec<Answer>,
    },
}

/// What the running app has to do after a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppEffect {
    None,
    SaveDraft(SessionResult),
    /// Finish session `id`; the running app removes it afterwards.
    Finish {
        id: String,
        outcome: Outcome,
    },
    Quit,
    /// Open this entry in the app the system has for its file type.
    Open(ContextEntry),
    /// Open a field in the person's editor (ADR 74).
    Edit(EditRequest),
    /// Open the queue switcher over the queues looked at now (ADR 86).
    OpenQueues,
    /// The queue switcher closed without a switch.
    QueuesClosed,
    /// Save the value `Setting` has now in the settings file (ADR 92).
    SaveSetting(Setting),
    /// Watch this queue from now on (ADR 86).
    Switch(QueueLocation),
    /// Take this queue out of the lists for new work (ADR 108); the
    /// switcher stays open.
    HideQueue(QueueLocation),
    /// Delete this queue, which held nothing (ADR 114); the switcher stays
    /// open.
    DeleteEmptyQueue(QueueLocation),
}

/// What shows over the screen, at most one at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    /// The active session's keys.
    Help,
    /// The waiting sessions, with the cursor on this one.
    SessionList(usize),
    /// The active session's whole intro, from this line on.
    Intro(usize),
    /// The queue switcher (see [`App::switcher`]).
    Queues,
    /// The settings pane (see [`App::settings_pane`]).
    Settings,
}

/// The warning that tmux sends no focus reports. It fits the status line at
/// the minimum width of 60 columns with its mark, and names the option to
/// set; the README and spec section 8.9 say why.
pub const FOCUS_REPORTS_OFF: &str = "set tmux's focus-events on, or images may stay blank";

/// What kind of news a notice or a session's message is, which decides
/// its colour in the status line (ADR 38).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Plain news, such as a session file that was reloaded.
    Info,
    /// asqr refused an action or set something aside on purpose, such as
    /// a refused key or an invalid session answered with an error.
    Warning,
    /// An operation failed and nothing was done, such as a draft that
    /// could not be saved.
    Error,
    /// A session was sent.
    Success,
}

/// A line for the status line: an app's notice or a session's message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub tone: Tone,
    pub text: String,
    /// Where `text` holds a session's or a queue's name, which has no
    /// bound on its length.
    pub name: Option<Range<usize>>,
    /// Another name inside the text before `name`, such as the queue
    /// switched to or a session's id, which the status line cuts first
    /// where the notice does not fit (ADR 86).
    pub other: Option<Range<usize>>,
    /// What the status line cuts first where the notice does not fit.
    pub gives_way: GivesWay,
}

/// The part of a notice that names something that the status line cuts
/// first where the notice does not fit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GivesWay {
    /// The name, to the room its other parts leave, so they show whole: the
    /// closing quote and the counts of a session's notice (ADR 38).
    #[default]
    Name,
    /// The text after the name, so a queue's name shows whole before a
    /// reason (ADR 86).
    After,
}

impl Notice {
    pub fn new(tone: Tone, text: impl Into<String>) -> Self {
        Notice {
            tone,
            text: text.into(),
            name: None,
            other: None,
            gives_way: GivesWay::Name,
        }
    }

    /// A notice that reads `before`, `name` and `after` in a row and keeps
    /// where the name stands.
    pub fn naming(tone: Tone, before: &str, name: &str, after: &str) -> Self {
        let start = before.len();
        Notice {
            tone,
            text: format!("{before}{name}{after}"),
            name: Some(start..start + name.len()),
            other: None,
            gives_way: GivesWay::Name,
        }
    }

    /// A notice that names a queue, as [`Notice::naming`] names a session:
    /// where it does not fit, the text after the queue's name gives way
    /// first (ADR 86).
    pub fn naming_queue(tone: Tone, before: &str, name: &str, after: &str) -> Self {
        Notice {
            gives_way: GivesWay::After,
            ..Notice::naming(tone, before, name, after)
        }
    }

    /// A notice that names a queue as [`Notice::naming_queue`] does, and
    /// another name before it: it reads `start`, `other`, `before`, `name`
    /// and `after` in a row. Where it does not fit, `other` gives way
    /// first, then the text after the queue's name; the words around the
    /// names stay (ADR 86).
    pub fn naming_queue_after(
        tone: Tone,
        start: &str,
        other: &str,
        before: &str,
        name: &str,
        after: &str,
    ) -> Self {
        let other_start = start.len();
        Notice {
            other: Some(other_start..other_start + other.len()),
            ..Notice::naming_queue(tone, &format!("{start}{other}{before}"), name, after)
        }
    }
}

/// A session asqr answered with an error result because its file is
/// invalid, which a dialog shows with every error (spec section 7.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid {
    pub id: String,
    /// Each problem the file has, apart, as parsing and validation found
    /// them.
    pub errors: Vec<String>,
}

#[derive(Debug, Default)]
pub struct App {
    sessions: Vec<SessionState>,
    active: usize,
    /// The cursor of the open session list.
    list: Option<usize>,
    /// The first line of the active session's intro shown in the open
    /// intro overlay.
    intro: Option<usize>,
    /// The intro's lines the overlay showed in the last draw, which is how
    /// far its keys can scroll it.
    intro_page: Extent,
    notice: Option<Notice>,
    /// The invalid sessions whose dialogs are still to be closed, the one
    /// shown first.
    invalid: VecDeque<Invalid>,
    /// Whether the last frame showed the dialog in front. False until a
    /// frame does, as before the first or under the message of a terminal
    /// too small for asqr.
    dialog_seen: bool,
    /// The queues no asqr watches in which sessions wait (ADR 86).
    elsewhere: Vec<WaitingQueue>,
    /// While a finished session is replayed: how many sessions wait in the
    /// queue it was found in.
    replay_waiting: usize,
    /// The open queue switcher.
    switcher: Option<Switcher>,
    /// The layout diffs open in.
    diff_layout: DiffLayout,
    /// The settings of this run (ADR 92).
    settings: SettingsStore,
    /// The open settings pane.
    pane: Option<SettingsPane>,
}

impl App {
    /// An app with no session, run with `settings`: diffs open in the
    /// layout they say.
    pub fn with_settings(settings: SettingsStore) -> Self {
        App {
            diff_layout: settings.effective().diff_layout,
            settings,
            ..App::default()
        }
    }

    /// Sets how many sessions wait in the queue a replay shows; the title
    /// bar and the status line count them.
    pub fn set_replay_waiting(&mut self, waiting: usize) {
        self.replay_waiting = waiting;
    }

    /// See [`Self::set_replay_waiting`].
    pub fn replay_waiting(&self) -> usize {
        self.replay_waiting
    }

    /// The settings of this run.
    pub fn settings(&self) -> &SettingsStore {
        &self.settings
    }

    /// Says in the status line what was wrong with the settings file: the
    /// problem itself where there is one, how many where there are several.
    /// A notice already showing stays, as the status line holds one; the
    /// log has every problem.
    pub fn report_settings_problems(&mut self, problems: &[String]) {
        if self.notice.is_some() {
            return;
        }
        match problems {
            [] => {}
            [problem] => self.notice(Tone::Warning, problem.clone()),
            problems => self.notice(
                Tone::Warning,
                format!(
                    "settings.toml: {} problems, the defaults apply (see the log)",
                    problems.len()
                ),
            ),
        }
    }

    /// Warns that tmux sends asqr no focus reports, so a Kitty image that
    /// tmux dropped while asqr was out of view stays blank (ADR 111). A
    /// notice already showing stays, as for the settings problems; the log
    /// has the warning either way.
    pub fn report_focus_reports_off(&mut self) {
        if self.notice.is_none() {
            self.notice(Tone::Warning, FOCUS_REPORTS_OFF);
        }
    }

    /// Shows what the first start's save came to. A write that failed
    /// always shows. The confirmation shows only where no other notice
    /// does, as the status line holds one.
    pub fn show_first_start_notice(&mut self, notice: Notice) {
        if notice.tone == Tone::Error || self.notice.is_none() {
            self.show(notice);
        }
    }

    /// Adds a session at the end of the queue. A session whose id is known
    /// already is a replaced file: it takes the place of the open one and
    /// keeps the answers that still fit.
    ///
    /// When the active session's new file has no intro, its open intro
    /// overlay closes, as there is nothing left to show and it would still
    /// take every key. A shorter intro needs nothing here: the draw shows
    /// it from within its length, and the next key scrolls from there.
    pub fn add(&mut self, mut state: SessionState) {
        match self.position(state.id()) {
            Some(index) => {
                self.sessions[index].replace_session(state.session().clone());
                if index == self.active && state.session().intro.is_none() {
                    self.intro = None;
                }
            }
            None => {
                state.set_default_diff_layout(self.diff_layout);
                self.sessions.push(state);
            }
        }
    }

    /// Removes session `id`. The session after it takes over when it was
    /// the active one, or the one before when it was the last. An open
    /// session list keeps its cursor on a session, and closes when none is
    /// left.
    pub fn remove(&mut self, id: &str) {
        let Some(index) = self.position(id) else {
            return;
        };
        if index == self.active {
            self.intro = None;
        }
        self.sessions.remove(index);
        if index < self.active || self.active >= self.sessions.len() {
            self.active = self.active.saturating_sub(1);
        }
        let last = self.sessions.len().checked_sub(1);
        self.list = self.list.zip(last).map(|(cursor, last)| cursor.min(last));
    }

    /// Gives session `id` the title of the session its `follows` names.
    pub fn set_follows_title(&mut self, id: &str, title: Option<String>) {
        if let Some(index) = self.position(id) {
            self.sessions[index].set_follows_title(title);
        }
    }

    fn position(&self, id: &str) -> Option<usize> {
        self.sessions
            .iter()
            .position(|state| same_session_id(state.id(), id))
    }

    pub fn sessions(&self) -> &[SessionState] {
        &self.sessions
    }

    pub fn active(&self) -> Option<&SessionState> {
        self.sessions.get(self.active)
    }

    /// The highlighted entry while the session list is open.
    pub fn list_cursor(&self) -> Option<usize> {
        self.list
    }

    /// Shows `text` as `tone` until the next key or paste, such as a
    /// session archived because it collided with an unread result (spec
    /// section 5.7).
    pub fn notice(&mut self, tone: Tone, text: impl Into<String>) {
        self.show(Notice::new(tone, text));
    }

    /// Shows `notice` until the next key or paste, as [`App::notice`]
    /// does, for a notice that names a session.
    pub fn show(&mut self, notice: Notice) {
        self.notice = Some(notice);
    }

    pub fn current_notice(&self) -> Option<&Notice> {
        self.notice.as_ref()
    }

    /// Shows the dialog of `invalid` after those still open, so a scan
    /// that finds several invalid files shows each of them in turn.
    pub fn report_invalid(&mut self, invalid: Invalid) {
        self.invalid.push_back(invalid);
    }

    /// Takes the queues no asqr watches in which sessions wait, and says
    /// whether that changed what the status line shows.
    pub fn set_elsewhere(&mut self, queues: Vec<WaitingQueue>) -> bool {
        let changed = self.elsewhere != queues;
        self.elsewhere = queues;
        changed
    }

    /// The queues no asqr watches in which sessions wait.
    pub fn elsewhere(&self) -> &[WaitingQueue] {
        &self.elsewhere
    }

    /// Sets the layout diffs open in, for the sessions shown now and for
    /// those added later. A diff the person switched with `s` keeps its
    /// layout.
    pub fn set_diff_layout(&mut self, layout: DiffLayout) {
        self.diff_layout = layout;
        for state in &mut self.sessions {
            state.set_default_diff_layout(layout);
        }
    }

    /// Opens the queue switcher over `choice`.
    pub fn open_queues(&mut self, choice: QueueChoice) {
        self.switcher = Some(Switcher::new(choice));
    }

    /// The open settings pane.
    pub fn settings_pane(&self) -> Option<&SettingsPane> {
        self.pane.as_ref()
    }

    /// The open queue switcher.
    pub fn switcher(&self) -> Option<&Switcher> {
        self.switcher.as_ref()
    }

    /// Says what came of the hiding of queue `label`.
    pub fn hidden(&mut self, label: &str, outcome: &Result<Hidden, HideError>) {
        self.show(hiding_notice(label, outcome));
    }

    /// Says what came of the deletion of queue `label`.
    pub fn deleted(&mut self, label: &str, outcome: &Result<(), DeleteEmptyError>) {
        self.show(deletion_notice(label, outcome));
    }

    /// Hands the open switcher the queues looked at again after a hiding or a deletion.
    pub fn refresh_queues(&mut self, choice: QueueChoice) {
        if let Some(switcher) = &mut self.switcher {
            switcher.refresh(choice);
        }
    }

    /// Takes whether the last frame showed the dialog of an invalid
    /// session, which decides whether the next key closes it.
    pub fn set_dialog_shown(&mut self, shown: bool) {
        self.dialog_seen = shown;
    }

    /// Takes whether the last frame showed the active session with nothing
    /// over it, which makes the session seen (see [`SessionState::seen`]).
    pub fn set_session_shown(&mut self, shown: bool) {
        if shown && let Some(state) = self.sessions.get_mut(self.active) {
            state.mark_seen();
        }
    }

    /// Closes the dialog in front if the last frame showed it, and says
    /// whether it did. The next dialog waits for a frame of its own.
    fn close_seen_dialog(&mut self) -> bool {
        if self.dialog_seen && self.invalid.pop_front().is_some() {
            self.dialog_seen = false;
            return true;
        }
        false
    }

    /// The invalid session whose dialog shows.
    pub fn invalid_shown(&self) -> Option<&Invalid> {
        self.invalid.front()
    }

    /// The first line of the intro shown while its overlay is open.
    pub fn intro_scroll(&self) -> Option<usize> {
        self.intro
    }

    /// The overlay the screen shows. Over the empty queue only the queue
    /// switcher and the settings pane show. Keys open
    /// one at a time, since each takes the key that would open another; were
    /// several open, the one shown is the one [`App::handle`] gives the keys
    /// to first. The intro shows only for a session that has one, also an
    /// empty one; [`App::add`] closes it when a replaced file drops it.
    pub fn overlay(&self) -> Option<Overlay> {
        if self.switcher.is_some() {
            return Some(Overlay::Queues);
        }
        if self.pane.is_some() {
            return Some(Overlay::Settings);
        }
        let state = self.active()?;
        if let Some(scroll) = self.intro
            && state.session().intro.is_some()
        {
            return Some(Overlay::Intro(scroll));
        }
        if let Some(cursor) = self.list {
            return Some(Overlay::SessionList(cursor));
        }
        state.help().then_some(Overlay::Help)
    }

    /// Takes what the last draw of the intro overlay showed, which depends
    /// on the size of the terminal.
    pub fn set_intro_page(&mut self, page: Extent) {
        self.intro_page = page;
    }

    /// Hands the active session what its context pane showed in the last
    /// draw, which is how far the pane's keys can scroll it.
    pub fn set_pane_page(&mut self, page: Option<PanePage>) {
        if let Some(state) = self.sessions.get_mut(self.active) {
            state.set_pane_page(page);
        }
    }

    /// Hands the active session what the last draw showed of the range of
    /// the row under its cursor, which is how far its keys move the view.
    pub fn set_row_cut(&mut self, cut: Option<RowCut>) {
        if let Some(state) = self.sessions.get_mut(self.active) {
            state.set_row_cut(cut);
        }
    }

    /// Hands the active session where its field or note that has the keys
    /// was drawn, which `↑`/`↓` move through, and says whether that moved
    /// the text cursor, so the screen shows it where it went. A draw
    /// without one, as under an overlay, leaves the last one.
    pub fn set_field_shape(&mut self, shape: Option<FieldShape>) -> bool {
        match (self.sessions.get_mut(self.active), shape) {
            (Some(state), Some(shape)) => state.set_field_shape(shape),
            _ => false,
        }
    }

    /// A key while the intro overlay is open. It reads like a pager, so
    /// only `esc`, `q` and `i` close it and other keys do nothing: a key
    /// meant to scroll never closes it by accident.
    fn intro_key(&mut self, key: KeyEvent, top: usize) -> AppEffect {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('c') if control => return AppEffect::Quit,
            KeyCode::Esc | KeyCode::Char('q' | 'i') if !control => {
                self.intro = None;
                return AppEffect::None;
            }
            _ => {}
        }
        let page = Page {
            rows: self.intro_page,
            columns: Extent::default(),
        };
        if let Some(offset) = scroll(key, Offset { top, left: 0 }, page, true) {
            self.intro = Some(offset.top);
        }
        AppEffect::None
    }

    pub fn handle(&mut self, key: KeyEvent) -> AppEffect {
        self.notice = None;
        // The dialog of an invalid session closes on any key, `ctrl-c`
        // included, as the help does, and the key does nothing else: it
        // stands over the screen, so the person cannot see what the key
        // would act on. A dialog no frame showed, as under the message of
        // a terminal too small for asqr, is not what the person sees, so
        // the key acts as without it.
        if self.close_seen_dialog() {
            return AppEffect::None;
        }
        if let Some(switcher) = &mut self.switcher {
            return match switcher.handle(key) {
                SwitcherKey::Stay => AppEffect::None,
                SwitcherKey::Refused => {
                    self.notice(Tone::Warning, REFUSED_NAME);
                    AppEffect::None
                }
                SwitcherKey::TooLong => {
                    self.notice(Tone::Warning, TOO_LONG_NAME);
                    AppEffect::None
                }
                SwitcherKey::Quit => AppEffect::Quit,
                SwitcherKey::Close => {
                    self.switcher = None;
                    AppEffect::QueuesClosed
                }
                SwitcherKey::Switch(target) => {
                    self.switcher = None;
                    AppEffect::Switch(target)
                }
                SwitcherKey::CannotDismiss(why) => {
                    self.show(not_dismissed_notice(&why));
                    AppEffect::None
                }
                SwitcherKey::Hide(target) => AppEffect::HideQueue(target),
                SwitcherKey::Delete(target) => AppEffect::DeleteEmptyQueue(target),
            };
        }
        if let Some(pane) = &mut self.pane {
            let locked = self.settings.lock(pane.setting()).is_some();
            return match pane.handle(key, locked) {
                SettingsKey::Stay => AppEffect::None,
                SettingsKey::Close => {
                    self.pane = None;
                    AppEffect::None
                }
                SettingsKey::Quit => AppEffect::Quit,
                SettingsKey::Change(setting, direction) => {
                    self.settings.step(setting, direction);
                    self.set_diff_layout(self.settings.effective().diff_layout);
                    AppEffect::SaveSetting(setting)
                }
            };
        }
        if let Some(scroll) = self.intro {
            return self.intro_key(key, scroll);
        }
        let quit = key.code == KeyCode::Char('q')
            || (key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL));

        if let Some(cursor) = self.list {
            return match key.code {
                _ if quit => AppEffect::Quit,
                KeyCode::Char('j') | KeyCode::Down => {
                    self.list = Some((cursor + 1).min(self.sessions.len().saturating_sub(1)));
                    AppEffect::None
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    self.list = Some(cursor.saturating_sub(1));
                    AppEffect::None
                }
                KeyCode::Enter => {
                    // `remove` keeps the cursor in range. An index past
                    // the end would leave the person on "Nothing to
                    // answer" while sessions wait, so it is bounded here
                    // too.
                    self.active = cursor.min(self.sessions.len().saturating_sub(1));
                    self.list = None;
                    AppEffect::None
                }
                KeyCode::Esc | KeyCode::Char('L') => {
                    self.list = None;
                    AppEffect::None
                }
                _ => AppEffect::None,
            };
        }

        let Some(state) = self.sessions.get_mut(self.active) else {
            return match key.code {
                _ if quit => AppEffect::Quit,
                KeyCode::Char('w') => AppEffect::OpenQueues,
                KeyCode::Char(',') => {
                    self.pane = Some(SettingsPane::default());
                    AppEffect::None
                }
                _ => AppEffect::None,
            };
        };
        let effect = state.handle(key);
        self.apply(effect)
    }

    /// Text the person pasted, which the active session places (see
    /// [`SessionState::paste`]). While the intro or the session list shows
    /// it goes nowhere, as they take every key.
    pub fn paste(&mut self, text: &str) -> AppEffect {
        self.notice = None;
        // As over the help, a paste closes the dialog the person saw and
        // goes nowhere.
        if self.close_seen_dialog() {
            return AppEffect::None;
        }
        // Under the switcher a paste goes into the name of a new queue at
        // most, never into the session behind it.
        if let Some(switcher) = &mut self.switcher {
            match switcher.paste(text) {
                SwitcherKey::Refused => self.notice(Tone::Warning, REFUSED_NAME),
                SwitcherKey::TooLong => self.notice(Tone::Warning, TOO_LONG_NAME),
                _ => {}
            }
            return AppEffect::None;
        }
        if self.pane.is_some() || self.intro.is_some() || self.list.is_some() {
            return AppEffect::None;
        }
        let Some(state) = self.sessions.get_mut(self.active) else {
            return AppEffect::None;
        };
        let effect = state.paste(text);
        self.apply(effect)
    }

    /// Takes `text` back from the person's editor into the active
    /// session's focused field (see [`SessionState::edited`]). Nothing ran
    /// in between, so the session is the one `ctrl-g` came from.
    pub fn edited(&mut self, text: &str) -> AppEffect {
        let Some(state) = self.sessions.get_mut(self.active) else {
            return AppEffect::None;
        };
        let effect = state.edited(text);
        self.apply(effect)
    }

    /// What the active session's `effect` asks of the app.
    fn apply(&mut self, effect: Effect) -> AppEffect {
        let state = &self.sessions[self.active];
        match effect {
            Effect::None => AppEffect::None,
            Effect::DraftChanged => AppEffect::SaveDraft(state.to_draft()),
            Effect::Submit { answers, note } => AppEffect::Finish {
                id: state.id().to_owned(),
                outcome: Outcome::Submitted { answers, note },
            },
            Effect::Reject {
                reason,
                note,
                answers,
            } => AppEffect::Finish {
                id: state.id().to_owned(),
                outcome: Outcome::Rejected {
                    reason,
                    note,
                    answers,
                },
            },
            Effect::Quit => AppEffect::Quit,
            Effect::Open(entry) => AppEffect::Open(entry),
            Effect::Edit(request) => AppEffect::Edit(request),
            Effect::OpenQueues => AppEffect::OpenQueues,
            Effect::OpenSettings => {
                self.pane = Some(SettingsPane::default());
                AppEffect::None
            }
            Effect::OpenSessionList => {
                self.list = Some(self.active);
                AppEffect::None
            }
            Effect::ShowIntro => {
                self.intro = Some(0);
                AppEffect::None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::graphics::{Graphics, Images, Protocol};
    use crate::settings::Locks;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::*;
    use crate::format::Session;
    use crate::tui::render::{PaneLayout, View, draw};

    fn session(question: &str) -> Session {
        serde_json::from_str(&format!(
            r#"{{"asqr": 2, "questions": [{{"id": "{question}", "text": "?", "kind": "single",
                "options": [{{"id": "a", "label": "A"}}]}}]}}"#
        ))
        .expect("test session parses")
    }

    fn state(id: &str) -> SessionState {
        SessionState::new(id, session("q"), None)
    }

    fn key(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
    }

    fn code(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn app(ids: &[&str]) -> App {
        let mut app = App::default();
        for id in ids {
            app.add(state(id));
        }
        app
    }

    /// A session whose one question shows a diff.
    fn diff_state(id: &str) -> SessionState {
        let session = serde_json::from_str(
            r#"{"asqr": 2, "questions": [{"id": "q", "text": "?", "kind": "single",
                "context": [{"type": "diff", "old": {"content": "a\n"}, "new": {"content": "b\n"}}],
                "options": [{"id": "a", "label": "A"}]}]}"#,
        )
        .expect("test session parses");
        SessionState::new(id, session, None)
    }

    #[test]
    fn an_app_run_with_settings_opens_diffs_as_they_say() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let config = scratch.path().join("settings.toml");
        std::fs::write(&config, "diff_layout = \"side-by-side\"\n").expect("written");
        let settings = SettingsStore::load(Some(config), Locks::default()).store;
        let mut app = App::with_settings(settings.clone());

        app.add(diff_state("first"));

        assert!(app.active().expect("a session").side_by_side());
        assert_eq!(app.settings(), &settings);
    }

    fn problems(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|text| (*text).to_owned()).collect()
    }

    #[test]
    fn a_problem_with_the_settings_file_shows_as_a_warning() {
        let mut app = App::default();

        app.report_settings_problems(&problems(&[
            "settings.toml: context = 3 is not x; auto applies",
        ]));

        assert_eq!(
            app.current_notice(),
            Some(&Notice::new(
                Tone::Warning,
                "settings.toml: context = 3 is not x; auto applies"
            ))
        );
    }

    #[test]
    fn several_problems_show_as_a_count() {
        let mut app = App::default();

        app.report_settings_problems(&problems(&["one", "two", "three"]));

        assert_eq!(
            app.current_notice(),
            Some(&Notice::new(
                Tone::Warning,
                "settings.toml: 3 problems, the defaults apply (see the log)"
            ))
        );
    }

    #[test]
    fn the_confirmation_of_the_first_start_shows_where_no_notice_does() {
        let mut app = App::default();

        app.show_first_start_notice(Notice::new(
            Tone::Success,
            "✔ saved keep files: compact copies",
        ));

        assert_eq!(
            app.current_notice(),
            Some(&Notice::new(
                Tone::Success,
                "✔ saved keep files: compact copies"
            ))
        );
    }

    #[test]
    fn the_confirmation_of_the_first_start_leaves_a_notice_already_showing() {
        let mut app = App::default();
        app.notice(Tone::Warning, "a session was archived unanswered");

        app.show_first_start_notice(Notice::new(
            Tone::Success,
            "✔ saved keep files: compact copies",
        ));

        assert_eq!(
            app.current_notice(),
            Some(&Notice::new(
                Tone::Warning,
                "a session was archived unanswered"
            ))
        );
    }

    #[test]
    fn a_write_of_the_first_start_that_failed_always_shows() {
        let mut app = App::default();
        app.notice(Tone::Warning, "a session was archived unanswered");
        let failed = Notice::new(
            Tone::Error,
            "cannot save the setting: settings.toml is read-only; the choice holds until asqr quits",
        );

        app.show_first_start_notice(failed.clone());

        assert_eq!(app.current_notice(), Some(&failed));
    }

    #[test]
    fn the_focus_reports_warning_shows_unless_a_notice_is_there() {
        let mut app = App::default();
        app.report_focus_reports_off();
        assert_eq!(
            app.current_notice(),
            Some(&Notice::new(Tone::Warning, FOCUS_REPORTS_OFF))
        );

        let mut app = App::default();
        app.report_settings_problems(&problems(&["a problem"]));
        app.report_focus_reports_off();
        assert_eq!(
            app.current_notice(),
            Some(&Notice::new(Tone::Warning, "a problem"))
        );
    }

    /// With its mark, the warning fits the narrowest screen asqr draws.
    #[test]
    fn the_focus_reports_warning_fits_the_minimum_width() {
        assert!(FOCUS_REPORTS_OFF.chars().count() + 2 <= 60);
    }

    #[test]
    fn no_problem_shows_nothing_and_a_notice_already_there_stays() {
        let mut app = App::default();
        app.report_settings_problems(&[]);
        assert_eq!(app.current_notice(), None);

        app.notice(Tone::Error, "an invalid session");
        app.report_settings_problems(&problems(&["a problem"]));

        assert_eq!(
            app.current_notice(),
            Some(&Notice::new(Tone::Error, "an invalid session"))
        );
    }

    // -----------------------------------------------------------------
    // The settings pane
    // -----------------------------------------------------------------

    /// An app with the session `diff_state` shows, run with `settings`.
    fn with_settings(settings: SettingsStore) -> App {
        let mut app = App::with_settings(settings);
        app.add(diff_state("diffs"));
        app
    }

    fn comma() -> KeyEvent {
        key(',')
    }

    #[test]
    fn the_comma_opens_the_settings_over_a_session_and_over_the_empty_queue() {
        let mut over_a_session = with_settings(SettingsStore::default());
        let mut over_nothing = App::default();

        for app in [&mut over_a_session, &mut over_nothing] {
            assert_eq!(app.handle(comma()), AppEffect::None);
            assert_eq!(app.overlay(), Some(Overlay::Settings));
            assert_eq!(app.settings_pane().map(SettingsPane::cursor), Some(0));
        }
    }

    #[test]
    fn the_comma_types_in_a_field() {
        let mut app = App::default();
        app.add(SessionState::new(
            "text",
            serde_json::from_str(
                r#"{"asqr": 2, "questions": [{"id": "t", "text": "?", "kind": "text"}]}"#,
            )
            .expect("test session parses"),
            None,
        ));

        app.handle(comma());

        assert_eq!(app.settings_pane(), None);
    }

    #[test]
    fn the_pane_takes_the_keys_and_the_comma_closes_it() {
        let mut app = with_settings(SettingsStore::default());
        app.handle(comma());

        assert_eq!(app.handle(key('j')), AppEffect::None);
        assert_eq!(app.settings_pane().map(SettingsPane::cursor), Some(1));
        assert_eq!(app.handle(key('x')), AppEffect::None);
        assert!(!app.active().expect("a session").help());

        app.handle(code(KeyCode::Esc));
        for closing in [comma(), key('q'), code(KeyCode::Esc)] {
            app.handle(comma());
            assert!(app.settings_pane().is_some());
            assert_eq!(app.handle(closing), AppEffect::None);
            assert_eq!(app.settings_pane(), None, "{closing:?}");
            assert_eq!(app.overlay(), None);
        }
    }

    #[test]
    fn ctrl_c_quits_from_the_pane() {
        let mut app = with_settings(SettingsStore::default());
        app.handle(comma());

        let quit = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);

        assert_eq!(app.handle(quit), AppEffect::Quit);
    }

    #[test]
    fn right_changes_the_setting_under_the_cursor_and_asks_for_it_to_be_saved() {
        let mut app = with_settings(SettingsStore::default());
        app.handle(comma());

        assert_eq!(
            app.handle(code(KeyCode::Right)),
            AppEffect::SaveSetting(Setting::DiffLayout)
        );

        assert_eq!(
            app.settings().effective().diff_layout,
            DiffLayout::SideBySide
        );
        assert!(
            app.sessions().iter().all(SessionState::side_by_side),
            "the open session shows its diff as the setting says"
        );
        assert_eq!(app.settings_pane().map(SettingsPane::cursor), Some(0));

        app.handle(key('j'));
        app.handle(code(KeyCode::Left));
        assert_eq!(
            app.settings().effective().max_question_width,
            crate::tui::render::ReadingWidth::Columns80,
            "one step back from 100 columns"
        );
    }

    #[test]
    fn a_row_a_flag_or_a_variable_holds_changes_nothing() {
        let settings = SettingsStore::load(
            None,
            Locks {
                context: Some((
                    crate::tui::render::PaneLayout::Below,
                    crate::settings::Lock::Variable("ASQR_LAYOUT"),
                )),
                ..Locks::default()
            },
        )
        .store;
        let mut app = with_settings(settings.clone());
        app.handle(comma());
        app.handle(key('j'));
        app.handle(key('j'));

        assert_eq!(app.handle(code(KeyCode::Right)), AppEffect::None);
        assert_eq!(app.handle(code(KeyCode::Left)), AppEffect::None);

        assert_eq!(app.settings(), &settings);
        assert_eq!(app.current_notice(), None, "no notice either");
    }

    #[test]
    fn a_paste_under_the_pane_goes_nowhere() {
        let mut app = with_settings(SettingsStore::default());
        app.handle(comma());

        assert_eq!(app.paste("typed"), AppEffect::None);

        assert!(app.settings_pane().is_some());
    }

    #[test]
    fn a_session_added_after_the_diff_layout_changed_opens_in_it() {
        let mut app = App::default();
        app.set_diff_layout(DiffLayout::SideBySide);

        app.add(diff_state("later"));

        assert!(app.active().expect("a session").side_by_side());
    }

    #[test]
    fn a_changed_diff_layout_reaches_the_open_sessions() {
        let mut app = App::default();
        app.add(diff_state("first"));
        app.add(diff_state("second"));
        assert!(app.sessions().iter().all(|state| !state.side_by_side()));

        app.set_diff_layout(DiffLayout::SideBySide);

        assert!(app.sessions().iter().all(SessionState::side_by_side));
        app.set_diff_layout(DiffLayout::Unified);
        assert!(app.sessions().iter().all(|state| !state.side_by_side()));
    }

    fn active_id(app: &App) -> Option<&str> {
        app.active().map(SessionState::id)
    }

    #[test]
    fn answers_the_first_session_in_queue_order() {
        let app = app(&["first", "second"]);

        assert_eq!(active_id(&app), Some("first"));
        assert_eq!(app.sessions().len(), 2);
    }

    #[test]
    fn a_shown_frame_marks_only_the_active_session_seen() {
        let mut app = app(&["first", "second"]);

        app.set_session_shown(false);
        assert!(app.sessions().iter().all(|state| !state.seen()));
        app.set_session_shown(true);
        assert_eq!(
            app.sessions()
                .iter()
                .map(SessionState::seen)
                .collect::<Vec<_>>(),
            [true, false]
        );

        App::default().set_session_shown(true);
    }

    #[test]
    fn with_nothing_waiting_only_quitting_does_anything() {
        let mut app = App::default();

        assert_eq!(app.active().map(SessionState::id), None);
        assert_eq!(app.handle(key('1')), AppEffect::None);
        assert_eq!(app.handle(key('q')), AppEffect::Quit);
        assert_eq!(
            app.handle(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)),
            AppEffect::Quit
        );
    }

    #[test]
    fn turns_session_effects_into_app_effects() {
        let mut app = app(&["one"]);

        // Picking moves on to the review, which opens on Submit; the session
        // note and Reject are the rows below.
        let AppEffect::SaveDraft(draft) = app.handle(key('1')) else {
            panic!("picking saves the draft");
        };
        assert_eq!(draft.id, "one");

        let AppEffect::Finish { id, outcome } = app.handle(code(KeyCode::Enter)) else {
            panic!("enter on Submit finishes the session");
        };
        assert_eq!(id, "one");
        assert!(
            matches!(outcome, Outcome::Submitted { answers, note: None } if answers.len() == 1)
        );

        app.handle(key('j'));
        app.handle(key('k'));
        assert_eq!(
            app.handle(code(KeyCode::Enter)),
            AppEffect::Finish {
                id: "one".into(),
                outcome: Outcome::Submitted {
                    answers: vec![Answer {
                        selected: vec!["a".into()],
                        ..Answer::new("q")
                    }],
                    note: Some("k".into())
                }
            },
            "the session note took the k"
        );

        app.handle(code(KeyCode::Down));
        assert_eq!(
            app.handle(code(KeyCode::Enter)),
            AppEffect::Finish {
                id: "one".into(),
                outcome: Outcome::Rejected {
                    reason: None,
                    note: Some("k".into()),
                    answers: vec![Answer {
                        selected: vec!["a".into()],
                        ..Answer::new("q")
                    }],
                }
            },
            "a reject keeps the session note and the answer"
        );
        app.handle(code(KeyCode::Esc));
        assert_eq!(app.handle(key('q')), AppEffect::Quit);
    }

    #[test]
    fn opening_the_entry_shown_passes_through() {
        for entry in [
            r#"{"type": "image", "path": "/i.png"}"#,
            r#"{"type": "code", "content": "fn main() {}"}"#,
        ] {
            let mut app = App::default();
            let session: Session = serde_json::from_str(&format!(
                r#"{{"asqr": 2, "questions": [{{"id": "q", "text": "?", "kind": "single", "context": [{entry}],
                    "options": [{{"id": "a", "label": "A"}}]}}]}}"#
            ))
            .expect("parses");
            let shown = session.questions[0].context[0].clone();
            app.add(SessionState::new("shown", session, None));

            assert_eq!(app.handle(key('o')), AppEffect::Open(shown), "{entry}");
        }
    }

    #[test]
    fn the_list_switches_between_sessions() {
        let mut app = app(&["first", "second", "third"]);

        assert_eq!(app.handle(key('L')), AppEffect::None);
        assert_eq!(app.list_cursor(), Some(0));
        app.handle(key('j'));
        app.handle(code(KeyCode::Down));
        app.handle(code(KeyCode::Down));
        assert_eq!(app.list_cursor(), Some(2), "stops at the last session");
        app.handle(key('k'));
        app.handle(code(KeyCode::Up));
        app.handle(code(KeyCode::Up));
        app.handle(key('j'));
        assert_eq!(app.handle(code(KeyCode::Enter)), AppEffect::None);

        assert_eq!(app.list_cursor(), None);
        assert_eq!(active_id(&app), Some("second"));
    }

    #[test]
    fn the_list_closes_without_switching() {
        let mut app = app(&["first", "second"]);

        for close in [code(KeyCode::Esc), key('L')] {
            app.handle(key('L'));
            app.handle(key('j'));
            app.handle(close);
            assert_eq!((app.list_cursor(), active_id(&app)), (None, Some("first")));
        }
        app.handle(key('L'));
        assert_eq!(
            app.handle(key('x')),
            AppEffect::None,
            "other keys do nothing in the list"
        );
        assert_eq!(
            app.handle(key('q')),
            AppEffect::Quit,
            "quitting works from the list"
        );
    }

    #[test]
    fn adding_a_known_id_replaces_that_session_keeping_answers() {
        let mut app = app(&["batch"]);
        app.handle(key('1'));

        app.add(SessionState::new("BATCH", session("q"), None));

        assert_eq!(app.sessions().len(), 1);
        let answers = app.active().expect("active").answers();
        assert_eq!(
            answers[0].selected,
            ["a"],
            "the answer still fits the new file"
        );
    }

    #[test]
    fn removing_sessions_keeps_the_active_one_where_possible() {
        let mut app = app(&["first", "second", "third"]);
        app.handle(key('L'));
        app.handle(key('j'));
        app.handle(code(KeyCode::Enter));

        app.remove("first");
        assert_eq!(active_id(&app), Some("second"));

        app.remove("SECOND");
        assert_eq!(active_id(&app), Some("third"), "the next one takes over");

        app.remove("third");
        app.remove("unknown");
        assert_eq!(active_id(&app), None);
    }

    #[test]
    fn removing_the_last_session_moves_back_to_the_one_before() {
        let mut app = app(&["first", "second"]);
        app.handle(key('L'));
        app.handle(key('j'));
        app.handle(code(KeyCode::Enter));

        app.remove("second");

        assert_eq!(active_id(&app), Some("first"));
    }

    /// An app with one session that has an intro, its overlay open, after
    /// a draw that showed `rows` of its `lines`.
    fn intro_open(rows: usize, lines: usize) -> App {
        let mut app = App::default();
        let session: Session = serde_json::from_str(
            r#"{"asqr": 2, "intro": "A long intro.", "questions": [{"id": "q", "text": "?", "kind": "single",
                "options": [{"id": "a", "label": "A"}]}]}"#,
        )
        .expect("parses");
        app.add(SessionState::new("intro", session, None));
        assert_eq!(app.handle(key('i')), AppEffect::None);
        app.set_intro_page(Extent {
            shown: rows,
            total: lines,
        });
        app
    }

    fn ctrl(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
    }

    #[test]
    fn i_opens_the_intro_at_its_start() {
        let app = intro_open(10, 40);
        assert_eq!(app.intro_scroll(), Some(0));
    }

    #[test]
    fn the_intro_scrolls_by_line_and_page_within_its_ends() {
        let mut app = intro_open(10, 40);
        let mut scrolled = |event: KeyEvent| {
            assert_eq!(app.handle(event), AppEffect::None);
            app.intro_scroll().expect("still open")
        };

        assert_eq!(scrolled(key('j')), 1);
        assert_eq!(scrolled(code(KeyCode::Down)), 2);
        assert_eq!(scrolled(key('k')), 1);
        assert_eq!(scrolled(code(KeyCode::Up)), 0);
        assert_eq!(scrolled(key('k')), 0, "stops at the start");
        // A page of 10 lines moves 8, keeping 2 of them in view.
        assert_eq!(scrolled(code(KeyCode::PageDown)), 8);
        assert_eq!(scrolled(code(KeyCode::PageDown)), 16);
        assert_eq!(scrolled(code(KeyCode::PageDown)), 24);
        assert_eq!(
            scrolled(code(KeyCode::PageDown)),
            30,
            "the last page ends with the last line"
        );
        assert_eq!(scrolled(key('j')), 30, "stops at the end");
        assert_eq!(scrolled(code(KeyCode::PageUp)), 22);
        assert_eq!(scrolled(key('g')), 0);
        assert_eq!(scrolled(key('G')), 30);
        assert_eq!(scrolled(code(KeyCode::Home)), 0);
        assert_eq!(scrolled(code(KeyCode::End)), 30);
    }

    #[test]
    fn ctrl_u_and_ctrl_d_scroll_the_intro_by_half_its_height() {
        let mut app = intro_open(10, 40);
        let tops: Vec<usize> = [ctrl('d'), ctrl('d'), ctrl('u')]
            .into_iter()
            .map(|event| {
                assert_eq!(app.handle(event), AppEffect::None);
                app.intro_scroll().expect("still open")
            })
            .collect();
        assert_eq!(tops, [5, 10, 5]);
    }

    #[test]
    fn an_intro_that_fits_does_not_scroll() {
        let mut app = intro_open(10, 4);
        for event in [key('j'), key('G'), code(KeyCode::PageDown)] {
            app.handle(event);
            assert_eq!(app.intro_scroll(), Some(0));
        }
    }

    #[test]
    fn esc_q_and_i_close_the_intro_and_other_keys_do_nothing() {
        for close in [code(KeyCode::Esc), key('q'), key('i')] {
            let mut app = intro_open(10, 40);
            assert_eq!(
                app.handle(close),
                AppEffect::None,
                "{close:?} does not quit"
            );
            assert_eq!(app.intro_scroll(), None, "{close:?} closes it");
        }

        let mut app = intro_open(10, 40);
        for ignored in [
            key('1'),
            key('L'),
            code(KeyCode::Enter),
            key('?'),
            ctrl('j'),
        ] {
            assert_eq!(app.handle(ignored), AppEffect::None);
            assert_eq!(app.intro_scroll(), Some(0), "{ignored:?} is ignored");
        }
        assert_eq!(
            app.active().expect("active").answers()[0].selected,
            Vec::<String>::new(),
            "nothing reached the question"
        );
        assert_eq!(app.handle(ctrl('c')), AppEffect::Quit, "ctrl-c still quits");
    }

    #[test]
    fn ctrl_g_does_nothing_over_the_intro_or_the_session_list() {
        let mut intro = intro_open(10, 40);
        assert_eq!(intro.handle(ctrl('g')), AppEffect::None);
        assert_eq!(intro.intro_scroll(), Some(0), "the intro stays open");

        let mut listing = app(&["first", "second"]);
        listing.handle(key('L'));
        assert_eq!(listing.handle(ctrl('g')), AppEffect::None);
        assert_eq!(listing.list_cursor(), Some(0), "the list stays open");
    }

    #[test]
    fn the_edited_text_goes_into_the_active_session_and_saves_its_draft() {
        let text: Session = serde_json::from_str(
            r#"{"asqr": 2, "questions": [{"id": "q", "text": "?", "kind": "text"}]}"#,
        )
        .expect("parses");
        let mut app = App::default();
        assert_eq!(app.edited("lost"), AppEffect::None, "no session");
        app.add(SessionState::new("text", text, None));

        let AppEffect::Edit(request) = app.handle(ctrl('g')) else {
            panic!("ctrl-g asks for the editor");
        };
        assert_eq!(request.text, "");
        let AppEffect::SaveDraft(draft) = app.edited("typed elsewhere") else {
            panic!("the edited text saves the draft");
        };
        assert_eq!(draft.answers[0].custom.as_deref(), Some("typed elsewhere"));
    }

    #[test]
    fn the_intro_closes_when_its_session_leaves() {
        let mut app = intro_open(10, 40);
        app.remove("intro");
        assert_eq!(app.intro_scroll(), None);
    }

    #[test]
    fn the_intro_closes_when_a_replaced_file_drops_it() {
        let mut app = intro_open(10, 40);

        app.add(SessionState::new("intro", session("q"), None));

        assert_eq!(app.intro_scroll(), None);
        assert_eq!(
            app.handle(key('1')),
            AppEffect::SaveDraft(app.active().expect("active").to_draft()),
            "keys reach the question again"
        );
    }

    #[test]
    fn a_replaced_intro_scrolls_from_within_its_new_length() {
        let mut app = intro_open(10, 40);
        app.handle(key('G'));
        assert_eq!(app.intro_scroll(), Some(30));
        let shorter: Session = serde_json::from_str(
            r#"{"asqr": 2, "intro": "Short now.", "questions": [{"id": "q", "text": "?", "kind": "single",
                "options": [{"id": "a", "label": "A"}]}]}"#,
        )
        .expect("parses");

        app.add(SessionState::new("intro", shorter, None));
        // The draw clamps the overlay to what the new intro has, and keys
        // move from there.
        app.set_intro_page(Extent {
            shown: 10,
            total: 4,
        });
        app.handle(key('k'));

        assert_eq!(app.intro_scroll(), Some(0));
    }

    #[test]
    fn removing_sessions_keeps_the_list_cursor_on_one_and_closes_an_empty_list() {
        let mut app = app(&["first", "second", "third"]);
        app.handle(key('L'));
        app.handle(key('j'));
        app.handle(key('j'));

        app.remove("third");
        assert_eq!(app.list_cursor(), Some(1));
        app.handle(code(KeyCode::Enter));
        assert_eq!(active_id(&app), Some("second"));

        app.handle(key('L'));
        app.remove("first");
        assert_eq!(app.list_cursor(), Some(0));
        app.remove("second");
        assert_eq!(app.list_cursor(), None, "nothing left to list");
        assert_eq!(app.handle(key('q')), AppEffect::Quit);
    }

    #[test]
    fn the_pane_scrolls_as_far_as_the_last_draw_showed() {
        let mut app = App::default();
        app.set_pane_page(None);
        let with_text: Session = serde_json::from_str(
            r#"{"asqr": 2, "questions": [{"id": "q", "text": "?", "kind": "single",
                "context": [{"type": "code", "content": "long"}], "options": [{"id": "a", "label": "A"}]}]}"#,
        )
        .expect("parses");
        app.add(SessionState::new("text", with_text, None));
        let page = Page {
            rows: Extent {
                shown: 10,
                total: 15,
            },
            columns: Extent::default(),
        };

        app.set_pane_page(Some(PanePage::shown(page)));
        app.handle(code(KeyCode::PageDown));

        let state = app.active().expect("active");
        assert_eq!(state.pane_offset().top, 5, "the last line is at the bottom");
    }

    #[test]
    fn a_paste_reaches_the_field_but_not_the_intro_or_the_list() {
        assert_eq!(App::default().paste("x"), AppEffect::None, "no session");

        let mut app = App::default();
        let text: Session = serde_json::from_str(
            r#"{"asqr": 2, "intro": "Hello.", "questions": [{"id": "q", "text": "?", "kind": "text"}]}"#,
        )
        .expect("parses");
        app.add(SessionState::new("text", text, None));

        let AppEffect::SaveDraft(draft) = app.paste("ab") else {
            panic!("a paste into the answer saves the draft");
        };
        assert_eq!(draft.answers[0].custom.as_deref(), Some("ab"));

        app.handle(code(KeyCode::Esc));
        app.handle(key('i'));
        assert_eq!(app.paste("c"), AppEffect::None, "the intro has the keys");
        assert_eq!(app.intro_scroll(), Some(0), "and stays open");
        let message = |app: &App| app.active().and_then(SessionState::message).cloned();
        assert_eq!(message(&app), None, "silently");
        app.handle(code(KeyCode::Esc));
        app.handle(key('L'));
        assert_eq!(app.paste("c"), AppEffect::None, "the list has the keys");
        assert_eq!(app.list_cursor(), Some(0), "and stays open");
        assert_eq!(message(&app), None, "silently");
        app.handle(code(KeyCode::Esc));

        app.handle(code(KeyCode::Down));
        assert!(matches!(app.paste("c"), AppEffect::SaveDraft(_)));
        let answers = app.active().expect("active").answers();
        assert_eq!(answers[0].custom.as_deref(), Some("abc"));
    }

    #[test]
    fn a_notice_naming_a_session_keeps_where_the_name_stands() {
        let notice = Notice::naming(Tone::Info, "✗ rejected \"", "Release 0.2.0", "\"");

        assert_eq!(notice.text, "✗ rejected \"Release 0.2.0\"");
        let name = notice.name.clone().expect("a name");
        assert_eq!(&notice.text[name], "Release 0.2.0");
    }

    #[test]
    fn a_notice_lasts_until_the_next_key() {
        let mut app = app(&["one"]);

        let text = "batch-01 collided with an unread result and was archived";
        app.notice(Tone::Warning, text);
        assert_eq!(
            app.current_notice(),
            Some(&Notice {
                tone: Tone::Warning,
                text: text.to_owned(),
                name: None,
                other: None,
                gives_way: GivesWay::Name,
            })
        );

        app.handle(key('j'));
        assert_eq!(app.current_notice(), None);
    }

    // -----------------------------------------------------------------
    // Which overlay shows
    // -----------------------------------------------------------------

    /// One session with an intro and an image entry, with the help, the
    /// session list and the intro open as the flags say. Keys open at most
    /// one of them, since each takes the key that would open another, so
    /// the tests set the fields to pin which one shows when several are set.
    fn overlays(help: bool, list: bool, intro: bool) -> App {
        let session: Session = serde_json::from_str(
            r#"{"asqr": 2, "intro": "Read this first.", "questions": [{"id": "q", "text": "?",
                "kind": "single", "context": [{"type": "image", "path": "/nowhere/cat.png"}],
                "options": [{"id": "a", "label": "A"}]}]}"#,
        )
        .expect("parses");
        let mut state = SessionState::new("over", session, None);
        if help {
            state.handle(key('?'));
            assert!(state.help(), "? opens the help");
        }
        let mut app = App::default();
        app.add(state);
        app.list = list.then_some(0);
        app.intro = intro.then_some(0);
        app
    }

    /// The rows of `app` drawn at 80×24 with `view`, which remembers the
    /// draw for [`View::must_clear`].
    fn drawn(app: &App, view: &mut View) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("test terminal");
        terminal
            .draw(|frame| {
                draw(frame, app, view);
            })
            .expect("draws");
        let buf = terminal.backend().buffer();
        (0..buf.area.height)
            .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect())
            .collect()
    }

    /// Draws `app` at 80×24 with `view` and hands the app whether the
    /// frame showed the dialog of an invalid session, as the run loop does.
    fn drawn_and_handed_on(app: &mut App, view: &mut View) {
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("test terminal");
        let mut shown = false;
        terminal
            .draw(|frame| shown = draw(frame, app, view).invalid_dialog)
            .expect("draws");
        app.set_dialog_shown(shown);
    }

    /// A view under the Sixel protocol, whose image cells a closed overlay
    /// leaves to be cleared.
    fn view() -> View<'static> {
        let sixel = Graphics {
            protocol: Protocol::Sixel,
            ..Graphics::HALF_BLOCKS
        };
        View::for_tests("default", PaneLayout::Auto, Images::new(sixel))
    }

    /// Whether the screen must be cleared once every overlay of `app` is
    /// closed, after a draw with them open over its image.
    fn clears_after_closing(mut app: App) -> bool {
        let mut view = view();
        drawn(&app, &mut view);
        assert!(!view.must_clear(&app), "nothing to clear while it is open");
        app.intro = None;
        app.list = None;
        if app.sessions[0].help() {
            app.sessions[0].handle(key('x'));
        }
        view.must_clear(&app)
    }

    #[test]
    fn the_intro_wins_over_the_other_overlays_as_it_takes_the_keys_first() {
        for (help, list) in [(true, false), (false, true), (true, true)] {
            let app = overlays(help, list, true);
            assert_eq!(app.overlay(), Some(Overlay::Intro(0)));
            let screen = drawn(&app, &mut view());

            assert!(
                screen[23].contains(" esc/q/i  close"),
                "help {help}, list {list}: the key bar is the intro's: {}",
                screen[23]
            );
            assert!(
                !screen
                    .iter()
                    .any(|row| row.contains(" Keys ") || row.contains(" Waiting sessions ")),
                "help {help}, list {list}: only the intro shows: {screen:#?}"
            );
            assert!(clears_after_closing(app));
        }
    }

    #[test]
    fn the_session_list_wins_over_the_help() {
        let app = overlays(true, true, false);
        assert_eq!(app.overlay(), Some(Overlay::SessionList(0)));
        let screen = drawn(&app, &mut view());

        let list_only = drawn(&overlays(false, true, false), &mut view());
        assert!(
            screen.iter().any(|row| row.contains(" Waiting sessions ")),
            "{screen:#?}"
        );
        assert_eq!(screen[23], list_only[23], "the key bar is the list's");
        assert_eq!(screen, list_only, "and the help does not show");
        assert!(clears_after_closing(app));
    }

    #[test]
    fn each_overlay_shows_alone_and_none_without_a_flag() {
        for (help, list, intro, title, overlay) in [
            (true, false, false, " Keys ", Overlay::Help),
            (
                false,
                true,
                false,
                " Waiting sessions ",
                Overlay::SessionList(0),
            ),
            (false, false, true, " Intro ", Overlay::Intro(0)),
        ] {
            let app = overlays(help, list, intro);
            assert_eq!(app.overlay(), Some(overlay));
            let screen = drawn(&app, &mut view());

            assert!(
                screen.iter().any(|row| row.contains(title)),
                "{title}: {screen:#?}"
            );
            assert!(clears_after_closing(app), "{title}");
        }

        let mut view = view();
        let app = overlays(false, false, false);
        assert_eq!(app.overlay(), None);
        drawn(&app, &mut view);
        assert!(!view.must_clear(&app), "no overlay, nothing to clear");
    }

    #[test]
    fn an_intro_flag_without_an_intro_shows_no_overlay() {
        let mut app = overlays(true, false, false);
        let mut view = view();
        drawn(&app, &mut view);
        app.sessions[0].handle(key('x'));
        app.add(SessionState::new("over", session("q"), None));
        app.intro = Some(0);

        assert_eq!(app.overlay(), None);
        assert!(view.must_clear(&app), "the help over the image is gone");
        let screen = drawn(&app, &mut view);
        assert!(!screen.iter().any(|row| row.contains(" Intro ")));
    }

    // -----------------------------------------------------------------
    // The queue switcher
    // -----------------------------------------------------------------

    /// `asqr-todos` watched, `default` free, nothing taken, outside tmux.
    fn choice() -> QueueChoice {
        let root = std::path::Path::new("/data/asqr");
        let row = |name: &str, watched| crate::tui::QueueRow {
            location: QueueLocation::named(root, name),
            label: name.to_owned(),
            agent_dir: None,
            waiting: 0,
            watched,
            empty: false,
        };
        QueueChoice {
            rows: vec![row("asqr-todos", true), row("default", false)],
            taken: Vec::new(),
            root: Some(root.to_path_buf()),
            place: crate::tui::Place::Outside,
        }
    }

    #[test]
    fn w_asks_for_the_queues_over_a_session_and_over_the_empty_queue() {
        assert_eq!(app(&["one"]).handle(key('w')), AppEffect::OpenQueues);
        assert_eq!(App::default().handle(key('w')), AppEffect::OpenQueues);
    }

    #[test]
    fn the_switcher_shows_also_without_a_session() {
        let mut app = App::default();

        app.open_queues(choice());

        assert_eq!(app.overlay(), Some(Overlay::Queues));
        assert_eq!(app.switcher().map(Switcher::cursor), Some(0));
    }

    #[test]
    fn the_switcher_takes_the_keys_and_closing_it_says_so() {
        let mut app = app(&["one"]);
        app.open_queues(choice());

        assert_eq!(app.handle(key('1')), AppEffect::None, "no option picked");
        assert_eq!(app.handle(code(KeyCode::Esc)), AppEffect::QueuesClosed);
        assert_eq!(app.overlay(), None);
        assert_eq!(
            app.active().expect("active").answers()[0].selected,
            Vec::<String>::new()
        );
    }

    #[test]
    fn enter_in_the_switcher_closes_it_and_asks_for_the_switch() {
        let mut app = App::default();
        app.open_queues(choice());
        app.handle(key('j'));

        assert_eq!(
            app.handle(code(KeyCode::Enter)),
            AppEffect::Switch(QueueLocation::named(
                std::path::Path::new("/data/asqr"),
                "default"
            ))
        );
        assert_eq!(app.switcher(), None);
    }

    #[test]
    fn ctrl_c_quits_from_the_switcher() {
        let mut app = App::default();
        app.open_queues(choice());

        assert_eq!(app.handle(ctrl('c')), AppEffect::Quit);
    }

    #[test]
    fn a_key_the_name_row_refuses_is_a_notice() {
        let mut app = App::default();
        app.open_queues(choice());
        app.handle(key('j'));
        app.handle(key('j'));

        assert_eq!(app.handle(key(' ')), AppEffect::None);

        assert_eq!(
            app.current_notice(),
            Some(&Notice::new(Tone::Warning, crate::tui::REFUSED_NAME))
        );
        assert!(app.switcher().is_some(), "the switcher stays open");
    }

    #[test]
    fn a_name_past_the_longest_queue_name_is_a_notice() {
        let mut app = App::default();
        app.open_queues(choice());
        app.handle(key('j'));
        app.handle(key('j'));
        app.paste(&"a".repeat(crate::format::MAX_SESSION_ID_BYTES - 1));
        assert_eq!(app.paste("bb"), AppEffect::None);
        assert_eq!(
            app.current_notice().map(|notice| notice.text.as_str()),
            Some(crate::tui::TOO_LONG_NAME),
            "a paste"
        );
        app.paste("b");

        assert_eq!(app.handle(key('b')), AppEffect::None);

        assert_eq!(
            app.current_notice(),
            Some(&Notice::new(
                Tone::Warning,
                "a queue name has at most 200 characters"
            ))
        );
    }

    #[test]
    fn a_paste_under_the_switcher_never_reaches_the_session() {
        let text: Session = serde_json::from_str(
            r#"{"asqr": 2, "questions": [{"id": "q", "text": "?", "kind": "text"}]}"#,
        )
        .expect("parses");
        let mut app = App::default();
        app.add(SessionState::new("text", text, None));
        app.open_queues(choice());

        assert_eq!(app.paste("pasted"), AppEffect::None);
        assert_eq!(app.active().expect("active").answers()[0].custom, None);

        app.handle(key('j'));
        app.handle(key('j'));
        assert_eq!(app.paste("my work"), AppEffect::None);
        assert_eq!(
            app.current_notice().map(|notice| notice.text.as_str()),
            Some(crate::tui::REFUSED_NAME)
        );
        app.paste("work");
        assert_eq!(app.switcher().map(Switcher::name), Some("work"));
        assert_eq!(app.active().expect("active").answers()[0].custom, None);
    }

    /// `choice` with a third queue, `old`, which the switcher may hide.
    fn with_old() -> QueueChoice {
        let mut choice = choice();
        let mut old = choice.rows[1].clone();
        old.location = QueueLocation::named(std::path::Path::new("/data/asqr"), "old");
        old.label = "old".into();
        choice.rows.push(old);
        choice
    }

    /// An app with the switcher open over `with_old` and asking whether
    /// to hide `old`.
    fn asking_about_old() -> App {
        let mut app = App::default();
        app.open_queues(with_old());
        app.handle(key('j'));
        app.handle(key('j'));
        assert_eq!(app.handle(code(KeyCode::Backspace)), AppEffect::None);
        assert!(app.switcher().and_then(Switcher::confirming).is_some());
        app
    }

    #[test]
    fn y_asks_for_the_hiding_and_the_switcher_stays_open() {
        let mut app = asking_about_old();

        assert_eq!(
            app.handle(key('y')),
            AppEffect::HideQueue(QueueLocation::named(
                std::path::Path::new("/data/asqr"),
                "old"
            ))
        );
        assert!(app.switcher().is_some());
    }

    #[test]
    fn y_on_the_question_of_an_empty_queue_deletes_it() {
        let mut app = App::default();
        let mut choice = with_old();
        choice.rows[2].empty = true;
        app.open_queues(choice);
        app.handle(key('j'));
        app.handle(key('j'));
        assert_eq!(app.handle(code(KeyCode::Backspace)), AppEffect::None);

        assert_eq!(
            app.handle(key('y')),
            AppEffect::DeleteEmptyQueue(QueueLocation::named(
                std::path::Path::new("/data/asqr"),
                "old"
            ))
        );
        assert!(app.switcher().is_some());
    }

    #[test]
    fn a_queue_the_switcher_does_not_dismiss_is_a_notice() {
        let mut app = App::default();
        app.open_queues(choice());

        assert_eq!(app.handle(code(KeyCode::Backspace)), AppEffect::None);

        assert_eq!(
            app.current_notice().map(|notice| notice.text.as_str()),
            Some("asqr watches asqr-todos itself; switch to another queue to hide it")
        );
        assert!(app.switcher().is_some(), "the switcher stays open");
    }

    #[test]
    fn after_hiding_the_switcher_shows_the_queues_looked_at_again() {
        let mut app = asking_about_old();
        app.handle(key('y'));

        app.hidden("old", &Ok(crate::queue::Hidden::Now { rejected: vec![] }));
        app.refresh_queues(choice());

        assert_eq!(
            app.current_notice().map(|notice| notice.text.as_str()),
            Some("✔ hid queue old")
        );
        let switcher = app.switcher().expect("still open");
        assert_eq!(switcher.choice().rows.len(), 2);
        assert_eq!(switcher.cursor(), 1, "the row above the hidden one");
    }

    #[test]
    fn an_invalid_session_while_asking_closes_first_and_the_question_stays() {
        let mut app = asking_about_old();
        app.report_invalid(invalid("broken"));
        app.set_dialog_shown(true);

        assert_eq!(app.handle(key('y')), AppEffect::None, "the dialog closes");
        assert!(app.switcher().and_then(Switcher::confirming).is_some());
        assert!(matches!(app.handle(key('y')), AppEffect::HideQueue(_)));
    }

    // -----------------------------------------------------------------
    // The dialog of an invalid session
    // -----------------------------------------------------------------

    fn invalid(id: &str) -> Invalid {
        Invalid {
            id: id.to_owned(),
            errors: vec![format!("questions[0].id: duplicate id in {id}")],
        }
    }

    /// `key` on the dialog in front, after a frame showed it, as the run
    /// loop hands on before every key.
    fn press_on_dialog(app: &mut App, key: KeyEvent) -> AppEffect {
        app.set_dialog_shown(true);
        app.handle(key)
    }

    #[test]
    fn an_invalid_session_closes_on_the_next_key_which_does_nothing_else() {
        let mut app = app(&["one"]);
        app.report_invalid(invalid("broken"));
        assert_eq!(app.invalid_shown(), Some(&invalid("broken")));

        assert_eq!(
            press_on_dialog(&mut app, key('q')),
            AppEffect::None,
            "q only closes it"
        );
        assert_eq!(app.invalid_shown(), None);
        assert_eq!(active_id(&app), Some("one"));
        assert_eq!(app.handle(key('q')), AppEffect::Quit);
    }

    #[test]
    fn ctrl_c_and_esc_close_the_dialog_like_any_key() {
        let mut app = app(&["one"]);
        for close in [
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
            code(KeyCode::Esc),
            code(KeyCode::Enter),
        ] {
            app.report_invalid(invalid("broken"));
            assert_eq!(
                press_on_dialog(&mut app, close),
                AppEffect::None,
                "{close:?}"
            );
            assert_eq!(app.invalid_shown(), None, "{close:?}");
        }
        assert_eq!(
            app.active().expect("active").answers()[0].selected,
            Vec::<String>::new(),
            "enter picked nothing"
        );
    }

    #[test]
    fn a_paste_closes_the_dialog_and_goes_nowhere() {
        let session: Session = serde_json::from_str(
            r#"{"asqr": 2, "questions": [{"id": "q", "text": "?", "kind": "text"}]}"#,
        )
        .expect("parses");
        let mut app = App::default();
        app.add(SessionState::new("typed", session, None));
        app.report_invalid(invalid("broken"));

        app.set_dialog_shown(true);
        assert_eq!(app.paste("pasted"), AppEffect::None);

        assert_eq!(app.invalid_shown(), None);
        assert_eq!(app.active().expect("active").answers()[0].custom, None);
    }

    #[test]
    fn invalid_sessions_show_one_after_another() {
        let mut app = app(&["one"]);
        app.report_invalid(invalid("first"));
        app.report_invalid(invalid("second"));

        assert_eq!(app.invalid_shown(), Some(&invalid("first")));
        press_on_dialog(&mut app, key('x'));
        assert_eq!(app.invalid_shown(), Some(&invalid("second")));
        press_on_dialog(&mut app, key('x'));
        assert_eq!(app.invalid_shown(), None);
    }

    #[test]
    fn the_dialog_shows_over_the_empty_queue() {
        let mut app = App::default();
        app.report_invalid(invalid("broken"));

        assert_eq!(press_on_dialog(&mut app, key('q')), AppEffect::None);
        assert_eq!(app.handle(key('q')), AppEffect::Quit);
    }

    /// Before the first frame, no dialog has shown, so `ctrl-c` quits and
    /// the dialog waits for the frame that never comes.
    #[test]
    fn a_dialog_no_frame_showed_takes_no_key() {
        let mut app = App::default();
        app.report_invalid(invalid("broken"));

        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(app.handle(ctrl_c), AppEffect::Quit);
        assert_eq!(app.invalid_shown(), Some(&invalid("broken")));
    }

    /// A frame too small for the dialog shows the message that says so;
    /// the person sees the session's keys at work, not the dialog.
    #[test]
    fn a_dialog_a_small_frame_hid_lets_the_key_act() {
        let mut app = app(&["one"]);
        app.report_invalid(invalid("broken"));
        app.set_dialog_shown(true);
        app.set_dialog_shown(false);

        assert_eq!(app.handle(key('L')), AppEffect::None);

        assert_eq!(app.list_cursor(), Some(0), "L opened the session list");
        assert_eq!(app.invalid_shown(), Some(&invalid("broken")));
    }

    #[test]
    fn a_paste_under_a_dialog_no_frame_showed_reaches_the_field() {
        let session: Session = serde_json::from_str(
            r#"{"asqr": 2, "questions": [{"id": "q", "text": "?", "kind": "text"}]}"#,
        )
        .expect("parses");
        let mut app = App::default();
        app.add(SessionState::new("typed", session, None));
        app.report_invalid(invalid("broken"));

        assert!(matches!(app.paste("pasted"), AppEffect::SaveDraft(_)));
        assert_eq!(app.invalid_shown(), Some(&invalid("broken")));
    }

    #[test]
    fn the_screen_is_cleared_after_a_dialog_over_a_sixel_image() {
        let mut app = overlays(false, false, false);
        app.report_invalid(invalid("broken"));
        let mut view = view();
        drawn_and_handed_on(&mut app, &mut view);
        assert!(!view.must_clear(&app), "nothing to clear while it is open");

        app.handle(key('x'));

        assert!(view.must_clear(&app));
    }

    #[test]
    fn an_empty_queue_shows_no_overlay() {
        let app = App {
            list: Some(0),
            intro: Some(0),
            ..App::default()
        };

        assert_eq!(app.overlay(), None);
        let screen = drawn(&app, &mut view());

        assert!(
            !screen
                .iter()
                .any(|row| row.contains(" Waiting sessions ") || row.contains(" Intro ")),
            "{screen:#?}"
        );
    }
}
