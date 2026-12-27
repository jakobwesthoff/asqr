// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::*;
use crate::format::{SessionResult, Status};
use crate::queue::{
    Step, drafts_lock_is_held, drop_session, lock_drafts, lock_holder, lock_queue, lock_queue_for,
};
use ulid::Ulid;

/// A session with one question.
const SESSION: &str = r#"{"asqr": 2, "questions": [
    {"id": "q", "text": "?", "kind": "single",
     "options": [{"id": "a", "label": "A"}, {"id": "b", "label": "B"}]}]}"#;

/// The name of a kept file: 64 hex digits and an extension.
const KEPT: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.png";

fn root() -> tempfile::TempDir {
    tempfile::tempdir().expect("temp dir")
}

/// The named queue `name` under `root`, used: its directories and its
/// `active` marker exist.
fn used(root: &Path, name: &str) -> QueueLocation {
    let location = QueueLocation::named(root, name);
    location.create_layout().expect("layout");
    location
}

fn asked(location: &QueueLocation, id: &str) {
    drop_session(location, id, SESSION.as_bytes(), false).expect("dropped");
}

/// What a deletion of every kind of file leaves behind: one archived
/// session, one result, one draft, one kept file and one month bundle.
fn filled(location: &QueueLocation) {
    fs::write(
        location
            .archive()
            .join("old.01M6BG39EPAPHYHPJX7F8YBCMZ.json"),
        SESSION,
    )
    .expect("archived");
    fs::write(location.outbox().join("done.json"), "{}").expect("result");
    fs::write(location.drafts().join("later.json"), "{}").expect("draft");
    fs::create_dir_all(location.kept_files()).expect("kept dir");
    fs::write(location.kept_files().join(KEPT), "png").expect("kept file");
    fs::write(location.archive().join("2026-10.zip"), "zip").expect("bundle");
}

fn outbox_result(location: &QueueLocation, id: &str) -> SessionResult {
    let bytes = fs::read(location.outbox().join(format!("{id}.json"))).expect("result");
    serde_json::from_slice(&bytes).expect("parses")
}

/// The directories `queues/` holds that an interrupted deletion would
/// leave.
fn leftovers_under(root: &Path) -> Vec<String> {
    fs::read_dir(root.join("queues"))
        .expect("queues dir")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name.starts_with(".deleting-"))
        .collect()
}

/// The reason `--force` gives a session of queue `name`.
fn reason(name: &str) -> String {
    format!("the person deleted queue {name} while this session waited in it")
}

fn contents(deletion: Deletion) -> QueueContents {
    match deletion {
        Deletion::Listed(contents) | Deletion::Done { contents, .. } => contents,
        Deletion::NothingYet => panic!("a queue, not nothing yet"),
    }
}

/// Runs `act` with the directory `dir` read-only, and makes it writable
/// again before the test looks at the outcome.
fn with_read_only<T>(dir: &Path, mode: u32, act: impl FnOnce() -> T) -> T {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(dir, fs::Permissions::from_mode(mode)).expect("permissions change");
    let outcome = act();
    fs::set_permissions(dir, fs::Permissions::from_mode(0o755)).expect("permissions back");
    outcome
}

// =========================================================================
// Deleting and listing
// =========================================================================

#[test]
fn yes_deletes_the_queue_with_every_file() {
    let root = root();
    let old = used(root.path(), "old");
    filled(&old);

    let deleted = delete_queue(&old, false, true).expect("deletes");

    assert!(matches!(deleted, Deletion::Done { .. }), "{deleted:?}");
    assert!(!old.dir().exists());
    assert!(leftovers_under(root.path()).is_empty());
}

#[test]
fn without_yes_lists_and_deletes_nothing() {
    let root = root();
    let old = used(root.path(), "old");
    filled(&old);

    let listed = delete_queue(&old, false, false).expect("lists");

    let Deletion::Listed(held) = listed else {
        panic!("listed, not {listed:?}");
    };
    assert_eq!(
        (
            held.archive_files,
            held.results.len(),
            held.drafts,
            held.kept_files,
            held.bundles,
            held.other_files
        ),
        (1, 1, 1, 1, 1, 0)
    );
    assert!(old.archive().join("2026-10.zip").is_file());
    assert!(old.outbox().join("done.json").is_file());
    assert!(old.kept_files().join(KEPT).is_file());
}

