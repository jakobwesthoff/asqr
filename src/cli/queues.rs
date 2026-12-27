// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `asqr queues` (spec section 6.5): the named queues in use, or those
//! taken out of the lists, what each holds and which asqr watches it, with
//! the tmux session that asqr runs in. `asqr queues hide` takes a queue
//! out of the lists (spec section 5.11).

use std::path::Path;
use std::time::SystemTime;

use serde_json::json;

use super::Exit;
use crate::format::{is_valid_session_id, queue_argument};
use crate::keep::apply::record_without_copies;
use crate::pairing::{self, Tmux};
use crate::queue::{
    DeleteQueueError, Deletion, EmptyQueues, Ended, Hidden, HideError, LocationError,
    QueueContents, QueueLocation, QueueSummary, Rejection, bundled_results, delete_empty_queues,
    delete_queue, hide_queue, list_queues, sweep_leftovers,
};
use crate::tui::human_size;

/// The results of a queue: the ones in its outbox and the ones in its
/// month bundles. `QueueSummary` counts the outbox alone, as the TUI asks
/// for it every few seconds and must not open a zip each time; this
/// command asks once. A bundle that cannot be read counts as empty.
fn answered_total(summary: &QueueSummary) -> usize {
    let bundled = bundled_results(&summary.location).map_or(0, |(found, _)| found.len());
    summary.answered + bundled
}

/// Lists the queues in use, or with `hidden` the named queues that are
/// not.
pub(super) fn run(root: Option<&Path>, tmux: &dyn Tmux, json: bool, hidden: bool) -> Exit {
    let Some(root) = root else {
        eprintln!("{NO_ROOT}");
        return Exit::Failure;
    };
    let summaries: Vec<QueueSummary> = match list_queues(root) {
        Ok(summaries) => summaries
            .into_iter()
            .filter(|summary| summary.in_use() != hidden)
            .collect(),
        Err(error) => {
            eprintln!("error: cannot read the queues: {error}");
            return Exit::Failure;
        }
    };
    let sessions = pairing::sessions_of_watchers(
        summaries
            .iter()
            .filter_map(|summary| summary.holder.as_ref()),
        tmux,
    );
    let session = |summary: &QueueSummary| -> Option<String> {
        sessions.of(summary.holder.as_ref()?).map(str::to_owned)
    };

    if json {
        let queues: Vec<_> = summaries
            .iter()
            .map(|summary| {
                json!({
                    "queue": summary.name(),
                    "waiting_total": summary.waiting,
                    "answered_total": answered_total(summary),
                    "watched_by": summary.holder.as_ref().map(|holder| &holder.text),
                    "tmux_session": session(summary),
                })
            })
            .collect();
        println!("{}", serde_json::Value::from(queues));
        return Exit::Success;
    }

    let width = summaries
        .iter()
        .map(|summary| summary.name().len())
        .chain(["QUEUE".len()])
        .max()
        .unwrap_or_default();
    println!("{:<width$}  WAITING  ANSWERED  WATCHED BY", "QUEUE");
    for summary in &summaries {
        let watched_by = match (&summary.holder, session(summary)) {
            (None, _) => "nobody".to_owned(),
            (Some(holder), None) => holder.text.clone(),
            (Some(holder), Some(session)) => format!("{}, tmux session {session}", holder.text),
        };
        println!(
            "{:<width$}  {:>7}  {:>8}  {watched_by}",
            summary.name(),
            summary.waiting,
            answered_total(summary)
        );
    }
    Exit::Success
}

const NO_ROOT: &str = "error: no platform data directory found, so there are no named queues";

