// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Deleting a named queue with all its history (spec section 5.11, ADR
//! 116): its sessions, results, drafts, month bundles and kept files. Only
//! `asqr queues delete <name>` does it, by a name the person typed.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use thiserror::Error;
use ulid::Ulid;

use super::hide::reject_all;
use super::lock::LOCK_ATTEMPTS;
use super::names::entries_if_present;
use super::{
    Gate, Holder, LockError, QueueDir, QueueLocation, Rejection, Step, Stopped, lock_drafts,
    lock_queue_for, scan_inbox,
};
use crate::keep::record::is_kept_name;

/// What the lock file says while a deletion holds the queue lock.
pub const QUEUE_DELETION_PURPOSE: &str = "asqr queues delete";

/// How long a deletion that rejected sessions keeps the queue, with their
/// rejected results in the outbox, before it deletes it. A `wait` polls the
/// outbox five times meanwhile and ends with 10. The pause stays below the
/// 2 seconds an `ask` waits for the drafts lock, so an `ask` meanwhile goes
/// on onto a queue made again, unless the rejections before the pause take
/// the rest of that time.
pub const REJECTED_GRACE: Duration = Duration::from_secs(1);

/// How old a `.deleting-*` directory must be before a deletion counts it as
/// left over from one that was interrupted: a walk takes seconds, so an hour
/// never meets one still running.
pub const LEFTOVER_AGE: Duration = Duration::from_secs(60 * 60);

/// What a queue holds, as `queues delete` lists it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QueueContents {
    /// The sum of the lengths of every regular file but `lock`,
    /// `drafts.lock` and `active`; a link adds nothing.
    pub bytes: u64,
    /// Ids of the sessions waiting in the inbox, sorted.
    pub waiting: Vec<String>,
    /// Ids of the results in the outbox, sorted. asqr records no read
    /// state, so any of them may be one an agent has not fetched yet.
    pub results: Vec<String>,
    pub archive_files: usize,
    pub bundles: usize,
    pub kept_files: usize,
    pub drafts: usize,
    /// Anything else but `lock`, `drafts.lock` and `active`.
    pub other_files: usize,
}

/// A directory an interrupted deletion left under `queues/`.
#[derive(Debug)]
pub struct Leftover {
    pub path: PathBuf,
    pub bytes: u64,
    /// Younger than [`LEFTOVER_AGE`]: maybe still being deleted.
    pub recent: bool,
    /// What removing it came to: `None` where nothing was tried, the
    /// outcome otherwise.
    pub removed: Option<io::Result<()>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deletion {
    /// Without `yes`: what the queue holds; nothing changed.
    Listed(QueueContents),
    /// The queue is gone from its path. With `force`, the sessions that
    /// waited in it are in `rejected`.
    Done {
        contents: QueueContents,
        rejected: Vec<Rejection>,
    },
    /// The default queue before its first use: it has no directory, though
    /// `asqr queues` lists it.
    NothingYet,
}

#[derive(Debug, Error)]
pub enum DeleteQueueError {
    #[error("no such queue")]
    NotThere,

    #[error("the queue is a symbolic link")]
    Link,

    /// Another process holds the queue lock: an asqr watching the queue, or
    /// a command, whose holder text says so.
    #[error("the queue is held ({})", .0.text)]
    Held(Holder),

    #[error("the queue is busy")]
    Busy,

    /// Sessions wait in the queue, and `force` was not given.
    #[error("{0} sessions wait in the queue")]
    Waiting(usize),

    /// `force` stopped at a session; nothing was deleted.
    #[error("cannot reject session {}: {}", .0.id, .0.error)]
    Stopped(Stopped),

    /// The queue could not leave its path, so it stays whole. With `force`,
    /// the sessions in `rejected` are rejected already.
    #[error("{error}")]
    NotRenamed {
        error: io::Error,
        rejected: Vec<Rejection>,
    },

