// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Deleting a named queue that holds nothing (spec sections 5.9 and 7.1,
//! ADR 114): as the asqr watching it quits, and on `backspace` in the queue
//! switcher and the start picker. Nothing in such a queue is data, so
//! nothing is lost; the next use makes the queue again.

use std::io;

use thiserror::Error;

use super::lock::{LOCK_ATTEMPTS, LOCK_RETRY, lock_queue_waiting};
use super::prune::{holds_nothing, remove_empty_queue_files};
use super::{DEFAULT_QUEUE, Holder, LockError, QueueLocation, QueueLock, lock_drafts};

/// Why a queue was not deleted.
#[derive(Debug, Error)]
pub enum DeleteError {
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
    /// watching it, or a command such as `asqr compact`, whose holder text
    /// names it.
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
pub const DELETION_PURPOSE: &str = "asqr to delete an empty queue";

/// Whether the queue at `location` holds nothing but its lock files and
/// `active`, as `asqr prune` counts it.
pub fn holds_nothing_now(location: &QueueLocation) -> io::Result<bool> {
    holds_nothing(location, &[])
}

/// Deletes `location`, the queue this process watches and holds `lock` of,
/// where it holds nothing. The lock goes with the directory.
pub fn delete_watched_if_empty(
    location: &QueueLocation,
    lock: QueueLock,
) -> Result<(), DeleteError> {
    refuse(location)?;
    // The queue may have been removed under this asqr and made again, maybe
    // for another asqr that holds its lock now. That queue is not this
    // asqr's to delete.
    if !lock.guards(location)? {
        return Err(DeleteError::NotThere);
    }
    delete_under_locks(location, lock)
}

/// Deletes `location`, a named queue no asqr watches, where it holds
/// nothing: `backspace` in the queue switcher and the start picker.
pub fn delete_empty_queue(location: &QueueLocation) -> Result<(), DeleteError> {
    delete_empty_queue_waiting(location, &mut || std::thread::sleep(LOCK_RETRY))
}

/// [`delete_empty_queue`] that calls `wait` between two attempts at the
/// queue lock, in place of sleeping: tests never sleep.
///
/// The queue lock is tried as long as a start tries it, since the look of
/// another asqr or of `asqr status` holds a shared lock for a moment and a
/// single attempt would read it as a watcher. Taking the lock makes the
/// queue's directory where `prune` removed it after the check above; the
/// queue then holds nothing and is deleted again, which is what the person
/// asked for.
fn delete_empty_queue_waiting(
    location: &QueueLocation,
    wait: &mut dyn FnMut(),
) -> Result<(), DeleteError> {
    refuse(location)?;
    let lock = match lock_queue_waiting(location, LOCK_ATTEMPTS, DELETION_PURPOSE, wait) {
        Ok(lock) => lock,
        Err(LockError::Held(holder)) => return Err(DeleteError::Held(holder)),
        Err(LockError::Io(error)) => return Err(error.into()),
    };
    delete_under_locks(location, lock)
}

/// The queues that are never deleted, in the order `asqr queues remove`
/// checks them. The name is looked at as given, since opening a path
/// follows a link.
fn refuse(location: &QueueLocation) -> Result<(), DeleteError> {
    let Some((_, root)) = location.name().zip(location.root()) else {
        return Err(DeleteError::Dir);
    };
    match std::fs::symlink_metadata(location.dir()) {
        Ok(metadata) if metadata.is_symlink() => return Err(DeleteError::Link),
        Ok(metadata) if metadata.is_dir() => {}
        // The default queue is listed before its first use, when it has no
        // directory yet.
        _ if location.is_default() => return Err(DeleteError::Default),
        Ok(_) => return Err(DeleteError::NotThere),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(DeleteError::NotThere);
        }
        Err(error) => return Err(error.into()),
    }
    if location.is_default() || location.same_queue(&QueueLocation::named(root, DEFAULT_QUEUE)) {
        return Err(DeleteError::Default);
    }
    Ok(())
}