/// `asqr queues hide <name> [--force]`: takes the queue `name` out of the
/// lists for new work and says what it did (spec section 5.11).
pub(super) fn run_hide(root: Option<&Path>, tmux: &dyn Tmux, name: &str, force: bool) -> Exit {
    if !is_valid_session_id(name) {
        eprintln!(
            "error: {}",
            LocationError::InvalidQueueName(name.to_owned())
        );
        return Exit::Usage;
    }
    let Some(root) = root else {
        eprintln!("{NO_ROOT}");
        return Exit::Failure;
    };
    let location = QueueLocation::named(root, &spelled(root, name));
    let shown = location.name().expect("a named queue").to_owned();
    let outcome = hide_queue(&location, force);
    // The locks are let go of by now, so the files a rejected session showed
    // can be read for its record without holding up the queue.
    let (rejected, said) = match &outcome {
        Ok(Hidden::Now { rejected }) => (rejected.as_slice(), Said::ByTheOutput),
        Err(HideError::Stopped { rejected, .. }) => (rejected.as_slice(), Said::BeforeStopping),
        Err(HideError::Unmarked { rejected, .. }) => (rejected.as_slice(), Said::OneByOne),
        _ => (&[][..], Said::ByTheOutput),
    };
    for rejection in rejected {
        record_without_copies(&location, rejection.archived.clone());
        if let Some(line) = how_it_ended(rejection, said, Action::Hiding) {
            eprintln!("{line}");
        }
    }
    match outcome {
        Ok(Hidden::Already) => {
            println!("queue {shown} is hidden already");
            Exit::Success
        }
        Ok(Hidden::Now { rejected }) => {
            let cancelled = rejected
                .iter()
                .filter(|rejection| rejection.how == Ended::Cancelled)
                .count();
            let and_rejected = match cancelled {
                0 => String::new(),
                1 => " and rejected its 1 waiting session".to_owned(),
                n => format!(" and rejected its {n} waiting sessions"),
            };
            println!("hid queue {shown}{and_rejected}; its finished sessions stay in asqr history");
            Exit::Success
        }
        Err(error) => {
            eprintln!("error: {}", refusal(&error, &shown, root, tmux));
            Exit::Failure
        }
    }
}

/// `asqr queues delete <name> [--force] [--yes]`: deletes the queue `name`
/// with all its history, or only says what it holds (spec section 5.11).
pub(super) fn run_delete(
    root: Option<&Path>,
    tmux: &dyn Tmux,
    name: &str,
    force: bool,
    yes: bool,
) -> Exit {
    if !is_valid_session_id(name) {
        eprintln!(
            "error: {}",
            LocationError::InvalidQueueName(name.to_owned())
        );
        return Exit::Usage;
    }
    let Some(root) = root else {
        eprintln!("{NO_ROOT}");
        return Exit::Failure;
    };
    report_leftovers(root, yes);
    let location = QueueLocation::named(root, &spelled(root, name));
    let shown = location.name().expect("a named queue").to_owned();
    let outcome = delete_queue(&location, force, yes);
    // The locks are let go of by now. Only where the queue stays, because
    // the rejection stopped, are the files a rejected session showed still
    // there to be recorded; otherwise they went with the queue.
    let (rejected, said) = match &outcome {
        Ok(Deletion::Done { rejected, .. }) => (rejected.as_slice(), Said::ByTheOutput),
        Err(DeleteQueueError::Stopped(stopped)) => {
            (stopped.rejected.as_slice(), Said::BeforeStopping)
        }
        Err(
            DeleteQueueError::Partly { rejected, .. }
            | DeleteQueueError::NotRenamed { rejected, .. },
        ) => (rejected.as_slice(), Said::OneByOne),
        _ => (&[][..], Said::ByTheOutput),
    };
    let queue_stays = matches!(
        outcome,
        Err(DeleteQueueError::Stopped(_) | DeleteQueueError::NotRenamed { .. })
    );
    for rejection in rejected {
        if queue_stays {
            record_without_copies(&location, rejection.archived.clone());
        }
        if let Some(line) = how_it_ended(rejection, said, Action::Deleting) {
            eprintln!("{line}");
        }
    }
    match outcome {
        Ok(Deletion::NothingYet) => {
            println!("queue {shown} holds nothing yet; nothing was deleted");
            Exit::Success
        }
        Ok(Deletion::Listed(contents)) => {
            print_listing(&shown, &location, &contents, force);
            Exit::Success
        }
        Ok(Deletion::Done { contents, rejected }) => {
            let cancelled = rejected
                .iter()
                .filter(|rejection| rejection.how == Ended::Cancelled)
                .count();
            let and_rejected = match cancelled {
                0 => String::new(),
                1 => " and rejected its 1 waiting session".to_owned(),
                n => format!(" and rejected its {n} waiting sessions"),
            };
            println!(
                "deleted queue {shown}, {}{and_rejected}",
                human_size(contents.bytes)
            );
            Exit::Success
        }
        Err(error) => {
            eprintln!("error: {}", deletion_refusal(&error, &shown, root, tmux));
            Exit::Failure
        }
    }
}