    /// The queue left its path, but the renamed tree at `left` could not be
    /// deleted. With `force`, the sessions in `rejected` are rejected
    /// already.
    #[error("{error}")]
    Partly {
        left: PathBuf,
        error: io::Error,
        rejected: Vec<Rejection>,
    },

    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Deletes the named queue at `location` with everything in it, or with
/// `yes` unset only says what it holds. With `force`, the sessions waiting
/// in it are rejected first; without it, a queue in which a session waits
/// is refused.
pub fn delete_queue(
    location: &QueueLocation,
    force: bool,
    yes: bool,
) -> Result<Deletion, DeleteQueueError> {
    delete_queue_with(
        location,
        force,
        yes,
        Gate {
            attempts: LOCK_ATTEMPTS,
            ..Gate::default()
        },
        &mut std::thread::sleep,
        &mut |_| {},
    )
}

/// [`delete_queue`] with the drafts lock taken and observed through `gate`,
/// the grace after a rejection given to `pause`, and `walk` called with the
/// renamed tree before it is deleted. `Step::Checked` comes once after the
/// look at the inbox, and with `force` once more for each session after the
/// look at its result.
pub fn delete_queue_with(
    location: &QueueLocation,
    force: bool,
    yes: bool,
    gate: Gate<'_>,
    pause: &mut dyn FnMut(Duration),
    walk: &mut dyn FnMut(&Path),
) -> Result<Deletion, DeleteQueueError> {
    let Some((name, queues)) = location.name().zip(location.dir().parent()) else {
        // Only named queues are deleted; a `--dir` queue is the person's own
        // directory.
        return Err(DeleteQueueError::NotThere);
    };
    // The name as given, before anything else: see [`QueueDir`].
    match location.dir_kind() {
        Ok(QueueDir::Link) => return Err(DeleteQueueError::Link),
        Ok(QueueDir::Directory) => {}
        // The default queue is listed before its first use, when it has no
        // directory yet. Only a look that finds nothing says so: a look that
        // failed does not know.
        Ok(QueueDir::Missing) if location.is_default() => return Ok(Deletion::NothingYet),
        Ok(QueueDir::Missing | QueueDir::Other) => return Err(DeleteQueueError::NotThere),
        Err(error) => return Err(error.into()),
    }

    // Both locks are held from the look at the inbox until the queue has
    // left its path, so an `ask` (drafts lock) or an asqr that starts on the
    // queue (queue lock) comes either before the look and is seen, or after
    // the rename and makes a new queue at the path.
    let queue_lock = match lock_queue_for(location, LOCK_ATTEMPTS, QUEUE_DELETION_PURPOSE) {
        Ok(lock) => lock,
        Err(LockError::Held(holder)) => return Err(DeleteQueueError::Held(holder)),
        Err(LockError::Io(error)) => return Err(error.into()),
    };
    // The count only feeds the output line. Under the queue lock alone it
    // keeps every asqr and every compaction out, and it leaves an `ask`
    // waiting for the drafts lock no longer than the lock itself takes.
    let counted_early = if yes { Some(survey(location)?) } else { None };
    let Gate { attempts, mut step } = gate;
    let drafts_lock = match lock_drafts(location, attempts) {
        Ok(lock) => lock,
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
            return Err(DeleteQueueError::Busy);
        }
        Err(error) => return Err(error.into()),
    };
    let waiting = scan_inbox(location)?.sessions;
    step(Step::Checked);
    // The first look came before the locks. A link swapped in since would
    // have the rejections and the rename act on the wrong directory.
    match location.dir_kind()? {
        QueueDir::Directory => {}
        QueueDir::Link => return Err(DeleteQueueError::Link),
        QueueDir::Missing | QueueDir::Other => return Err(DeleteQueueError::NotThere),
    }
    let contents = match counted_early {
        Some(contents) => contents,
        None => return Ok(Deletion::Listed(survey(location)?)),
    };
    if !waiting.is_empty() && !force {
        return Err(DeleteQueueError::Waiting(waiting.len()));
    }

    let reason = format!("the person deleted queue {name} while this session waited in it");
    let rejected =
        reject_all(location, &waiting, &reason, &mut step).map_err(DeleteQueueError::Stopped)?;
    if !rejected.is_empty() {
        // The rejected results are in the outbox for this long, so a `wait`
        // that is polling reads one and ends with 10 instead of finding
        // nothing.
        pause(REJECTED_GRACE);
    }

    // The queue leaves its path in one step. An `ask` or a start that comes
    // now makes a new queue at the path, and nobody sees this one half
    // deleted: `list_queues`, `history --all` and the switcher skip a name
    // that starts with `.`. The name fits the usual 255 bytes: a queue name
    // of at most 200 bytes, `.deleting-`, `-` and a 26-character ULID make
    // 237.
    let gone = queues.join(format!(".deleting-{name}-{}", Ulid::generate()));
    if let Err(error) = std::fs::rename(location.dir(), &gone) {
        return Err(DeleteQueueError::NotRenamed { error, rejected });
    }
    // A process that waits on either lock finds that the path names another
    // file now, and takes the lock anew on a fresh queue.
    drop(drafts_lock);
    drop(queue_lock);

