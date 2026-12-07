// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Deleting a named queue that holds nothing (spec sections 5.9, 5.11 and
//! 7.1, ADR 114): as the asqr watching it quits, on `backspace` in the
//! queue switcher and the start picker, and for every such queue at once on
//! request. Nothing in such a queue is data, so nothing is lost; the next
//! use makes the queue again.

use std::io;
use std::path::Path;

use thiserror::Error;

use super::lock::{LOCK_ATTEMPTS, LOCK_RETRY, lock_queue_waiting};
use super::names::{entries_if_present, remove_if_present};
use super::{
    DEFAULT_QUEUE, Holder, LockError, QueueLocation, QueueLock, list_queues, lock_drafts,
    try_lock_queue,
};

/// Why a queue was not deleted.
#[derive(Debug, Error)]
pub enum DeleteEmptyError {
    #[error("the default queue is never deleted")]
    Default,

    #[error("a queue given by --dir is never deleted")]
    Dir,

    /// No such queue, or the queue at the path is no longer the one this
    /// asqr holds the lock of: someone removed it and it was made again.
    #[error("no such queue")]
    NotThere,

    #[error("the queue is a symbolic link")]
    Link,

    /// Another process holds the queue lock (`backspace` only): an asqr
    /// watching it, or a command such as `asqr history compact`, whose holder
    /// text names it.
    #[error("the queue is held ({})", .0.text)]
    Held(Holder),

    /// The drafts lock is taken: something is arriving.
    #[error("the queue is busy")]
    Busy,

    /// Something arrived since the look, or the queue never was empty.
    #[error("the queue holds files")]
    NotEmpty,

    #[error(transparent)]
    Io(#[from] io::Error),
}

/// What the lock file says while `backspace` deletes a queue.
pub const EMPTY_DELETION_PURPOSE: &str = "asqr to delete an empty queue";

/// Whether the queue at `location` holds nothing but its lock files and
/// `active`, as [`delete_empty_queues`] counts it.
pub fn holds_nothing_now(location: &QueueLocation) -> io::Result<bool> {
    holds_nothing(location)
}

/// Deletes `location`, the queue this process watches and holds `lock` of,
/// where it holds nothing. The lock goes with the directory.
pub fn delete_watched_if_empty(
    location: &QueueLocation,
    lock: QueueLock,
) -> Result<(), DeleteEmptyError> {
    refuse(location)?;
    // The queue may have been removed under this asqr and made again, maybe
    // for another asqr that holds its lock now. That queue is not this
    // asqr's to delete.
    if !lock.guards(location)? {
        return Err(DeleteEmptyError::NotThere);
    }
    delete_under_locks(location, lock)
}

/// Deletes `location`, a named queue no asqr watches, where it holds
/// nothing: `backspace` in the queue switcher and the start picker.
pub fn delete_empty_queue(location: &QueueLocation) -> Result<(), DeleteEmptyError> {
    delete_empty_queue_waiting(location, &mut || std::thread::sleep(LOCK_RETRY))
}

/// [`delete_empty_queue`] that calls `wait` between two attempts at the
/// queue lock, in place of sleeping: tests never sleep.
///
/// The queue lock is tried as long as a start tries it, since the look of
/// another asqr or of `asqr status` holds a shared lock for a moment and a
/// single attempt would read it as a watcher. Taking the lock makes the queue's
/// directory where another deletion removed it after the check above; the queue
/// then holds nothing and is deleted again, which is what the person asked for.
fn delete_empty_queue_waiting(
    location: &QueueLocation,
    wait: &mut dyn FnMut(),
) -> Result<(), DeleteEmptyError> {
    refuse(location)?;
    let lock = match lock_queue_waiting(location, LOCK_ATTEMPTS, EMPTY_DELETION_PURPOSE, wait) {
        Ok(lock) => lock,
        Err(LockError::Held(holder)) => return Err(DeleteEmptyError::Held(holder)),
        Err(LockError::Io(error)) => return Err(error.into()),
    };
    delete_under_locks(location, lock)
}

/// The queues that are never deleted, in the order `asqr queues hide`
/// checks them. The name is looked at as given, since opening a path
/// follows a link.
fn refuse(location: &QueueLocation) -> Result<(), DeleteEmptyError> {
    let Some((_, root)) = location.name().zip(location.root()) else {
        return Err(DeleteEmptyError::Dir);
    };
    match std::fs::symlink_metadata(location.dir()) {
        Ok(metadata) if metadata.is_symlink() => return Err(DeleteEmptyError::Link),
        Ok(metadata) if metadata.is_dir() => {}
        // The default queue is listed before its first use, when it has no
        // directory yet.
        _ if location.is_default() => return Err(DeleteEmptyError::Default),
        Ok(_) => return Err(DeleteEmptyError::NotThere),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(DeleteEmptyError::NotThere);
        }
        Err(error) => return Err(error.into()),
    }
    if location.is_default() || location.same_queue(&QueueLocation::named(root, DEFAULT_QUEUE)) {
        return Err(DeleteEmptyError::Default);
    }
    Ok(())
}