/// Names what an interrupted deletion left, and with `yes` deletes what is
/// old enough. A failure here never changes the exit code of the command.
fn report_leftovers(root: &Path, yes: bool) {
    let leftovers = match sweep_leftovers(root, yes, SystemTime::now()) {
        Ok(leftovers) => leftovers,
        Err(error) => {
            eprintln!("warning: cannot look for what an interrupted deletion left: {error}");
            return;
        }
    };
    for leftover in leftovers {
        let path = leftover.path.display();
        match leftover.removed {
            Some(Err(error)) => eprintln!(
                "asqr: cannot remove {path}, left over from an interrupted deletion: {error}"
            ),
            Some(Ok(())) => {}
            None if yes => {}
            None => println!(
                "left over from an interrupted deletion: {path}, {}{}",
                human_size(leftover.bytes),
                if leftover.recent {
                    " (still being deleted?)"
                } else {
                    ""
                }
            ),
        }
    }
}

/// `1 session` or `3 sessions`.
fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// What the dry run prints of the queue `shown` at `location`.
fn print_listing(shown: &str, location: &QueueLocation, held: &QueueContents, force: bool) {
    println!(
        "queue {shown}, {}, in {}:",
        human_size(held.bytes),
        location.dir().display()
    );
    let mut printed = false;
    if !held.waiting.is_empty() {
        println!(
            "  {}: {}",
            counted(held.waiting.len(), "waiting session", "waiting sessions"),
            held.waiting.join(", ")
        );
        printed = true;
    }
    if !held.results.is_empty() {
        println!(
            "  {} in the outbox, which an agent may not have fetched yet: {}",
            counted(held.results.len(), "result", "results"),
            held.results.join(", ")
        );
        printed = true;
    }
    let parts: Vec<String> = [
        (held.archive_files, "archive file", "archive files"),
        (held.bundles, "month bundle", "month bundles"),
        (held.kept_files, "kept file", "kept files"),
        (held.drafts, "draft", "drafts"),
        (held.other_files, "other file", "other files"),
    ]
    .into_iter()
    .filter(|(count, ..)| *count > 0)
    .map(|(count, one, many)| counted(count, one, many))
    .collect();
    if !parts.is_empty() {
        println!("  {}", parts.join(", "));
    } else if printed {
        println!("  nothing else");
    } else {
        println!("  nothing in it");
    }
    let argument = queue_argument(shown);
    let waiting = held.waiting.len();
    if waiting > 0 && !force {
        println!(
            "nothing was deleted; {} in it: `asqr queues delete --force --yes {argument}` rejects them and deletes the queue",
            counted(waiting, "session waits", "sessions wait")
        );
    } else if waiting > 0 {
        println!(
            "nothing was deleted; run again with --yes to reject the {} and delete the queue",
            counted(waiting, "waiting session", "waiting sessions")
        );
    } else {
        println!("nothing was deleted; run again with --yes to delete the queue");
    }
}