    walk(&gone);
    // A concurrent sweep may have removed the tree meanwhile, which leaves
    // nothing to delete by hand.
    let left_over = |error: &io::Error| {
        error.kind() != io::ErrorKind::NotFound && std::fs::symlink_metadata(&gone).is_ok()
    };
    if let Err(error) = std::fs::remove_dir_all(&gone)
        && left_over(&error)
    {
        return Err(DeleteQueueError::Partly {
            left: gone,
            error,
            rejected,
        });
    }
    tracing::info!(
        queue = name,
        forced = force,
        rejected = rejected.len(),
        "deleted the queue"
    );
    Ok(Deletion::Done { contents, rejected })
}

// =========================================================================
// What a queue holds
// =========================================================================

/// The files of the queue at `location`, counted for the listing. The
/// walk goes into every directory and follows no link, so a link counts as
/// a file of its place and adds no bytes.
fn survey(location: &QueueLocation) -> io::Result<QueueContents> {
    let mut contents = QueueContents::default();
    let waiting: Vec<String> = scan_inbox(location)?
        .sessions
        .into_iter()
        .map(|session| session.id)
        .collect();
    count_dir(location.dir(), &mut Vec::new(), &waiting, &mut contents)?;
    contents.waiting = waiting;
    contents.waiting.sort();
    contents.results.sort();
    Ok(contents)
}

/// Counts what lies in `dir`, which sits at `place` below the queue's
/// directory.
fn count_dir(
    dir: &Path,
    place: &mut Vec<String>,
    waiting: &[String],
    contents: &mut QueueContents,
) -> io::Result<()> {
    for entry in entries_if_present(dir)? {
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            place.push(name);
            count_dir(&entry.path(), place, waiting, contents)?;
            place.pop();
            continue;
        }
        // The lock files and the marker are the queue's own, no data.
        if place.is_empty() && matches!(name.as_str(), "lock" | "drafts.lock" | "active") {
            continue;
        }
        if kind.is_file() {
            // A link adds nothing: its target is not the queue's.
            // A file gone since the listing is no part of what the queue
            // holds. No seam reaches the moment between the two calls.
            match entry.metadata() {
                Ok(metadata) => contents.bytes += metadata.len(),
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            }
        }
        let place: Vec<&str> = place.iter().map(String::as_str).collect();
        match (place.as_slice(), name.as_str()) {
            (["inbox"], file) if waiting.iter().any(|id| file == format!("{id}.json")) => {}
            (["outbox"], file) if file.ends_with(".json") => {
                contents
                    .results
                    .push(file.trim_end_matches(".json").to_owned());
            }
            (["archive"], file) if file.ends_with(".json") => contents.archive_files += 1,
            (["archive"], file) if file.ends_with(".zip") => contents.bundles += 1,
            (["archive", "files"], file) if is_kept_name(file) => contents.kept_files += 1,
            (["drafts"], file) if file.ends_with(".json") => contents.drafts += 1,
            _ => contents.other_files += 1,
        }
    }
    Ok(())
}

/// The bytes of the regular files below `dir`, as far as they can be read.
fn tree_bytes(dir: &Path) -> u64 {
    entries_if_present(dir)
        .unwrap_or_default()
        .iter()
        .fold(0, |sum, entry| {
            sum + match entry.file_type() {
                Ok(kind) if kind.is_dir() => tree_bytes(&entry.path()),
                Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |metadata| metadata.len()),
                _ => 0,
            }
        })
}

// =========================================================================
// Leftovers of an interrupted deletion
// =========================================================================

/// Lists the directories an interrupted deletion left under `root`'s
/// `queues/`, and with `remove` deletes those older than [`LEFTOVER_AGE`]
/// without any lock: nothing else opens such a path. Only reading `queues/`
/// can fail the call.
pub fn sweep_leftovers(root: &Path, remove: bool, now: SystemTime) -> io::Result<Vec<Leftover>> {
    let mut found = Vec::new();
    for entry in entries_if_present(&root.join("queues"))? {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(began) = name
            .strip_prefix(".deleting-")
            .and_then(|rest| rest.rsplit_once('-'))
            .and_then(|(_, ulid)| Ulid::from_string(ulid).ok())
            .map(|ulid| ulid.datetime())
        else {
            continue;
        };
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let path = entry.path();
        let recent = now.duration_since(began).unwrap_or_default() < LEFTOVER_AGE;
        let bytes = tree_bytes(&path);
        let removed = (remove && !recent).then(|| std::fs::remove_dir_all(&path));
        if let Some(Ok(())) = removed {
            tracing::info!(path = %path.display(), "deleted a leftover of an interrupted deletion");
        }
        found.push(Leftover {
            path,
            bytes,
            recent,
            removed,
        });
    }
    found.sort_by(|first, second| first.path.cmp(&second.path));
    Ok(found)
}

#[cfg(test)]
mod tests;