/// Takes the drafts lock without waiting, looks at the queue again and
/// removes it, `queue` being the lock the caller holds. [`delete_empty_queues`]
/// takes the same locks and counts the same way.
fn delete_under_locks(location: &QueueLocation, queue: QueueLock) -> Result<(), DeleteEmptyError> {
    let drafts = match lock_drafts(location, 1) {
        Ok(lock) => lock,
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
            return Err(DeleteEmptyError::Busy);
        }
        Err(error) => return Err(error.into()),
    };
    if !holds_nothing(location)? {
        return Err(DeleteEmptyError::NotEmpty);
    }
    remove_empty_queue_files(location).map_err(removal_failed)?;
    // The locks go only after their files, so a process that waits on one
    // finds its file gone and takes the lock anew on a fresh queue (ADR 85).
    drop(drafts);
    drop(queue);
    tracing::info!(queue = location.name(), "deleted the empty queue");
    Ok(())
}

/// A directory that is not empty at its removal has files in it again: an
/// `ask` or a start made the lock files anew after they were unlinked and
/// before the directory went, which it can, as the locks held are on the
/// unlinked files (ADR 85). The queue is in use again and stays.
fn removal_failed(error: io::Error) -> DeleteEmptyError {
    if error.kind() == io::ErrorKind::DirectoryNotEmpty {
        DeleteEmptyError::NotEmpty
    } else {
        DeleteEmptyError::Io(error)
    }
}

/// What [`delete_empty_queues`] did.
#[derive(Debug, Default)]
pub struct EmptyQueues {
    /// The queues deleted, or with `remove` unset the ones that would be.
    pub deleted: Vec<QueueLocation>,
    /// The queues that held nothing and could not be deleted, each with
    /// why.
    pub failed: Vec<(QueueLocation, io::Error)>,
}

/// Deletes every named queue under `root` that no asqr watches and that
/// holds no file, or only lists them when `remove` is not set, and
/// returns them (`asqr queues delete --empty`). A queue's lock files,
/// `lock` and `drafts.lock`, and its `active` marker hold no session data
/// and do not count. A queue that cannot be locked at once, or holds
/// anything, stays.
///
/// Both locks are held while the queue goes, and the lock files are
/// removed while they are held, so a process that waits on one finds its
/// file gone and takes the lock anew on a fresh queue (ADR 85).
pub fn delete_empty_queues(root: &Path, remove: bool) -> io::Result<EmptyQueues> {
    let mut found = EmptyQueues::default();
    for summary in list_queues(root)? {
        let location = summary.location;
        // A queue that fails is named and the others go on: one unreadable
        // queue must not keep the person from deleting the rest.
        match delete_one_if_empty(&location, remove) {
            Ok(true) => found.deleted.push(location),
            Ok(false) => {}
            Err(error) => found.failed.push((location, error)),
        }
    }
    Ok(found)
}

/// Deletes the queue at `location` where it is a real directory that no
/// asqr watches and that holds nothing, or only says it would. Whether it
/// went, or would.
fn delete_one_if_empty(location: &QueueLocation, remove: bool) -> io::Result<bool> {
    // The default queue is listed before its first use. A link is no queue
    // directory, wherever it leads: opening it would follow it into
    // another directory. A watched queue is skipped by its lock below.
    if !std::fs::symlink_metadata(location.dir()).is_ok_and(|metadata| metadata.is_dir()) {
        return Ok(false);
    }
    let Some(_instance) = try_lock_queue(location)? else {
        return Ok(false);
    };
    let Ok(_drafts) = lock_drafts(location, 1) else {
        return Ok(false);
    };
    if !holds_nothing(location)? {
        return Ok(false);
    }
    if remove {
        remove_empty_queue_files(location)?;
    }
    Ok(true)
}

