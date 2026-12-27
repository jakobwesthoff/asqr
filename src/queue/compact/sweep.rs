// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sweep of loose kept files no session needs (spec section 5.9,
//! ADR 115). It runs at the end of the compaction and is the only place
//! where the compaction removes a loose `archive/files/<sha256>.<ext>`.
//!
//! A file stays while a loose session names it, while a bundled session names
//! it and its bundle holds no intact copy, and for a day after it was last
//! written. The bundles are read before the drafts lock, so no bundle read and
//! no hashing happen under it: a keep job that waits longer than its attempts
//! for the lock keeps no copies. That is safe because what the bundles need
//! only shrinks while the compaction holds the queue lock: no other compaction
//! adds entries, and `history prune` and `history delete` only drop bundles,
//! sessions and the files no other session of a bundle names through its
//! recorded `path`; the search of the raw bytes below only keeps more. A name
//! that was never judged against the bundles is therefore never removed.
//!
//! Under the drafts lock, the loose sessions are read again and the
//! files removed. The keep worker places a copy and writes the
//! recording that names it under the same lock, so the sweep never sees
//! a copy whose recording is still to come. The age protects no such
//! copy, since placing a copy over an identical file keeps that file's
//! old modification time; it is a margin for a file written outside the
//! lock protocol. A copy tool that keeps the old modification time is not
//! covered by it.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;
use std::time::SystemTime;

use super::{CompactReport, Problem};
use crate::keep::record::{is_kept_name, kept_file_names};
use crate::queue::{
    Archived, BundleError, BundleReader, EntryKind, Probed, QueueLocation, STALE_TEMP_AGE,
    entries_if_present, list_months, lock_drafts, parse_archive_name, probe, read_if_present,
};

/// Where the sweep is, for a test to act at that moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SweepStep<'a> {
    /// The months that have a bundle are listed, none is read yet.
    MonthsListed,
    /// What may go is judged, and the drafts lock is not taken yet.
    Judged,
    /// The file is about to be removed, under the drafts lock.
    Removing(&'a Path),
}

pub(super) fn sweep_unneeded_kept_files(
    location: &QueueLocation,
    now: SystemTime,
    lock_attempts: u32,
    report: &mut CompactReport,
) {
    sweep_unneeded_kept_files_with(location, now, lock_attempts, report, &mut |_| {});
}