#[test]
fn the_listing_names_the_results_in_the_outbox_and_the_waiting_sessions() {
    let root = root();
    let old = used(root.path(), "old");
    asked(&old, "second");
    asked(&old, "first");
    fs::write(old.outbox().join("r2.json"), "{}").expect("result");
    fs::write(old.outbox().join("r1.json"), "{}").expect("result");

    let held = contents(delete_queue(&old, false, false).expect("lists"));

    assert_eq!(held.waiting, ["first", "second"]);
    assert_eq!(held.results, ["r1", "r2"]);
}

#[test]
fn the_listing_counts_the_bytes_of_every_regular_file_but_the_lock_files() {
    let root = root();
    let outside = root.path().join("outside.bin");
    fs::write(&outside, vec![0u8; 4096]).expect("outside file");
    let old = used(root.path(), "old");
    fs::write(old.lock_file(), "pid 1 on host\n").expect("lock");
    fs::write(old.drafts_lock_file(), "x").expect("drafts lock");
    fs::write(old.active_marker(), "marker").expect("marker");
    fs::write(old.outbox().join("done.json"), "12345").expect("result");
    fs::write(old.drafts().join("later.json"), "123").expect("draft");
    std::os::unix::fs::symlink(&outside, old.archive().join("linked")).expect("link");

    let held = contents(delete_queue(&old, false, false).expect("lists"));

    assert_eq!(held.bytes, 8, "a link and the lock files add nothing");
}

#[test]
fn the_listing_walks_every_depth_and_counts_unknown_names_as_other() {
    let root = root();
    let old = used(root.path(), "old");
    fs::create_dir_all(old.outbox().join("sub")).expect("subdirectory");
    fs::write(old.outbox().join("sub/a"), "1").expect("file");
    fs::write(old.outbox().join("sub/b"), "2").expect("file");
    fs::create_dir_all(old.kept_files()).expect("kept dir");
    fs::write(old.kept_files().join(".tmpAbC123"), "temp").expect("temp file");

    let held = contents(delete_queue(&old, false, false).expect("lists"));

    assert_eq!((held.other_files, held.kept_files), (3, 0));
}

#[test]
fn the_listing_counts_only_json_files_as_results_and_drafts() {
    let root = root();
    let old = used(root.path(), "old");
    fs::write(old.outbox().join("done.json"), "{}").expect("result");
    fs::write(old.outbox().join("done.json.tmp"), "{").expect("temp result");
    fs::write(old.drafts().join("later.json"), "{}").expect("draft");
    fs::write(old.drafts().join("later.json.tmp"), "{").expect("temp draft");

    let held = contents(delete_queue(&old, false, false).expect("lists"));

    assert_eq!(held.results, ["done"]);
    assert_eq!((held.drafts, held.other_files), (1, 2));
}

#[test]
fn a_link_inside_the_queue_goes_and_its_target_stays() {
    let root = root();
    let outside = root.path().join("outside");
    fs::create_dir_all(&outside).expect("outside dir");
    fs::write(outside.join("precious"), "keep").expect("outside file");
    let old = used(root.path(), "old");
    std::os::unix::fs::symlink(&outside, old.archive().join("linked")).expect("link");

    delete_queue(&old, false, true).expect("deletes");

    assert!(!old.dir().exists());
    assert!(outside.join("precious").is_file());
}

#[test]
fn the_queue_leaves_its_path_before_the_tree_is_walked() {
    let root = root();
    let old = used(root.path(), "old");
    filled(&old);
    let walked = RefCell::new(Vec::<PathBuf>::new());

    delete_queue_with(
        &old,
        false,
        true,
        Gate::default(),
        &mut |_| {},
        &mut |tree| {
            assert!(!old.dir().exists(), "the path is free");
            assert_eq!(tree.parent(), Some(root.path().join("queues").as_path()));
            assert!(
                tree.file_name()
                    .expect("a name")
                    .to_string_lossy()
                    .starts_with(".deleting-old-"),
                "{tree:?}"
            );
            assert!(tree.join("outbox/done.json").is_file(), "the tree is whole");
            walked.borrow_mut().push(tree.to_path_buf());
        },
    )
    .expect("deletes");

    let walked = walked.into_inner();
    assert_eq!(walked.len(), 1);
    assert!(!walked[0].exists());
}