/// Removes the queue at `location`, which holds nothing and whose two
/// locks the caller holds: the four directories, `active` where it is
/// there, then the lock files while they are held, and the queue's
/// directory last (ADR 85).
fn remove_empty_queue_files(location: &QueueLocation) -> io::Result<()> {
    for dir in [
        location.kept_files(),
        location.inbox(),
        location.outbox(),
        location.drafts(),
        location.archive(),
    ] {
        remove_if_present(std::fs::remove_dir(dir))?;
    }
    // A queue made before the marker, or hidden, has no
    // `active`.
    remove_if_present(std::fs::remove_file(location.active_marker()))?;
    std::fs::remove_file(location.drafts_lock_file())?;
    std::fs::remove_file(location.lock_file())?;
    std::fs::remove_dir(location.dir())
}

/// Whether the queue at `location` holds no file but its lock files and
/// its `active` marker: its four directories are empty or missing, and
/// nothing else lies beside them.
fn holds_nothing(location: &QueueLocation) -> io::Result<bool> {
    let layout = ["inbox", "outbox", "drafts", "archive"];
    for entry in entries_if_present(location.dir())? {
        let name = entry.file_name();
        let name = name.to_str().unwrap_or_default();
        let empty_dir = layout.contains(&name)
            && entry.file_type()?.is_dir()
            && entries_if_present(&entry.path())?.iter().try_fold(
                true,
                |all, inside| -> io::Result<bool> {
                    Ok(all && is_empty_kept_dir(location, inside)?)
                },
            )?;
        if !empty_dir && !matches!(name, "lock" | "drafts.lock" | "active") {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether `entry` is the kept-files directory of the queue and empty. An
/// empty one is a trace of the last kept file's removal, not data.
fn is_empty_kept_dir(location: &QueueLocation, entry: &std::fs::DirEntry) -> io::Result<bool> {
    Ok(entry.path() == location.kept_files()
        && entry.file_type()?.is_dir()
        && entries_if_present(&entry.path())?.is_empty())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::queue::{drop_session, lock_queue, try_lock_queue};

    /// The named queue `name` under `root`, used once: its directories and
    /// both lock files exist, and no lock is held.
    fn used(root: &Path, name: &str) -> QueueLocation {
        let location = QueueLocation::named(root, name);
        location.create_layout().expect("layout");
        drop(lock_queue(&location, None).expect("locks"));
        drop(lock_drafts(&location, 1).expect("locks"));
        location
    }

    fn watch(location: &QueueLocation) -> QueueLock {
        lock_queue(location, None).expect("nobody else holds the queue")
    }

    #[test]
    fn a_directory_that_is_not_empty_at_the_removal_is_a_queue_in_use_again() {
        let not_empty = io::Error::from(io::ErrorKind::DirectoryNotEmpty);
        let denied = io::Error::from(io::ErrorKind::PermissionDenied);

        assert!(matches!(
            removal_failed(not_empty),
            DeleteEmptyError::NotEmpty
        ));
        assert!(matches!(removal_failed(denied), DeleteEmptyError::Io(_)));
    }

    #[test]
    fn quitting_deletes_a_watched_queue_that_holds_nothing() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "scratch");
        let lock = watch(&location);

        let deleted = delete_watched_if_empty(&location, lock);

        assert!(deleted.is_ok(), "{deleted:?}");
        assert!(!location.dir().exists());
        // The next use makes the queue again.
        drop_session(&location, "batch", b"{}", false).expect("drops into a new queue");
        assert!(location.inbox().join("batch.json").is_file());
    }

    #[test]
    fn an_empty_files_dir_counts_as_nothing_on_quit() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "scratch");
        std::fs::create_dir_all(location.kept_files()).expect("files dir");
        let lock = watch(&location);

        let deleted = delete_watched_if_empty(&location, lock);

        assert!(deleted.is_ok(), "{deleted:?}");
        assert!(!location.dir().exists());
    }

    #[test]
    fn quitting_keeps_a_queue_with_a_finished_session() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "old");
        let finished = location.archive().join("earlier.json");
        std::fs::write(&finished, "{}").expect("archive entry");
        let lock = watch(&location);

        let deleted = delete_watched_if_empty(&location, lock);

        assert!(
            matches!(deleted, Err(DeleteEmptyError::NotEmpty)),
            "{deleted:?}"
        );
        assert!(finished.is_file());
    }

    #[test]
    fn quitting_keeps_a_queue_where_a_session_waits() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "busy");
        let waiting = location.inbox().join("later.json");
        std::fs::write(&waiting, "{}").expect("session");
        let lock = watch(&location);

        let deleted = delete_watched_if_empty(&location, lock);

        assert!(
            matches!(deleted, Err(DeleteEmptyError::NotEmpty)),
            "{deleted:?}"
        );
        assert!(waiting.is_file());
    }

    #[test]
    fn quitting_keeps_a_queue_whose_drafts_lock_is_held() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "busy");
        let lock = watch(&location);
        let _arriving = lock_drafts(&location, 1).expect("drafts lock");

        let deleted = delete_watched_if_empty(&location, lock);

        assert!(
            matches!(deleted, Err(DeleteEmptyError::Busy)),
            "{deleted:?}"
        );
        assert!(location.lock_file().is_file());
        assert!(location.drafts_lock_file().is_file());
    }

    #[test]
    fn quitting_never_deletes_the_default_queue() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "default");
        let lock = watch(&location);

        let deleted = delete_watched_if_empty(&location, lock);

        assert!(
            matches!(deleted, Err(DeleteEmptyError::Default)),
            "{deleted:?}"
        );
        assert!(location.dir().is_dir());
    }

    #[test]
    fn quitting_never_deletes_the_default_queue_by_another_case() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let default = used(scratch.path(), "default");
        let upper = QueueLocation::named(scratch.path(), "Default");
        // macOS's filesystem ignores case by default, most Linux ones do
        // not; the test asks the one it runs on.
        let ignores_case = upper.dir().exists();
        let lock = watch(&upper);

        let deleted = delete_watched_if_empty(&upper, lock);

        if ignores_case {
            assert!(
                matches!(deleted, Err(DeleteEmptyError::Default)),
                "{deleted:?}"
            );
            assert!(default.dir().is_dir());
        } else {
            assert!(deleted.is_ok(), "{deleted:?}");
            assert!(!upper.dir().exists());
            assert!(default.dir().is_dir());
        }
    }

    #[test]
    fn quitting_never_deletes_a_dir_queue() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = QueueLocation::at(scratch.path().join("queue"));
        location.create_layout().expect("layout");
        let lock = watch(&location);

        let deleted = delete_watched_if_empty(&location, lock);

        assert!(matches!(deleted, Err(DeleteEmptyError::Dir)), "{deleted:?}");
        assert!(location.dir().is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn quitting_never_deletes_a_queue_directory_that_is_a_symbolic_link() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let target = QueueLocation::at(scratch.path().join("elsewhere"));
        target.create_layout().expect("layout");
        std::fs::create_dir_all(scratch.path().join("queues")).expect("queues dir");
        let linked = QueueLocation::named(scratch.path(), "linked");
        std::os::unix::fs::symlink(target.dir(), linked.dir()).expect("symlink");
        let lock = watch(&linked);

        let deleted = delete_watched_if_empty(&linked, lock);

        assert!(
            matches!(deleted, Err(DeleteEmptyError::Link)),
            "{deleted:?}"
        );
        assert!(linked.dir().symlink_metadata().expect("link").is_symlink());
        assert!(target.dir().is_dir());
        assert!(target.lock_file().is_file());
    }

    #[test]
    fn quitting_leaves_a_queue_made_again_under_it() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "scratch");
        let first = watch(&location);
        // The queue goes and another asqr makes it again and watches it.
        std::fs::remove_file(location.lock_file()).expect("lock file removed");
        let second = watch(&location);

        let deleted = delete_watched_if_empty(&location, first);

        assert!(
            matches!(deleted, Err(DeleteEmptyError::NotThere)),
            "{deleted:?}"
        );
        assert!(location.dir().is_dir());
        assert!(location.lock_file().is_file());
        assert!(
            try_lock_queue(&location).expect("tries").is_none(),
            "the second asqr still holds the queue"
        );
        drop(second);
    }

    #[test]
    fn backspace_deletes_an_empty_queue_nobody_watches() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "scratch");

        let deleted = delete_empty_queue_waiting(&location, &mut || {});

        assert!(deleted.is_ok(), "{deleted:?}");
        assert!(!location.dir().exists());
    }

    #[test]
    fn backspace_waits_out_a_look_at_the_queue_lock() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "scratch");
        // What `lock_holder` does: a shared lock, held for a moment.
        let probe = std::fs::File::open(location.lock_file()).expect("opens");
        probe.try_lock_shared().expect("shared lock");
        let mut probe = Some(probe);
        let mut waited = 0;

        let deleted = delete_empty_queue_waiting(&location, &mut || {
            waited += 1;
            probe.take();
        });

        assert!(deleted.is_ok(), "{deleted:?}");
        assert_eq!(waited, 1, "the first attempt met the look");
        assert!(!location.dir().exists());
    }

    #[test]
    fn backspace_names_itself_in_the_lock_file_while_it_waits() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "scratch");
        // The look at the lock file happens while the deletion waits for the
        // drafts lock it cannot get.
        let _arriving = lock_drafts(&location, 1).expect("drafts lock");

        let deleted = delete_empty_queue_waiting(&location, &mut || {});

        assert!(
            matches!(deleted, Err(DeleteEmptyError::Busy)),
            "{deleted:?}"
        );
        let text = std::fs::read_to_string(location.lock_file()).expect("lock file");
        assert!(
            text.contains(", running asqr to delete an empty queue"),
            "{text:?}"
        );
    }

    #[test]
    fn backspace_keeps_a_queue_another_asqr_watches() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "scratch");
        let _theirs = watch(&location);

        let deleted = delete_empty_queue_waiting(&location, &mut || {});

        assert!(
            matches!(deleted, Err(DeleteEmptyError::Held(_))),
            "{deleted:?}"
        );
        assert!(location.dir().is_dir());
    }

    #[test]
    fn backspace_keeps_a_queue_where_a_session_arrived() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "scratch");
        let waiting = location.inbox().join("later.json");
        std::fs::write(&waiting, "{}").expect("session");

        let deleted = delete_empty_queue_waiting(&location, &mut || {});

        assert!(
            matches!(deleted, Err(DeleteEmptyError::NotEmpty)),
            "{deleted:?}"
        );
        assert!(waiting.is_file());
    }

    #[test]
    fn backspace_keeps_a_busy_queue() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "scratch");
        let _arriving = lock_drafts(&location, 1).expect("drafts lock");

        let deleted = delete_empty_queue_waiting(&location, &mut || {});

        assert!(
            matches!(deleted, Err(DeleteEmptyError::Busy)),
            "{deleted:?}"
        );
        assert!(location.dir().is_dir());
    }

    #[test]
    fn backspace_on_a_queue_that_is_gone_creates_nothing() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = QueueLocation::named(scratch.path(), "scratch");

        let deleted = delete_empty_queue_waiting(&location, &mut || {});

        assert!(
            matches!(deleted, Err(DeleteEmptyError::NotThere)),
            "{deleted:?}"
        );
        assert!(!location.dir().exists());
    }

    #[test]
    fn backspace_on_a_default_queue_never_made_names_the_default() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = QueueLocation::named(scratch.path(), "default");

        let deleted = delete_empty_queue_waiting(&location, &mut || {});

        assert!(
            matches!(deleted, Err(DeleteEmptyError::Default)),
            "{deleted:?}"
        );
        assert!(!location.dir().exists());
    }

    #[test]
    fn backspace_on_a_file_where_a_queue_would_be_finds_no_queue() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = QueueLocation::named(scratch.path(), "odd");
        std::fs::create_dir_all(scratch.path().join("queues")).expect("queues dir");
        std::fs::write(location.dir(), "").expect("a file");

        let deleted = delete_empty_queue_waiting(&location, &mut || {});

        assert!(
            matches!(deleted, Err(DeleteEmptyError::NotThere)),
            "{deleted:?}"
        );
        assert!(location.dir().is_file());
    }

    #[cfg(unix)]
    #[test]
    fn backspace_names_a_queue_it_cannot_look_at_as_an_error() {
        use std::os::unix::fs::PermissionsExt;

        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "scratch");
        let queues = scratch.path().join("queues");
        std::fs::set_permissions(&queues, std::fs::Permissions::from_mode(0o000)).expect("closed");

        let deleted = delete_empty_queue_waiting(&location, &mut || {});

        std::fs::set_permissions(&queues, std::fs::Permissions::from_mode(0o755))
            .expect("opened again");
        assert!(
            matches!(deleted, Err(DeleteEmptyError::Io(_))),
            "{deleted:?}"
        );
        assert!(location.dir().is_dir());
    }

    #[test]
    fn a_drafts_lock_that_cannot_be_opened_is_an_error_not_a_busy_queue() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "scratch");
        std::fs::remove_file(location.drafts_lock_file()).expect("removed");
        std::fs::create_dir(location.drafts_lock_file()).expect("a directory in its place");

        let deleted = delete_empty_queue_waiting(&location, &mut || {});

        assert!(
            matches!(deleted, Err(DeleteEmptyError::Io(_))),
            "{deleted:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn backspace_never_deletes_through_a_symbolic_link() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let target = QueueLocation::at(scratch.path().join("elsewhere"));
        target.create_layout().expect("layout");
        std::fs::create_dir_all(scratch.path().join("queues")).expect("queues dir");
        let linked = QueueLocation::named(scratch.path(), "linked");
        std::os::unix::fs::symlink(target.dir(), linked.dir()).expect("symlink");

        let deleted = delete_empty_queue_waiting(&linked, &mut || {});

        assert!(
            matches!(deleted, Err(DeleteEmptyError::Link)),
            "{deleted:?}"
        );
        assert!(target.dir().is_dir());
    }

    // -----------------------------------------------------------------
    // Every queue that holds nothing at once
    // -----------------------------------------------------------------

    fn archive_file(location: &QueueLocation, name: &str) -> PathBuf {
        let path = location.archive().join(name);
        fs::write(&path, "{}").expect("written");
        path
    }

    /// Whether the tests run as root, which deletes in a directory whatever
    /// its mode, so a test that needs a refusal cannot make one.
    fn running_as_root() -> bool {
        let root = rustix::process::geteuid().is_root();
        if root {
            eprintln!("skipped: root writes wherever it likes");
        }
        root
    }

    #[cfg(unix)]
    #[test]
    fn a_link_named_default_to_an_empty_directory_is_skipped_and_its_target_stays() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let target = QueueLocation::at(scratch.path().join("elsewhere"));
        target.create_layout().expect("layout");
        fs::create_dir_all(scratch.path().join("queues")).expect("queues dir");
        std::os::unix::fs::symlink(target.dir(), scratch.path().join("queues/default"))
            .expect("symlink");
        let stray = used(scratch.path(), "asqr-todo");

        let found = delete_empty_queues(scratch.path(), true).expect("goes on");

        assert!(target.inbox().is_dir(), "the link's target is untouched");
        assert!(target.lock_file().exists() || target.dir().is_dir());
        assert_eq!(
            found.deleted,
            std::slice::from_ref(&stray),
            "the run goes on"
        );
        assert!(found.failed.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_queue_that_cannot_be_deleted_does_not_stop_the_others() {
        use std::os::unix::fs::PermissionsExt;

        if running_as_root() {
            return;
        }
        let scratch = tempfile::tempdir().expect("temp dir");
        let first = used(scratch.path(), "a-first");
        let stuck = used(scratch.path(), "b-stuck");
        let last = used(scratch.path(), "c-last");
        fs::set_permissions(stuck.dir(), fs::Permissions::from_mode(0o500)).expect("read-only");

        let found = delete_empty_queues(scratch.path(), true);
        fs::set_permissions(stuck.dir(), fs::Permissions::from_mode(0o755)).expect("writable");

        let found = found.expect("goes on past a queue it cannot delete");
        assert_eq!(found.deleted, [first.clone(), last.clone()]);
        assert!(!first.dir().exists() && !last.dir().exists());
        assert_eq!(found.failed.len(), 1);
        assert_eq!(found.failed[0].0, stuck);
        assert!(stuck.dir().is_dir());
    }

    #[test]
    fn deletes_a_queue_that_holds_nothing() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let stray = used(scratch.path(), "asqr-todo");

        let deleted = delete_empty_queues(scratch.path(), true)
            .expect("deletes")
            .deleted;

        assert_eq!(deleted, std::slice::from_ref(&stray));
        assert!(!stray.dir().exists());
    }

    #[test]
    fn an_empty_queue_with_the_active_marker_is_deleted() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let stray = used(scratch.path(), "asqr-todo");
        assert!(stray.active_marker().is_file(), "a use marks the queue");

        let deleted = delete_empty_queues(scratch.path(), true)
            .expect("deletes")
            .deleted;

        assert_eq!(deleted, std::slice::from_ref(&stray));
        assert!(!stray.dir().exists());
    }

    #[test]
    fn an_empty_queue_without_the_active_marker_is_still_deleted() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let stray = used(scratch.path(), "asqr-todo");
        fs::remove_file(stray.active_marker()).expect("hidden");

        let deleted = delete_empty_queues(scratch.path(), true)
            .expect("deletes")
            .deleted;

        assert_eq!(deleted, std::slice::from_ref(&stray));
        assert!(!stray.dir().exists());
    }

    #[test]
    fn a_hidden_queue_with_its_archive_stays() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let old = used(scratch.path(), "old");
        fs::remove_file(old.active_marker()).expect("hidden");
        let archived = archive_file(&old, "a.01M6BG39EPAPHYHPJX7F8YBCMZ.json");

        let deleted = delete_empty_queues(scratch.path(), true)
            .expect("deletes")
            .deleted;

        assert_eq!(deleted, Vec::<QueueLocation>::new());
        assert!(archived.is_file());
    }

    #[test]
    fn a_dry_run_lists_a_queue_that_holds_nothing_and_keeps_it() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let stray = used(scratch.path(), "asqr-todo");

        let listed = delete_empty_queues(scratch.path(), false)
            .expect("lists")
            .deleted;

        assert_eq!(listed, std::slice::from_ref(&stray));
        assert!(stray.inbox().is_dir());
    }

    #[test]
    fn a_queue_whose_only_trace_is_an_empty_files_dir_is_deleted_as_empty() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let stray = used(scratch.path(), "asqr-todo");
        fs::create_dir(stray.kept_files()).expect("files directory");

        let deleted = delete_empty_queues(scratch.path(), true)
            .expect("deletes")
            .deleted;

        assert_eq!(deleted, std::slice::from_ref(&stray));
        assert!(!stray.dir().exists());
    }

    #[test]
    fn a_files_dir_with_a_file_keeps_the_queue() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let work = used(scratch.path(), "work");
        fs::create_dir(work.kept_files()).expect("files directory");
        fs::write(work.kept_files().join("left.webp"), "").expect("written");

        let deleted = delete_empty_queues(scratch.path(), true)
            .expect("deletes")
            .deleted;

        assert_eq!(deleted, Vec::<QueueLocation>::new());
    }

    #[test]
    fn keeps_a_queue_with_any_file() {
        let scratch = tempfile::tempdir().expect("temp dir");
        for place in ["inbox", "outbox", "drafts", "archive", "."] {
            let location = used(scratch.path(), "work");
            let file = location.dir().join(place).join("left.json");
            fs::write(&file, "{}").expect("written");

            let deleted = delete_empty_queues(scratch.path(), true)
                .expect("deletes")
                .deleted;

            assert_eq!(deleted, Vec::<QueueLocation>::new(), "a file in {place}");
            fs::remove_file(&file).expect("removed again");
        }
    }

    #[test]
    fn keeps_a_watched_queue() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let watched = used(scratch.path(), "work");
        let _held = crate::queue::lock_queue(&watched, None).expect("locks");

        let deleted = delete_empty_queues(scratch.path(), true)
            .expect("deletes")
            .deleted;

        assert_eq!(deleted, Vec::<QueueLocation>::new());
        assert!(watched.inbox().is_dir());
    }

    #[test]
    fn keeps_a_queue_whose_drafts_lock_is_held() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let busy = used(scratch.path(), "work");
        let _held = lock_drafts(&busy, 1).expect("locks");

        let deleted = delete_empty_queues(scratch.path(), true)
            .expect("deletes")
            .deleted;

        assert_eq!(deleted, Vec::<QueueLocation>::new());
        assert!(busy.inbox().is_dir());
    }

    #[test]
    fn the_default_queue_before_its_first_use_is_no_deleted_queue() {
        let scratch = tempfile::tempdir().expect("temp dir");

        let deleted = delete_empty_queues(scratch.path(), true)
            .expect("deletes")
            .deleted;

        assert_eq!(deleted, Vec::<QueueLocation>::new());
        assert!(!scratch.path().join("queues").exists(), "nothing made");
    }

    #[test]
    fn a_drop_after_the_deletion_makes_the_queue_again() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "work");
        delete_empty_queues(scratch.path(), true).expect("deletes");

        crate::queue::drop_session(&location, "batch", b"{}", false).expect("dropped");

        assert!(location.inbox().join("batch.json").is_file());
    }
}