/// [`sweep_unneeded_kept_files`] that calls `step` at each [`SweepStep`].
pub(super) fn sweep_unneeded_kept_files_with(
    location: &QueueLocation,
    now: SystemTime,
    lock_attempts: u32,
    report: &mut CompactReport,
    step: &mut dyn FnMut(SweepStep<'_>),
) {
    // The age after which the compaction also removes a writer's temp
    // files.
    let limit = now
        .checked_sub(STALE_TEMP_AGE)
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let judged = match judge(location, limit, step) {
        Ok(Some(judged)) => judged,
        Ok(None) => return,
        Err(reason) => return stays(report, reason),
    };
    step(SweepStep::Judged);
    let _lock = match lock_drafts(location, lock_attempts) {
        Ok(lock) => lock,
        Err(error) => return stays(report, error.to_string()),
    };
    // Judged again under the lock: a file can have been written again, or
    // a loose session can name it, since the look above.
    let going = match aged_kept_files(location, limit).and_then(|aged| {
        // Only what the look above judged is searched for: the files
        // that came since are never removed, so they need no search.
        let candidates: BTreeSet<String> = aged.intersection(&judged.going).cloned().collect();
        let named = names_in_loose_sessions(location, &candidates)?;
        Ok(candidates.difference(&named).cloned().collect::<Vec<_>>())
    }) {
        Ok(going) => going,
        Err(reason) => return stays(report, reason),
    };
    for name in going {
        let path = location.kept_files().join(&name);
        step(SweepStep::Removing(&path));
        match std::fs::remove_file(&path) {
            Ok(()) if judged.in_bundles.contains(&name) => report.removed_bundled.push(name),
            Ok(()) => report.removed_unshown.push(name),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => report.problems.push(Problem {
                month: None,
                text: format!("cannot remove {}: {error}", path.display()),
            }),
        }
    }
}

/// What the look before the lock found may go.
struct Judged {
    /// The aged loose kept files that no session needed.
    going: BTreeSet<String>,
    /// The names among them that a bundled session names.
    in_bundles: BTreeSet<String>,
}

/// Judges without the drafts lock which aged loose kept files no session
/// needs; `None` when none.
fn judge(
    location: &QueueLocation,
    limit: SystemTime,
    step: &mut dyn FnMut(SweepStep<'_>),
) -> Result<Option<Judged>, String> {
    let aged = aged_kept_files(location, limit)?;
    if aged.is_empty() {
        return Ok(None);
    }
    let named = names_in_loose_sessions(location, &aged)?;
    let mut going: BTreeSet<String> = aged.difference(&named).cloned().collect();
    let archive = location.archive();
    let months = list_months(location)
        .map_err(|error| format!("cannot list {}: {error}", archive.display()))?;
    step(SweepStep::MonthsListed);
    let mut in_bundles = BTreeSet::new();
    for month in months {
        // The bundles are read only for a file no session has claimed yet;
        // once none is left, nothing goes.
        if going.is_empty() {
            return Ok(None);
        }
        let mut reader = match BundleReader::open(location, month) {
            Ok(reader) => reader,
            // A history prune removed it since the listing; it needs nothing. A
            // link to nothing is no such bundle: it may stand for one.
            Err(BundleError::Io { path, source })
                if source.kind() == io::ErrorKind::NotFound && is_gone(&path) =>
            {
                continue;
            }
            Err(error) => return Err(error.to_string()),
        };
        let mut here = BTreeSet::new();
        for entry in reader.entries().map_err(|error| error.to_string())? {
            if entry
                .parsed
                .as_ref()
                .is_some_and(|name| name.kind == EntryKind::Session)
            {
                let bytes = reader
                    .read(&entry.name)
                    .map_err(|error| error.to_string())?;
                here.extend(names_in(&bytes, &going));
            }
        }
        if here.is_empty() {
            continue;
        }
        let here: Vec<String> = here.into_iter().collect();
        let probed = probe(location, month, &here).map_err(|error| error.to_string())?;
        for (name, probed) in here.iter().zip(probed) {
            in_bundles.insert(name.clone());
            if probed != Probed::Matches {
                going.remove(name);
            }
        }
    }
    if going.is_empty() {
        return Ok(None);
    }
    Ok(Some(Judged { going, in_bundles }))
}

/// The loose kept files last modified before `limit`, by name. Only
/// regular files under a kept file's name count; the metadata of a link is
/// the link's own, so a link stays too.
fn aged_kept_files(
    location: &QueueLocation,
    limit: SystemTime,
) -> Result<BTreeSet<String>, String> {
    let dir = location.kept_files();
    let entries = entries_if_present(&dir)
        .map_err(|error| format!("cannot list {}: {error}", dir.display()))?;
    Ok(entries
        .iter()
        .filter(|entry| {
            entry.metadata().is_ok_and(|metadata| {
                metadata.is_file() && metadata.modified().is_ok_and(|modified| modified < limit)
            })
        })
        .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
        .filter(|name| is_kept_name(name))
        .collect())
}

/// The names of `candidates` that a loose archived session names. A
/// session that cannot be read may name any file, so that is an error.
fn names_in_loose_sessions(
    location: &QueueLocation,
    candidates: &BTreeSet<String>,
) -> Result<BTreeSet<String>, String> {
    let archive = location.archive();
    let entries = entries_if_present(&archive)
        .map_err(|error| format!("cannot list {}: {error}", archive.display()))?;
    let mut named = BTreeSet::new();
    for entry in entries {
        let path = entry.path();
        let is_session = entry
            .file_name()
            .to_str()
            .and_then(parse_archive_name)
            .is_some_and(|parsed| parsed.kind == Archived::Session);
        if !is_session {
            continue;
        }
        match read_if_present(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?
        {
            Some(bytes) => named.extend(names_in(&bytes, candidates)),
            // Gone since the listing, which is no problem; a link to
            // nothing may stand for a session that names any file.
            None if !is_gone(&path) => {
                return Err(format!(
                    "cannot read {}: it links to nothing",
                    path.display()
                ));
            }
            None => {}
        }
    }
    Ok(named)
}

/// The names of `candidates` the session `bytes` names: through a `path`
/// asqr records, or anywhere in its bytes as `files/<name>`. The byte
/// search keeps a file a session names in a place this asqr does not
/// read, such as one a later format adds, or in a file that is no JSON. A
/// longer name that starts with a candidate's matches as well, which only
/// keeps more.
///
/// The bytes are read once, whatever the number of candidates: each
/// `files/` followed by 64 hex digits and a dot is looked up among the
/// candidates of that hash.
pub(super) fn names_in(bytes: &[u8], candidates: &BTreeSet<String>) -> BTreeSet<String> {
    const PREFIX: &[u8] = b"files/";
    let mut named: BTreeSet<String> = kept_file_names(bytes)
        .into_iter()
        .filter(|name| candidates.contains(name))
        .collect();
    for (at, window) in bytes.windows(PREFIX.len()).enumerate() {
        if window != PREFIX {
            continue;
        }
        let after = &bytes[at + PREFIX.len()..];
        let Some((hash, rest)) = after.split_at_checked(64) else {
            continue;
        };
        let is_hash = hash
            .iter()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        let Some(extension) = rest.strip_prefix(b".").filter(|_| is_hash) else {
            continue;
        };
        // Everything alphanumeric after the dot, so a longer name matches
        // the candidate it starts with.
        let length = extension
            .iter()
            .take_while(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'z'))
            .count();
        // The hash is hex, so these are ASCII and the conversion is exact.
        let start = format!("{}.", String::from_utf8_lossy(hash));
        let text = format!("{start}{}", String::from_utf8_lossy(&extension[..length]));
        named.extend(
            candidates
                .range(start.clone()..)
                .take_while(|name| name.starts_with(&start))
                .filter(|name| text.starts_with(name.as_str()))
                .cloned(),
        );
    }
    named
}

/// Whether nothing at all is at `path`, not even a link to nothing.
fn is_gone(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
}

/// The sweep stopped and removed nothing, for `reason`.
fn stays(report: &mut CompactReport, reason: String) {
    report.problems.push(Problem {
        month: None,
        text: format!("loose kept files stay: {reason}"),
    });
}