#[test]
fn a_queue_made_again_during_the_walk_stays_and_the_deletion_is_done() {
    let root = root();
    let old = used(root.path(), "old");

    let deleted = delete_queue_with(&old, false, true, Gate::default(), &mut |_| {}, &mut |_| {
        // Both locks are let go of by now: an `ask` or a start takes
        // them on a fresh queue.
        let _watching = lock_queue(&old, None).expect("the queue lock is free");
        let _drafts = lock_drafts(&old, 1).expect("the drafts lock is free");
    })
    .expect("deletes");

    assert!(matches!(deleted, Deletion::Done { .. }));
    let names: Vec<String> = fs::read_dir(old.dir())
        .expect("made again")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert!(
        names
            .iter()
            .all(|name| name == "lock" || name == "drafts.lock"),
        "{names:?}"
    );
}

#[test]
fn a_tree_that_cannot_be_walked_is_partly_and_names_what_is_left() {
    use std::os::unix::fs::PermissionsExt;

    let root = root();
    let old = used(root.path(), "old");
    filled(&old);
    fs::set_permissions(old.archive(), fs::Permissions::from_mode(0o500)).expect("read-only");

    let failed = delete_queue(&old, false, true);

    let Err(DeleteQueueError::Partly { left, rejected, .. }) = failed else {
        fs::set_permissions(old.archive(), fs::Permissions::from_mode(0o755)).ok();
        panic!("partly deleted, not {failed:?}");
    };
    fs::set_permissions(left.join("archive"), fs::Permissions::from_mode(0o755))
        .expect("permissions back");
    assert!(rejected.is_empty());
    assert!(left.exists());
    assert_eq!(left.parent(), Some(root.path().join("queues").as_path()));
    assert!(
        left.file_name()
            .expect("a name")
            .to_string_lossy()
            .starts_with(".deleting-"),
        "{left:?}"
    );
    assert!(!old.dir().exists());
}

#[test]
fn the_default_queue_before_its_first_use_holds_nothing_yet() {
    let root = root();
    let default = QueueLocation::named(root.path(), "default");

    for yes in [false, true] {
        let outcome = delete_queue(&default, false, yes).expect("answers");

        assert_eq!(outcome, Deletion::NothingYet, "yes: {yes}");
    }
    assert!(!default.dir().exists(), "no directory is made");
}

#[test]
fn the_default_queue_is_deleted_by_name() {
    let root = root();
    let default = used(root.path(), "default");
    filled(&default);

    let deleted = delete_queue(&default, false, true).expect("deletes");

    assert!(matches!(deleted, Deletion::Done { .. }));
    assert!(!default.dir().exists());
    asked(&default, "again");
    assert!(default.inbox().join("again.json").is_file());
}

// =========================================================================
// Refusals
// =========================================================================

#[test]
fn a_link_named_default_is_refused_as_a_link() {
    let root = root();
    let work = used(root.path(), "work");
    filled(&work);
    std::os::unix::fs::symlink(work.dir(), root.path().join("queues/default")).expect("link");
    let default = QueueLocation::named(root.path(), "default");

    let refused = delete_queue(&default, true, true);

    assert!(
        matches!(refused, Err(DeleteQueueError::Link)),
        "{refused:?}"
    );
    assert!(work.outbox().join("done.json").is_file());
}

#[test]
fn refuses_a_symbolic_link_and_keeps_the_queue_it_leads_to() {
    let root = root();
    let work = used(root.path(), "work");
    filled(&work);
    std::os::unix::fs::symlink(work.dir(), root.path().join("queues/alias")).expect("link");
    let alias = QueueLocation::named(root.path(), "alias");

    let refused = delete_queue(&alias, true, true);

    assert!(
        matches!(refused, Err(DeleteQueueError::Link)),
        "{refused:?}"
    );
    assert!(work.outbox().join("done.json").is_file());
}

#[test]
fn a_queue_that_is_not_there_is_an_error_and_nothing_is_made() {
    let root = root();
    let ghost = QueueLocation::named(root.path(), "ghost");

    let refused = delete_queue(&ghost, false, true);

    assert!(
        matches!(refused, Err(DeleteQueueError::NotThere)),
        "{refused:?}"
    );
    assert!(!ghost.dir().exists());
}

#[test]
fn a_queue_given_as_a_directory_is_not_there() {
    let scratch = root();
    let dir = QueueLocation::at(scratch.path().join("mine"));
    dir.create_layout().expect("layout");

    let refused = delete_queue(&dir, true, true);

    assert!(
        matches!(refused, Err(DeleteQueueError::NotThere)),
        "{refused:?}"
    );
    assert!(dir.dir().is_dir());
}