/// The error line for `error`, a refused deletion of queue `name`.
fn deletion_refusal(error: &DeleteQueueError, name: &str, root: &Path, tmux: &dyn Tmux) -> String {
    match error {
        DeleteQueueError::NotThere => format!("no queue {name} under {}", root.display()),
        DeleteQueueError::Link => {
            format!("queue {name} is a symbolic link; asqr deletes only queue directories")
        }
        // A command names itself in the lock file and lets go of the queue
        // on its own, so there is no asqr to switch or quit.
        DeleteQueueError::Held(holder) if holder.text.contains(", running asqr ") => format!(
            "cannot delete queue {name}: it is busy ({}); try again in a moment",
            holder.text
        ),
        DeleteQueueError::Held(holder) => {
            let sessions = pairing::sessions_of_watchers([holder], tmux);
            let watcher = match sessions.of(holder) {
                Some(session) => format!("{}, tmux session {session}", holder.text),
                None => holder.text.clone(),
            };
            format!(
                "queue {name} is watched by {watcher}; switch that asqr to another queue or quit it first"
            )
        }
        DeleteQueueError::Busy => format!("cannot delete queue {name}: the queue is busy"),
        DeleteQueueError::Waiting(waiting) => {
            let argument = queue_argument(name);
            format!(
                "{} in queue {name}; `asqr queues delete --force --yes {argument}` deletes it anyway and rejects them",
                counted(*waiting, "session waits", "sessions wait")
            )
        }
        DeleteQueueError::Stopped(stopped) => {
            let written = if stopped.result_written {
                "; its rejected result is in the outbox"
            } else {
                ""
            };
            format!(
                "cannot reject session {} of queue {name}: {}{written}; nothing was deleted",
                stopped.id, stopped.error
            )
        }
        DeleteQueueError::Partly {
            left,
            error,
            rejected,
        } => {
            let rejected = if rejected.is_empty() {
                ""
            } else {
                "; its waiting sessions are rejected"
            };
            format!(
                "queue {name} is gone, but {} is left: {error}{rejected}; delete it by hand",
                left.display()
            )
        }
        DeleteQueueError::NotRenamed { error, rejected } if rejected.is_empty() => {
            format!("cannot delete queue {name}: {error}; nothing was deleted")
        }
        DeleteQueueError::NotRenamed { error, .. } => format!(
            "cannot delete queue {name}: {error}; its waiting sessions are rejected, queue {name} stays"
        ),
        DeleteQueueError::Io(error) => {
            format!("cannot delete queue {name}: {error}; nothing was deleted")
        }
    }
}

/// `asqr queues delete --empty [--yes]`: deletes every named queue that
/// nobody watches and that holds nothing, or only lists them (spec section
/// 5.11).
pub(super) fn run_delete_empty(root: Option<&Path>, yes: bool) -> Exit {
    let Some(root) = root else {
        eprintln!("{NO_ROOT}");
        return Exit::Failure;
    };
    report_leftovers(root, yes);
    let EmptyQueues { deleted, failed } = match delete_empty_queues(root, yes) {
        Ok(found) => found,
        Err(error) => {
            eprintln!("error: cannot delete the empty queues: {error}");
            return Exit::Failure;
        }
    };
    if deleted.is_empty() && failed.is_empty() {
        println!("no queue holds nothing");
    } else if yes {
        for queue in &deleted {
            let name = queue.name().expect("a named queue");
            tracing::info!(queue = name, "deleted the empty queue");
            println!("deleted queue {name}");
        }
    } else if !deleted.is_empty() {
        for queue in &deleted {
            println!(
                "would delete queue {}",
                queue.name().expect("a named queue")
            );
        }
        println!("nothing was deleted; run again with --yes to delete these");
    }
    // A queue that failed does not stop the ones after it, and every one is
    // named, so the person sees what is left.
    for (queue, error) in &failed {
        eprintln!(
            "error: cannot delete queue {}: {error}",
            queue.name().expect("a named queue")
        );
    }
    if failed.is_empty() {
        Exit::Success
    } else {
        Exit::Failure
    }
}

