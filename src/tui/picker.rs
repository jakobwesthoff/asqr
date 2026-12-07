// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The start picker (spec section 7.1, ADR 86): outside tmux, with no
//! queue chosen and several to choose from, asqr shows the queue
//! switcher's list before it takes a lock, and watches the queue picked.

use std::sync::mpsc::Receiver;

use anyhow::Context;
use ratatui::Terminal;
use ratatui::backend::Backend;
use ratatui::crossterm::event::KeyEventKind;

use super::render::draw_picker;
use super::{
    Event, Notice, QueueChoice, REFUSED_NAME, Switcher, SwitcherKey, TOO_LONG_NAME, Tone,
    not_removed_notice,
};
use crate::queue::QueueLocation;

/// Shows `picker` until the person picks a queue that `take` takes, and
/// gives what `take` made of it, or `None` once the person quits. A queue
/// `take` refuses, with the notice it gives, leaves the picker open with
/// the notice in its status line. A queue the person confirms the removal
/// of goes to `remove`, which says what came of it and gives the queues
/// looked at again (spec section 5.11). A queue that held nothing and that
/// the person confirms the deletion of goes to `delete` the same way
/// (ADR 114). `version` is asqr's name and version,
/// which the key bar names. The picker draws without colours when
/// `no_color` is set.
///
/// The picker reads `events`, the run loop's channel, so a signal that
/// quits asqr quits the picker too.
#[allow(clippy::too_many_arguments)]
pub fn pick_queue<B: Backend, T>(
    terminal: &mut Terminal<B>,
    mut picker: Switcher,
    events: &Receiver<Event>,
    version: &str,
    no_color: bool,
    mut take: impl FnMut(&QueueLocation) -> Result<T, Notice>,
    mut remove: impl FnMut(&QueueLocation) -> (Notice, QueueChoice),
    mut delete: impl FnMut(&QueueLocation) -> (Notice, QueueChoice),
) -> anyhow::Result<Option<T>>
where
    B::Error: Send + Sync + 'static,
{
    let mut notice: Option<Notice> = None;
    loop {
        terminal
            .draw(|frame| draw_picker(frame, &picker, notice.as_ref(), version, no_color))
            .context("drawing the screen")?;
        let Ok(event) = events.recv() else {
            return Ok(None);
        };
        let answer = match event {
            Event::Key(key) if key.kind == KeyEventKind::Press => picker.handle(key),
            Event::Paste(text) => picker.paste(&text),
            Event::Quit => return Ok(None),
            Event::InputEnded(reason) => {
                return Err(anyhow::Error::msg(reason)).context("reading the terminal's input");
            }
            // A resize only draws again; nothing else concerns the picker.
            _ => continue,
        };
        // A notice lasts until the next key or paste, as in the run loop.
        notice = None;
        match answer {
            SwitcherKey::Stay | SwitcherKey::Close => {}
            SwitcherKey::CannotRemove(why) => notice = Some(not_removed_notice(&why)),
            SwitcherKey::Remove(target) => {
                let (said, choice) = remove(&target);
                picker.refresh(choice);
                notice = Some(said);
            }
            SwitcherKey::Delete(target) => {
                let (said, choice) = delete(&target);
                picker.refresh(choice);
                notice = Some(said);
            }
            SwitcherKey::Quit => return Ok(None),
            SwitcherKey::Refused => notice = Some(Notice::new(Tone::Warning, REFUSED_NAME)),
            SwitcherKey::TooLong => notice = Some(Notice::new(Tone::Warning, TOO_LONG_NAME)),
            SwitcherKey::Switch(target) => match take(&target) {
                Ok(taken) => return Ok(Some(taken)),
                Err(refusal) => notice = Some(refusal),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::mpsc;

    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::*;
    use crate::tui::{Place, QueueChoice, QueueRow};

    fn row(name: &str) -> QueueRow {
        QueueRow {
            location: QueueLocation::named(Path::new("/data/asqr"), name),
            label: name.to_owned(),
            agent_dir: None,
            waiting: 0,
            watched: false,
            empty: false,
        }
    }

    fn choice(names: &[&str]) -> QueueChoice {
        choice_with(names, &[])
    }

    /// The queues `names`, those of them in `empty` holding nothing.
    fn choice_with(names: &[&str], empty: &[&str]) -> QueueChoice {
        QueueChoice {
            rows: names
                .iter()
                .map(|name| QueueRow {
                    empty: empty.contains(name),
                    ..row(name)
                })
                .collect(),
            taken: Vec::new(),
            root: Some(PathBuf::from("/data/asqr")),
            place: Place::Outside,
        }
    }

    fn picker() -> Switcher {
        Switcher::picker(choice(&["asqr-todos", "default"]))
    }

    fn key(code: KeyCode) -> Event {
        Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    /// The picker over `events`, with `take` taking every queue but the
    /// ones `refused` names; what it gave and the screen it left.
    fn run_picker(
        events: Vec<Event>,
        refused: &[&str],
    ) -> (anyhow::Result<Option<String>>, Vec<String>, String) {
        let (sender, receiver) = mpsc::channel();
        for event in events {
            sender.send(event).expect("sent");
        }
        drop(sender);
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("test terminal");
        let mut asked = Vec::new();
        let picked = pick_queue(
            &mut terminal,
            picker(),
            &receiver,
            "asqr 0.0.0",
            false,
            |target| {
                let name = target.name().expect("named").to_owned();
                asked.push(name.clone());
                if refused.contains(&name.as_str()) {
                    Err(Notice::naming_queue(
                        Tone::Error,
                        "another asqr is watching queue ",
                        &name,
                        "",
                    ))
                } else {
                    Ok(name)
                }
            },
            |target| panic!("these tests remove no queue, not {target:?}"),
            |target| panic!("these tests delete no queue, not {target:?}"),
        );
        let screen = terminal.backend().to_string();
        (picked, asked, screen)
    }

    /// The picker over `events`, with `remove` taking every queue out of
    /// the list; the queues removed and the screen it left.
    fn run_removing(events: Vec<Event>) -> (Vec<String>, String) {
        let (removed, deleted, screen) = run_with(events, &[]);
        assert_eq!(deleted, Vec::<String>::new(), "these tests delete no queue");
        (removed, screen)
    }

    /// The picker over `events`, where the queues in `empty` hold nothing,
    /// with `remove` taking a queue out of the list and `delete` deleting
    /// it; the queues removed, the queues deleted and the screen it left.
    fn run_with(events: Vec<Event>, empty: &[&str]) -> (Vec<String>, Vec<String>, String) {
        let (sender, receiver) = mpsc::channel();
        for event in events {
            sender.send(event).expect("sent");
        }
        drop(sender);
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("test terminal");
        let mut removed = Vec::new();
        let mut deleted = Vec::new();
        let left = std::cell::RefCell::new(vec!["asqr-todos", "default", "work"]);
        let looked = |left: &[&str]| choice_with(left, empty);
        let first = looked(&left.borrow());
        pick_queue(
            &mut terminal,
            Switcher::picker(first),
            &receiver,
            "asqr 0.0.0",
            false,
            |_| Ok(()),
            |target| {
                let name = target.name().expect("named").to_owned();
                left.borrow_mut().retain(|listed| *listed != name);
                removed.push(name.clone());
                (
                    Notice::naming_queue(Tone::Success, "✔ removed queue ", &name, ""),
                    looked(&left.borrow()),
                )
            },
            |target| {
                let name = target.name().expect("named").to_owned();
                left.borrow_mut().retain(|listed| *listed != name);
                deleted.push(name.clone());
                (
                    Notice::naming_queue(Tone::Success, "✔ deleted queue ", &name, ""),
                    looked(&left.borrow()),
                )
            },
        )
        .expect("runs");
        (removed, deleted, terminal.backend().to_string())
    }

    #[test]
    fn backspace_and_y_remove_a_queue_and_the_picker_shows_what_is_left() {
        let (removed, screen) = run_removing(vec![
            key(KeyCode::Down),
            key(KeyCode::Backspace),
            key(KeyCode::Char('y')),
        ]);

        assert_eq!(removed, ["work"]);
        assert!(screen.contains("✔ removed queue work"), "{screen}");
        assert!(!screen.contains("  work"), "{screen}");
        assert!(
            screen.contains("❯ default"),
            "the cursor on the row above: {screen}"
        );
    }

    #[test]
    fn backspace_and_y_delete_an_empty_queue_in_the_picker() {
        let (removed, deleted, screen) = run_with(
            vec![
                key(KeyCode::Down),
                key(KeyCode::Backspace),
                key(KeyCode::Char('y')),
            ],
            &["work"],
        );

        assert_eq!(deleted, ["work"]);
        assert_eq!(removed, Vec::<String>::new());
        assert!(screen.contains("✔ deleted queue work"), "{screen}");
        assert!(!screen.contains("  work"), "{screen}");
    }

    #[test]
    fn the_picker_asks_before_it_removes() {
        let (removed, screen) = run_removing(vec![key(KeyCode::Up), key(KeyCode::Backspace)]);

        assert_eq!(removed, Vec::<String>::new());
        assert!(
            screen.contains("! remove queue asqr-todos from the lists? Its history stays."),
            "{screen}"
        );
        assert!(screen.contains("enter/y  remove"), "{screen}");
    }

    #[test]
    fn the_picker_does_not_remove_the_default_queue() {
        let (removed, screen) = run_removing(vec![key(KeyCode::Backspace)]);

        assert_eq!(removed, Vec::<String>::new());
        assert!(
            screen.contains("! the default queue cannot be removed"),
            "{screen}"
        );
    }

    #[test]
    fn enter_watches_the_queue_under_the_cursor() {
        let (picked, _, _) = run_picker(vec![key(KeyCode::Up), key(KeyCode::Enter)], &[]);

        assert_eq!(picked.expect("picks").as_deref(), Some("asqr-todos"));
    }

    #[test]
    fn a_queue_taken_meanwhile_leaves_the_picker_open_with_a_notice() {
        let (picked, asked, screen) = run_picker(vec![key(KeyCode::Enter)], &["default"]);

        assert_eq!(picked.expect("ends"), None, "the events ran out");
        assert_eq!(asked, ["default"]);
        assert!(
            screen.contains("✗ another asqr is watching queue default"),
            "{screen}"
        );
    }

    #[test]
    fn a_queue_taken_meanwhile_can_be_left_for_another() {
        let (picked, asked, _) = run_picker(
            vec![key(KeyCode::Enter), key(KeyCode::Up), key(KeyCode::Enter)],
            &["default"],
        );

        assert_eq!(picked.expect("picks").as_deref(), Some("asqr-todos"));
        assert_eq!(asked, ["default", "asqr-todos"]);
    }

    #[test]
    fn q_and_a_quit_signal_end_the_picker() {
        let (picked, asked, _) = run_picker(vec![key(KeyCode::Char('q'))], &[]);
        assert_eq!((picked.expect("ends"), asked.len()), (None, 0));

        let (picked, _, _) = run_picker(vec![Event::Quit, key(KeyCode::Enter)], &[]);
        assert_eq!(picked.expect("ends"), None);
    }

    #[test]
    fn a_refused_key_and_a_refused_paste_are_notices() {
        let (_, _, screen) = run_picker(
            vec![
                key(KeyCode::Down),
                key(KeyCode::Down),
                key(KeyCode::Char(' ')),
            ],
            &[],
        );
        assert!(screen.contains(&format!("! {REFUSED_NAME}")), "{screen}");

        let (_, _, screen) =
            run_picker(vec![key(KeyCode::Down), Event::Paste("a".repeat(201))], &[]);
        assert!(screen.contains(&format!("! {TOO_LONG_NAME}")), "{screen}");
    }

    #[test]
    fn the_end_of_the_input_is_an_error() {
        let (picked, _, _) =
            run_picker(vec![Event::InputEnded("the terminal is gone".into())], &[]);

        assert!(picked.is_err());
    }

    #[test]
    fn released_keys_and_other_events_do_nothing() {
        let release = Event::Key(KeyEvent::new_with_kind(
            KeyCode::Enter,
            KeyModifiers::NONE,
            KeyEventKind::Release,
        ));
        let (picked, asked, screen) = run_picker(
            vec![
                release,
                Event::Resize,
                Event::KeepAlive,
                Event::Loaded,
                Event::QueuesTick,
            ],
            &[],
        );

        assert_eq!((picked.expect("ends"), asked.len()), (None, 0));
        assert!(screen.contains("╭ Queues "), "{screen}");
    }
}