#[test]
fn refuses_a_watched_queue_and_deletes_nothing() {
    let root = root();
    let old = used(root.path(), "old");
    filled(&old);
    let _watching = lock_queue(&old, None).expect("an asqr watches it");

    let refused = delete_queue(&old, true, true);

    assert!(
        matches!(refused, Err(DeleteQueueError::Held(_))),
        "{refused:?}"
    );
    assert!(old.outbox().join("done.json").is_file());
}

#[test]
fn a_queue_a_command_holds_is_held_with_the_commands_text() {
    let root = root();
    let old = used(root.path(), "old");
    let _compacting = lock_queue_for(&old, 1, "asqr history compact").expect("compact holds it");

    let refused = delete_queue(&old, false, true);

    match refused {
        Err(DeleteQueueError::Held(holder)) => assert!(
            holder.text.ends_with(", running asqr history compact"),
            "{holder:?}"
        ),
        other => panic!("held, not {other:?}"),
    }
}

#[test]
fn refuses_while_the_drafts_lock_stays_taken() {
    let root = root();
    let old = used(root.path(), "old");
    filled(&old);
    let _asking = lock_drafts(&old, 1).expect("an ask holds it");

    let refused = delete_queue_with(
        &old,
        true,
        true,
        Gate {
            attempts: 1,
            ..Gate::default()
        },
        &mut |_| {},
        &mut |_| {},
    );

    assert!(
        matches!(refused, Err(DeleteQueueError::Busy)),
        "{refused:?}"
    );
    assert!(old.outbox().join("done.json").is_file());
}

#[test]
fn refuses_a_queue_in_which_sessions_wait_without_force() {
    let root = root();
    let old = used(root.path(), "old");
    asked(&old, "w");

    let refused = delete_queue(&old, false, true);

    assert!(
        matches!(refused, Err(DeleteQueueError::Waiting(1))),
        "{refused:?}"
    );
    assert!(old.inbox().join("w.json").is_file());
    assert!(!old.outbox().join("w.json").exists());
}

#[test]
fn a_dry_run_lists_waiting_sessions_without_refusing() {
    let root = root();
    let old = used(root.path(), "old");
    asked(&old, "w");

    let held = contents(delete_queue(&old, false, false).expect("lists"));

    assert_eq!(held.waiting, ["w"]);
    assert!(old.inbox().join("w.json").is_file());
}

// =========================================================================
// Rejecting the waiting sessions
// =========================================================================

#[test]
fn force_pauses_with_the_rejected_results_in_the_outbox_then_deletes() {
    let root = root();
    let old = used(root.path(), "old");
    asked(&old, "first");
    asked(&old, "second");
    let pauses = RefCell::new(Vec::new());

    let deleted = delete_queue_with(
        &old,
        true,
        true,
        Gate::default(),
        &mut |pause| {
            pauses.borrow_mut().push(pause);
            for id in ["first", "second"] {
                let result = outbox_result(&old, id);
                assert_eq!(result.status, Status::Cancelled);
                assert_eq!(result.reason.as_deref(), Some(reason("old").as_str()));
            }
            assert!(old.dir().is_dir(), "the queue stays through the pause");
            // Both locks are held through the grace, so no `ask` and no
            // start slips in between the rejections and the rename.
            assert!(drafts_lock_is_held(&old), "the drafts lock is held");
            let holder = lock_holder(&old).expect("readable").map(|h| h.text);
            assert!(
                holder
                    .as_deref()
                    .is_some_and(|text| text.ends_with(", running asqr queues delete")),
                "{holder:?}"
            );
        },
        &mut |_| {},
    )
    .expect("deletes");

    assert_eq!(pauses.into_inner(), [REJECTED_GRACE]);
    assert!(!old.dir().exists());
    let Deletion::Done { rejected, .. } = deleted else {
        panic!("done, not {deleted:?}");
    };
    let ids: Vec<&str> = rejected
        .iter()
        .map(|rejection| rejection.id.as_str())
        .collect();
    assert_eq!(ids, ["first", "second"]);
}

#[test]
fn no_pause_without_a_rejected_session() {
    let root = root();
    let old = used(root.path(), "old");
    filled(&old);

    delete_queue_with(
        &old,
        true,
        true,
        Gate::default(),
        &mut |pause| panic!("nothing was rejected, yet it paused {pause:?}"),
        &mut |_| {},
    )
    .expect("deletes");

    assert!(!old.dir().exists());
}

