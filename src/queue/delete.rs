// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Deleting a named queue that holds nothing (spec sections 5.9 and 7.1,
//! ADR 114): as the asqr watching it quits. Nothing in such a queue is
//! data, so nothing is lost; the next use makes the queue again.

use std::io;

use thiserror::Error;

use super::prune::{holds_nothing, remove_empty_queue_files};
use super::{DEFAULT_QUEUE, QueueLocation, QueueLock, lock_drafts};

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

    /// The drafts lock is taken: something is arriving.
    #[error("the queue is busy")]
    Busy,

    /// Something arrived since the look, or the queue never was empty.
    #[error("the queue holds files")]
    NotEmpty,

    #[error(transparent)]
    Io(#[from] io::Error),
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
}