/// The queue's name as its directory spells it: on a filesystem that
/// ignores case, `Work` names the directory `work`, and the output says
/// `work`. Only names equal to `name` ignoring ASCII case count, since a
/// symbolic link under another name leads to the same directory and must
/// not stand for it. A name that is itself a link stays as given, so the
/// hiding refuses it: where the filesystem keeps case apart, a link
/// `Work` next to `work` leads to `work` too.
fn spelled(root: &Path, name: &str) -> String {
    let given = QueueLocation::named(root, name);
    if std::fs::symlink_metadata(given.dir()).is_ok_and(|metadata| metadata.is_symlink()) {
        return name.to_owned();
    }
    list_queues(root)
        .unwrap_or_default()
        .into_iter()
        .map(|summary| summary.name().to_owned())
        .find(|listed| {
            listed.eq_ignore_ascii_case(name)
                && given.same_queue(&QueueLocation::named(root, listed))
        })
        .unwrap_or_else(|| name.to_owned())
}

/// What a command that rejects waiting sessions with `--force` does to the
/// queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Hiding,
    Deleting,
}

/// Where the sessions `--force` rejected are named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Said {
    /// The output line counts them.
    ByTheOutput,
    /// The hiding stopped at a later session; each is named before the
    /// error.
    BeforeStopping,
    /// The hiding failed after them; each is named before the error.
    OneByOne,
}

/// The stderr line on what became of a waiting session where the output
/// line does not say it: one ended as recovery ends it, and, where `said`
/// is no output line, one it rejected.
fn how_it_ended(rejection: &Rejection, said: Said, action: Action) -> Option<String> {
    let id = &rejection.id;
    match (rejection.how, said) {
        (Ended::Cancelled, Said::BeforeStopping) => {
            Some(format!("asqr: rejected {id} before stopping"))
        }
        (Ended::Cancelled, Said::OneByOne) => Some(format!("asqr: rejected {id}")),
        (Ended::Cancelled, Said::ByTheOutput) => None,
        (Ended::Completed, _) => Some(format!(
            "asqr: {id} was answered already; its result {}",
            match action {
                Action::Hiding => "stays in the outbox",
                Action::Deleting => "went with the queue",
            }
        )),
        (Ended::ArchivedUnanswered, _) => Some(format!(
            "asqr: {id} waited next to an unread result of an earlier session; {}",
            match action {
                Action::Hiding => "archived without a result",
                Action::Deleting => "both went with the queue",
            }
        )),
    }
}