#[test]
fn a_session_that_cannot_be_rejected_stops_and_deletes_nothing() {
    let root = root();
    let old = used(root.path(), "old");
    asked(&old, "stuck");
    filled(&old);

    let stopped = with_read_only(&old.outbox(), 0o500, || delete_queue(&old, true, true));

    assert!(
        matches!(&stopped, Err(DeleteQueueError::Stopped(stopped)) if stopped.id == "stuck"),
        "{stopped:?}"
    );
    assert!(old.inbox().join("stuck.json").is_file());
    assert!(old.archive().join("2026-10.zip").is_file());
}

// =========================================================================
// The locks
// =========================================================================

#[test]
fn holds_both_locks_from_the_look_to_the_rename() {
    let root = root();
    let old = used(root.path(), "old");
    let seen = RefCell::new(Vec::new());

    delete_queue_with(
        &old,
        false,
        true,
        Gate {
            attempts: 1,
            step: Box::new(|step| {
                if step == Step::Checked {
                    seen.borrow_mut().push((
                        drafts_lock_is_held(&old),
                        lock_holder(&old)
                            .expect("readable")
                            .map(|holder| holder.text),
                    ));
                }
            }),
        },
        &mut |_| {},
        &mut |_| {},
    )
    .expect("deletes");

    let seen = seen.into_inner();
    assert_eq!(seen.len(), 1, "the look at the inbox ran under the gate");
    let (drafts_held, holder) = &seen[0];
    assert!(drafts_held, "the drafts lock is held");
    assert!(
        holder
            .as_deref()
            .is_some_and(|text| text.ends_with(", running asqr queues delete")),
        "{holder:?}"
    );
}

#[test]
fn an_ask_after_the_deletion_makes_the_queue_again() {
    let root = root();
    let old = used(root.path(), "old");
    filled(&old);
    let before = old.archive().join("old.01M6BG39EPAPHYHPJX7F8YBCMZ.json");
    delete_queue(&old, false, true).expect("deletes");

    asked(&old, "later");

    assert!(old.inbox().join("later.json").is_file());
    assert!(!before.exists(), "the old history is gone");
}

// =========================================================================
// Leftovers of an interrupted deletion
// =========================================================================

/// A `.deleting-` directory named for a deletion that began at `began`,
/// with a file of 5 bytes in it.
fn leftover(root: &Path, name: &str, began: SystemTime) -> PathBuf {
    let dir = root
        .join("queues")
        .join(format!(".deleting-{name}-{}", Ulid::from_datetime(began)));
    fs::create_dir_all(dir.join("archive")).expect("leftover");
    fs::write(dir.join("archive/file"), "12345").expect("file");
    dir
}

#[test]
fn sweep_removes_an_old_leftover_and_keeps_a_recent_one() {
    let root = root();
    let now = SystemTime::now();
    let old = leftover(root.path(), "x", now - 2 * LEFTOVER_AGE);
    let young = leftover(root.path(), "y", now);

    let swept = sweep_leftovers(root.path(), true, now).expect("sweeps");

    let of = |path: &Path| {
        swept
            .iter()
            .find(|found| found.path == path)
            .expect("listed")
    };
    assert!(!old.exists());
    assert!(matches!(of(&old).removed, Some(Ok(()))));
    assert!(young.exists());
    assert!(of(&young).recent);
    assert!(of(&young).removed.is_none());
}

#[test]
fn sweep_without_remove_lists_every_leftover_with_its_size() {
    let root = root();
    let now = SystemTime::now();
    let old = leftover(root.path(), "x", now - 2 * LEFTOVER_AGE);
    let young = leftover(root.path(), "y", now - Duration::from_secs(60));

    let swept = sweep_leftovers(root.path(), false, now).expect("lists");

    assert_eq!(swept.len(), 2);
    for found in &swept {
        assert_eq!(found.bytes, 5);
        assert!(found.removed.is_none());
        assert_eq!(found.recent, found.path == young);
    }
    assert!(old.exists() && young.exists());
}