/// Takes the drafts lock without waiting, looks at the queue again and
/// removes it, `queue` being the lock the caller holds. `asqr prune` takes
/// the same locks and counts the same way.
fn delete_under_locks(location: &QueueLocation, queue: QueueLock) -> Result<(), DeleteError> {
    let drafts = match lock_drafts(location, 1) {
        Ok(lock) => lock,
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Err(DeleteError::Busy),
        Err(error) => return Err(error.into()),
    };
    if !holds_nothing(location, &[])? {
        return Err(DeleteError::NotEmpty);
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
fn removal_failed(error: io::Error) -> DeleteError {
    if error.kind() == io::ErrorKind::DirectoryNotEmpty {
        DeleteError::NotEmpty
    } else {
        DeleteError::Io(error)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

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

        assert!(matches!(removal_failed(not_empty), DeleteError::NotEmpty));
        assert!(matches!(removal_failed(denied), DeleteError::Io(_)));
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

        assert!(matches!(deleted, Err(DeleteError::NotEmpty)), "{deleted:?}");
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

        assert!(matches!(deleted, Err(DeleteError::NotEmpty)), "{deleted:?}");
        assert!(waiting.is_file());
    }

    #[test]
    fn quitting_keeps_a_queue_whose_drafts_lock_is_held() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "busy");
        let lock = watch(&location);
        let _arriving = lock_drafts(&location, 1).expect("drafts lock");

        let deleted = delete_watched_if_empty(&location, lock);

        assert!(matches!(deleted, Err(DeleteError::Busy)), "{deleted:?}");
        assert!(location.lock_file().is_file());
        assert!(location.drafts_lock_file().is_file());
    }

    #[test]
    fn quitting_never_deletes_the_default_queue() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "default");
        let lock = watch(&location);

        let deleted = delete_watched_if_empty(&location, lock);

        assert!(matches!(deleted, Err(DeleteError::Default)), "{deleted:?}");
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
            assert!(matches!(deleted, Err(DeleteError::Default)), "{deleted:?}");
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

        assert!(matches!(deleted, Err(DeleteError::Dir)), "{deleted:?}");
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

        assert!(matches!(deleted, Err(DeleteError::Link)), "{deleted:?}");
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

        assert!(matches!(deleted, Err(DeleteError::NotThere)), "{deleted:?}");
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

        assert!(matches!(deleted, Err(DeleteError::Busy)), "{deleted:?}");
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

        assert!(matches!(deleted, Err(DeleteError::Held(_))), "{deleted:?}");
        assert!(location.dir().is_dir());
    }

    #[test]
    fn backspace_keeps_a_queue_where_a_session_arrived() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "scratch");
        let waiting = location.inbox().join("later.json");
        std::fs::write(&waiting, "{}").expect("session");

        let deleted = delete_empty_queue_waiting(&location, &mut || {});

        assert!(matches!(deleted, Err(DeleteError::NotEmpty)), "{deleted:?}");
        assert!(waiting.is_file());
    }

    #[test]
    fn backspace_keeps_a_busy_queue() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "scratch");
        let _arriving = lock_drafts(&location, 1).expect("drafts lock");

        let deleted = delete_empty_queue_waiting(&location, &mut || {});

        assert!(matches!(deleted, Err(DeleteError::Busy)), "{deleted:?}");
        assert!(location.dir().is_dir());
    }

    #[test]
    fn backspace_on_a_queue_that_is_gone_creates_nothing() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = QueueLocation::named(scratch.path(), "scratch");

        let deleted = delete_empty_queue_waiting(&location, &mut || {});

        assert!(matches!(deleted, Err(DeleteError::NotThere)), "{deleted:?}");
        assert!(!location.dir().exists());
    }

    #[test]
    fn backspace_on_a_default_queue_never_made_names_the_default() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = QueueLocation::named(scratch.path(), "default");

        let deleted = delete_empty_queue_waiting(&location, &mut || {});

        assert!(matches!(deleted, Err(DeleteError::Default)), "{deleted:?}");
        assert!(!location.dir().exists());
    }

    #[test]
    fn backspace_on_a_file_where_a_queue_would_be_finds_no_queue() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = QueueLocation::named(scratch.path(), "odd");
        std::fs::create_dir_all(scratch.path().join("queues")).expect("queues dir");
        std::fs::write(location.dir(), "").expect("a file");

        let deleted = delete_empty_queue_waiting(&location, &mut || {});

        assert!(matches!(deleted, Err(DeleteError::NotThere)), "{deleted:?}");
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
        assert!(matches!(deleted, Err(DeleteError::Io(_))), "{deleted:?}");
        assert!(location.dir().is_dir());
    }

    #[test]
    fn a_drafts_lock_that_cannot_be_opened_is_an_error_not_a_busy_queue() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let location = used(scratch.path(), "scratch");
        std::fs::remove_file(location.drafts_lock_file()).expect("removed");
        std::fs::create_dir(location.drafts_lock_file()).expect("a directory in its place");

        let deleted = delete_empty_queue_waiting(&location, &mut || {});

        assert!(matches!(deleted, Err(DeleteError::Io(_))), "{deleted:?}");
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

        assert!(matches!(deleted, Err(DeleteError::Link)), "{deleted:?}");
        assert!(target.dir().is_dir());
    }
}