/// The error line for `error`, a refused hiding of queue `name`.
fn refusal(error: &HideError, name: &str, root: &Path, tmux: &dyn Tmux) -> String {
    match error {
        HideError::Default => "the default queue cannot be hidden".to_owned(),
        HideError::NotThere => format!("no queue {name} under {}", root.display()),
        HideError::Link => {
            format!("queue {name} is a symbolic link; asqr hides only queue directories")
        }
        // A command names itself in the lock file and lets go of the queue
        // on its own, so there is no asqr to switch or quit.
        HideError::Held(holder) if holder.text.contains(", running asqr ") => format!(
            "cannot hide queue {name}: it is busy ({}); try again in a moment",
            holder.text
        ),
        HideError::Held(holder) => {
            let sessions = pairing::sessions_of_watchers([holder], tmux);
            let watcher = match sessions.of(holder) {
                Some(session) => format!("{}, tmux session {session}", holder.text),
                None => holder.text.clone(),
            };
            format!(
                "queue {name} is watched by {watcher}; switch that asqr to another queue or quit it first"
            )
        }
        HideError::Busy => format!("cannot hide queue {name}: the queue is busy"),
        HideError::Waiting(waiting) => {
            let sessions = match waiting {
                1 => "1 session waits".to_owned(),
                n => format!("{n} sessions wait"),
            };
            let argument = queue_argument(name);
            format!(
                "{sessions} in queue {name}; `asqr queues hide --force {argument}` hides it anyway and rejects them"
            )
        }
        HideError::Stopped {
            id,
            error,
            result_written,
            ..
        } => {
            let written = if *result_written {
                "; its rejected result is in the outbox"
            } else {
                ""
            };
            format!(
                "cannot reject session {id} of queue {name}: {error}{written}; queue {name} stays in the lists"
            )
        }
        HideError::Unmarked { error, rejected } if rejected.is_empty() => {
            format!("cannot take queue {name} out of the lists: {error}")
        }
        HideError::Unmarked { error, .. } => format!(
            "cannot take queue {name} out of the lists: {error}; its waiting sessions are rejected, queue {name} stays in the lists"
        ),
        HideError::Io(error) => format!("cannot hide queue {name}: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;
    use crate::pairing::testing::Unasked;
    use crate::queue::drop_session;

    const SESSION: &str = r#"{"asqr": 2, "questions": [{"id": "q", "text": "?", "kind": "single",
        "options": [{"id": "a", "label": "A"}]}]}"#;

    #[test]
    fn without_a_data_directory_there_is_no_queue_to_hide() {
        assert_eq!(run_hide(None, &Unasked, "work", false), Exit::Failure);
    }

    #[test]
    fn without_a_data_directory_there_is_no_queue_to_delete() {
        assert_eq!(
            run_delete(None, &Unasked, "work", false, true),
            Exit::Failure
        );
    }

    #[test]
    fn a_link_whose_name_differs_only_in_case_never_stands_for_its_queue() {
        let root = tempfile::tempdir().expect("temp dir");
        let work = QueueLocation::named(root.path(), "work");
        work.create_layout().expect("layout");
        let upper = root.path().join("queues/Work");
        // A link under another name is taken as given everywhere.
        std::os::unix::fs::symlink(work.dir(), root.path().join("queues/alias")).expect("linked");
        assert_eq!(spelled(root.path(), "alias"), "alias");
        // Where the filesystem ignores case, `Work` is `work` itself and
        // there is no room for a link of that name.
        if upper.exists() {
            return;
        }
        std::os::unix::fs::symlink(work.dir(), &upper).expect("linked");

        assert_eq!(spelled(root.path(), "Work"), "Work");
        assert_eq!(
            run_hide(Some(root.path()), &Unasked, "Work", false),
            Exit::Failure
        );
        assert!(work.active_marker().is_file());
    }

    #[test]
    fn force_rejects_every_waiting_session() {
        let root = tempfile::tempdir().expect("temp dir");
        let work = QueueLocation::named(root.path(), "work");
        for id in ["a", "b"] {
            drop_session(&work, id, SESSION.as_bytes(), false).expect("dropped");
        }

        assert_eq!(
            run_hide(Some(root.path()), &Unasked, "work", true),
            Exit::Success
        );
        assert!(!work.active_marker().exists());
    }

    fn rejection(how: Ended) -> Rejection {
        Rejection {
            id: "first".into(),
            how,
            archived: None,
        }
    }

    #[test]
    fn what_became_of_a_session_is_said_where_the_output_does_not() {
        assert_eq!(
            how_it_ended(
                &rejection(Ended::Cancelled),
                Said::ByTheOutput,
                Action::Hiding
            ),
            None
        );
        assert_eq!(
            how_it_ended(
                &rejection(Ended::Cancelled),
                Said::BeforeStopping,
                Action::Hiding
            )
            .as_deref(),
            Some("asqr: rejected first before stopping")
        );
        assert_eq!(
            how_it_ended(&rejection(Ended::Cancelled), Said::OneByOne, Action::Hiding).as_deref(),
            Some("asqr: rejected first")
        );
        assert_eq!(
            how_it_ended(
                &rejection(Ended::Completed),
                Said::ByTheOutput,
                Action::Hiding
            )
            .as_deref(),
            Some("asqr: first was answered already; its result stays in the outbox")
        );
        assert_eq!(
            how_it_ended(
                &rejection(Ended::ArchivedUnanswered),
                Said::ByTheOutput,
                Action::Hiding
            )
            .as_deref(),
            Some(
                "asqr: first waited next to an unread result of an earlier session; archived without a result"
            )
        );
    }

    #[test]
    fn a_deletion_says_that_the_results_went_with_the_queue() {
        assert_eq!(
            how_it_ended(
                &rejection(Ended::Completed),
                Said::ByTheOutput,
                Action::Deleting
            )
            .as_deref(),
            Some("asqr: first was answered already; its result went with the queue")
        );
        assert_eq!(
            how_it_ended(
                &rejection(Ended::ArchivedUnanswered),
                Said::ByTheOutput,
                Action::Deleting
            )
            .as_deref(),
            Some(
                "asqr: first waited next to an unread result of an earlier session; both went with the queue"
            )
        );
        assert_eq!(
            how_it_ended(
                &rejection(Ended::Cancelled),
                Said::BeforeStopping,
                Action::Deleting
            )
            .as_deref(),
            Some("asqr: rejected first before stopping")
        );
    }

    #[test]
    fn each_deletion_refusal_says_what_to_do() {
        let root = std::path::Path::new("/data/asqr");
        let refused = |error: DeleteQueueError| deletion_refusal(&error, "work", root, &Unasked);

        assert_eq!(
            refused(DeleteQueueError::Waiting(1)),
            "1 session waits in queue work; `asqr queues delete --force --yes work` deletes it anyway and rejects them"
        );
        assert_eq!(
            deletion_refusal(&DeleteQueueError::Waiting(2), "-x", root, &Unasked),
            "2 sessions wait in queue -x; `asqr queues delete --force --yes -- -x` deletes it anyway and rejects them"
        );
        assert_eq!(
            refused(DeleteQueueError::Busy),
            "cannot delete queue work: the queue is busy"
        );
        assert_eq!(
            refused(DeleteQueueError::Partly {
                left: "/data/asqr/queues/.deleting-work-X".into(),
                error: io::Error::other("boom"),
                rejected: vec![rejection(Ended::Cancelled)],
            }),
            "queue work is gone, but /data/asqr/queues/.deleting-work-X is left: boom; its waiting sessions are rejected; delete it by hand"
        );
        assert_eq!(
            refused(DeleteQueueError::Io(io::Error::other("boom"))),
            "cannot delete queue work: boom; nothing was deleted"
        );
    }

    #[test]
    fn each_refusal_says_what_to_do() {
        let root = std::path::Path::new("/data/asqr");
        let refused = |error: HideError| refusal(&error, "work", root, &Unasked);

        assert_eq!(
            refused(HideError::Link),
            "queue work is a symbolic link; asqr hides only queue directories"
        );
        assert_eq!(
            refused(HideError::Held(crate::queue::Holder {
                text: "pid 7 on imperius.local".into(),
                tmux: None,
            })),
            "queue work is watched by pid 7 on imperius.local; switch that asqr to another queue or quit it first"
        );
        assert_eq!(
            refused(HideError::Busy),
            "cannot hide queue work: the queue is busy"
        );
        assert_eq!(
            refused(HideError::Waiting(1)),
            "1 session waits in queue work; `asqr queues hide --force work` hides it anyway and rejects them"
        );
        assert_eq!(
            refused(HideError::Stopped {
                id: "b".into(),
                error: io::Error::from(io::ErrorKind::PermissionDenied),
                rejected: vec![],
                result_written: false,
            }),
            "cannot reject session b of queue work: permission denied; queue work stays in the lists"
        );
        assert_eq!(
            refused(HideError::Stopped {
                id: "b".into(),
                error: io::Error::from(io::ErrorKind::PermissionDenied),
                rejected: vec![],
                result_written: true,
            }),
            "cannot reject session b of queue work: permission denied; its rejected result is in the outbox; queue work stays in the lists"
        );
        assert_eq!(
            refused(HideError::Unmarked {
                error: io::Error::from(io::ErrorKind::PermissionDenied),
                rejected: vec![],
            }),
            "cannot take queue work out of the lists: permission denied"
        );
        assert_eq!(
            refused(HideError::Io(io::Error::from(
                io::ErrorKind::PermissionDenied
            ))),
            "cannot hide queue work: permission denied"
        );
    }
}