#[test]
fn a_leftover_counts_the_bytes_of_its_files_and_none_of_its_links() {
    let root = root();
    let now = SystemTime::now();
    let outside = root.path().join("outside.bin");
    fs::write(&outside, vec![0u8; 4096]).expect("outside file");
    let found = leftover(root.path(), "x", now);
    std::os::unix::fs::symlink(&outside, found.join("archive/linked")).expect("link");

    let swept = sweep_leftovers(root.path(), false, now).expect("lists");

    assert_eq!(swept.len(), 1);
    assert_eq!(swept[0].bytes, 5, "the link adds nothing");
}

#[test]
fn sweep_ignores_what_no_deletion_leaves() {
    let root = root();
    let now = SystemTime::now();
    used(root.path(), "work");
    fs::create_dir_all(root.path().join("queues/.deleting-nothing-to-parse")).expect("made");
    fs::create_dir_all(root.path().join("queues/.other-queue")).expect("made");
    // A file with the name of a leftover is no directory a deletion made.
    let named_like_one = leftover(root.path(), "z", now - 2 * LEFTOVER_AGE);
    fs::remove_dir_all(&named_like_one).expect("removed");
    fs::write(&named_like_one, "a file").expect("a file");

    let swept = sweep_leftovers(root.path(), true, now).expect("sweeps");

    assert!(swept.is_empty());
    assert!(
        root.path()
            .join("queues/.deleting-nothing-to-parse")
            .is_dir()
    );
    assert!(named_like_one.is_file());
}

#[test]
fn sweep_of_a_root_without_queues_finds_nothing() {
    let root = root();

    let swept = sweep_leftovers(root.path(), true, SystemTime::now()).expect("sweeps");

    assert!(swept.is_empty());
}

// =========================================================================
// Review fixes
// =========================================================================

/// Whether the tests run as root, which writes wherever it likes, so a
/// test that needs a refusal cannot make one.
fn running_as_root() -> bool {
    let root = rustix::process::geteuid().is_root();
    if root {
        eprintln!("skipped: root writes wherever it likes");
    }
    root
}

#[test]
fn a_rename_that_fails_after_rejections_keeps_the_queue_and_names_them() {
    if running_as_root() {
        return;
    }
    let root = root();
    let old = used(root.path(), "old");
    asked(&old, "first");
    let queues = root.path().join("queues");

    let failed = delete_queue_with(
        &old,
        true,
        true,
        Gate::default(),
        // The grace is the last step before the rename.
        &mut |_| {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&queues, fs::Permissions::from_mode(0o500)).expect("read-only");
        },
        &mut |_| {},
    );
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&queues, fs::Permissions::from_mode(0o755)).expect("writable");
    }

    let Err(DeleteQueueError::NotRenamed { rejected, .. }) = failed else {
        panic!("not renamed, not {failed:?}");
    };
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0].id, "first");
    assert_eq!(outbox_result(&old, "first").status, Status::Cancelled);
    assert!(old.dir().is_dir());
}

#[test]
fn a_rename_that_fails_without_rejections_is_not_renamed_with_none() {
    if running_as_root() {
        return;
    }
    let root = root();
    let old = used(root.path(), "old");

    let failed = with_read_only(&root.path().join("queues"), 0o500, || {
        delete_queue(&old, false, true)
    });

    assert!(
        matches!(&failed, Err(DeleteQueueError::NotRenamed { rejected, .. }) if rejected.is_empty()),
        "{failed:?}"
    );
    assert!(old.dir().is_dir());
}

#[test]
fn a_dry_run_refuses_a_watched_queue() {
    let root = root();
    let old = used(root.path(), "old");
    let _watching = lock_queue(&old, None).expect("an asqr watches it");

    let refused = delete_queue(&old, false, false);

    assert!(
        matches!(refused, Err(DeleteQueueError::Held(_))),
        "{refused:?}"
    );
}

#[test]
fn a_dry_run_refuses_a_busy_queue() {
    let root = root();
    let old = used(root.path(), "old");
    let _asking = lock_drafts(&old, 1).expect("an ask holds it");

    let refused = delete_queue_with(
        &old,
        false,
        false,
        Gate {
            attempts: 1,
            ..Gate::default()
        },
        &mut |_| {},
        &mut |_| {},
    );

    assert!(
        matches!(refused, Err(DeleteQueueError::Busy)),
        "{refused:?}"
    );
}

#[test]
fn a_drafts_lock_that_cannot_be_opened_is_an_error_not_busy() {
    let root = root();
    let old = used(root.path(), "old");
    // A directory where the lock file belongs: opening it fails for another
    // reason than a lock held by someone.
    fs::create_dir(old.dir().join("drafts.lock")).expect("a directory");

    let failed = delete_queue(&old, false, true);

    assert!(matches!(failed, Err(DeleteQueueError::Io(_))), "{failed:?}");
}

#[test]
fn the_default_queue_in_an_unreadable_queues_directory_is_an_error() {
    if running_as_root() {
        return;
    }
    let root = root();
    used(root.path(), "other");
    let default = QueueLocation::named(root.path(), "default");

    let failed = with_read_only(&root.path().join("queues"), 0o000, || {
        delete_queue(&default, false, false)
    });

    assert!(matches!(failed, Err(DeleteQueueError::Io(_))), "{failed:?}");
}

#[test]
fn a_link_swapped_in_after_the_first_look_is_refused_as_a_link() {
    let root = root();
    let old = used(root.path(), "old");
    asked(&old, "w");
    let elsewhere = root.path().join("elsewhere");

    let refused = delete_queue_with(
        &old,
        true,
        true,
        Gate {
            attempts: 1,
            step: Box::new(|step| {
                if step == Step::Checked && old.dir().is_dir() && !elsewhere.exists() {
                    fs::rename(old.dir(), &elsewhere).expect("moved away");
                    std::os::unix::fs::symlink(&elsewhere, old.dir()).expect("linked");
                }
            }),
        },
        &mut |_| {},
        &mut |_| panic!("nothing is walked"),
    );

    assert!(
        matches!(refused, Err(DeleteQueueError::Link)),
        "{refused:?}"
    );
    assert!(elsewhere.join("inbox/w.json").is_file());
    assert!(
        !elsewhere.join("outbox/w.json").exists(),
        "nothing rejected"
    );
}

#[test]
fn a_tree_a_concurrent_sweep_removed_is_done_not_partly() {
    let root = root();
    let old = used(root.path(), "old");

    let deleted = delete_queue_with(
        &old,
        false,
        true,
        Gate::default(),
        &mut |_| {},
        &mut |tree| {
            fs::remove_dir_all(tree).expect("swept by another process");
        },
    );

    assert!(matches!(deleted, Ok(Deletion::Done { .. })), "{deleted:?}");
}

#[test]
fn the_listing_counts_a_file_named_lock_below_the_root_and_a_stray_root_file() {
    let root = root();
    let old = used(root.path(), "old");
    fs::write(old.archive().join("lock"), "x").expect("deep lock");
    fs::write(old.dir().join("stray"), "x").expect("stray");

    let held = contents(delete_queue(&old, false, false).expect("lists"));

    assert_eq!(held.other_files, 2);
}

#[test]
fn the_listing_counts_inbox_files_that_are_no_waiting_session_as_other() {
    let root = root();
    let old = used(root.path(), "old");
    asked(&old, "w");
    fs::write(old.inbox().join("readme.md"), "x").expect("readme");
    fs::write(old.inbox().join("note.txt"), "x").expect("note");

    let held = contents(delete_queue(&old, false, false).expect("lists"));

    assert_eq!(held.waiting, ["w"]);
    assert_eq!(held.other_files, 2);
}

#[test]
fn a_leftover_is_old_at_exactly_the_age_and_recent_a_millisecond_before() {
    let root = root();
    let now = SystemTime::UNIX_EPOCH + Duration::from_millis(1_800_000_000_000);
    let at = leftover(root.path(), "at", now - LEFTOVER_AGE);
    let before = leftover(
        root.path(),
        "before",
        now - LEFTOVER_AGE + Duration::from_millis(1),
    );

    sweep_leftovers(root.path(), true, now).expect("sweeps");

    assert!(!at.exists(), "old at the age itself");
    assert!(before.exists(), "recent a millisecond short of it");
    assert_eq!(LEFTOVER_AGE, Duration::from_secs(3600));
}

#[test]
fn sweep_leaves_a_link_named_like_a_leftover() {
    let root = root();
    let now = SystemTime::now();
    let target = root.path().join("precious");
    fs::create_dir_all(&target).expect("target");
    fs::write(target.join("file"), "keep").expect("file");
    let named = leftover(root.path(), "z", now - 2 * LEFTOVER_AGE);
    fs::remove_dir_all(&named).expect("removed");
    std::os::unix::fs::symlink(&target, &named).expect("link");

    let swept = sweep_leftovers(root.path(), true, now).expect("sweeps");

    assert!(swept.is_empty());
    assert!(target.join("file").is_file());
}
