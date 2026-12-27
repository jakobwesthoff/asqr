// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `asqr history prune` and `asqr history delete` (spec section 5.9).

mod common;

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use asqr::queue::{
    Archived, EntryKind, EntryName, Month, NewEntry, QueueLocation, add_entries, archive_name,
    bundle_path,
};
use common::{Sandbox, stderr, stdout};
use ulid::Ulid;

fn queue(sandbox: &Sandbox) -> QueueLocation {
    let location = QueueLocation::at(sandbox.queue_dir());
    location.create_layout().expect("layout");
    location
}

fn ago(days: u64) -> SystemTime {
    SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60)
}

fn ulid_at(time: SystemTime) -> Ulid {
    let millis = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("after the epoch")
        .as_millis() as u64;
    Ulid::from_parts(millis, 1)
}

/// A session archived loose `days` ago.
fn loose(location: &QueueLocation, id: &str, days: u64) -> PathBuf {
    let path = location
        .archive()
        .join(archive_name(id, ulid_at(ago(days)), Archived::Session));
    std::fs::write(&path, "{}").expect("written");
    path
}

/// The bundle of the month `days` ago, holding one session; its path.
fn bundle(location: &QueueLocation, days: u64) -> PathBuf {
    let ulid = ulid_at(ago(days));
    let month = Month::of(ulid);
    let name = EntryName {
        kind: EntryKind::Session,
        id: "a".to_owned(),
        ulid,
    };
    add_entries(
        location,
        month,
        &[NewEntry::named(name, b"{}".to_vec())],
        SystemTime::now(),
    )
    .expect("bundled");
    bundle_path(location, month)
}

fn count(sandbox: &Sandbox, dir: &str) -> usize {
    std::fs::read_dir(sandbox.queue_dir().join(dir))
        .expect("readable")
        .count()
}

#[test]
fn without_yes_prune_lists_what_it_would_remove_and_removes_nothing() {
    let sandbox = Sandbox::new();
    let location = queue(&sandbox);
    let entry = loose(&location, "old", 400);
    let zip = bundle(&location, 800);

    let output = sandbox
        .asqr_in_queue(&["history", "prune", "--older-than", "90d"])
        .output()
        .expect("runs");

    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let printed = stdout(&output);
    assert!(
        printed.contains(&format!("would remove {}\n", entry.display()))
            && printed.contains(&format!("would remove {}\n", zip.display())),
        "{printed}"
    );
    assert!(
        printed.ends_with("nothing was removed; run again with --yes to remove these\n"),
        "{printed}"
    );
    assert!(entry.exists() && zip.exists());
}

#[test]
fn with_yes_prune_removes_and_prints_what_it_removed() {
    let sandbox = Sandbox::new();
    let location = queue(&sandbox);
    let entry = loose(&location, "old", 400);
    let zip = bundle(&location, 800);
    let young = loose(&location, "young", 2);

    let output = sandbox
        .asqr_in_queue(&["history", "prune", "--older-than", "90d", "--yes"])
        .output()
        .expect("runs");

    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let printed = stdout(&output);
    assert!(
        printed.contains(&format!("removed {}\n", entry.display()))
            && printed.contains(&format!("removed {}\n", zip.display())),
        "{printed}"
    );
    assert!(!entry.exists() && !zip.exists());
    assert!(young.exists());
}

#[test]
fn a_dry_run_with_nothing_to_remove_says_so() {
    let sandbox = Sandbox::new();
    let location = queue(&sandbox);
    loose(&location, "young", 2);

    let output = sandbox
        .asqr_in_queue(&["history", "prune", "--older-than", "30d"])
        .output()
        .expect("runs");

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "nothing to remove\n");
}

#[test]
fn removing_nothing_prints_nothing() {
    let sandbox = Sandbox::new();
    let location = queue(&sandbox);
    loose(&location, "young", 2);

    let output = sandbox
        .asqr_in_queue(&["history", "prune", "--older-than", "30d", "--yes"])
        .output()
        .expect("runs");

    assert_eq!(stdout(&output), "");
    assert_eq!(count(&sandbox, "archive"), 1);
}

#[test]
fn the_outbox_is_never_pruned() {
    let sandbox = Sandbox::new();
    let location = queue(&sandbox);
    std::fs::write(location.outbox().join("old.json"), "{}").expect("written");

    sandbox
        .asqr_in_queue(&["history", "prune", "--older-than", "30d", "--yes"])
        .assert()
        .success();

    assert_eq!(count(&sandbox, "outbox"), 1);
}

#[test]
fn the_units_seconds_minutes_and_hours_are_usage_errors() {
    for age in ["30s", "90m", "12h"] {
        let output = Sandbox::new()
            .asqr_in_queue(&["history", "prune", "--older-than", age])
            .output()
            .expect("runs");

        assert_eq!(output.status.code(), Some(2), "{age}");
        assert!(
            stderr(&output).contains("d, w, mo or y"),
            "{}",
            stderr(&output)
        );
    }
}

#[test]
fn an_age_below_30_days_is_a_usage_error() {
    let output = Sandbox::new()
        .asqr_in_queue(&["history", "prune", "--older-than", "29d"])
        .output()
        .expect("runs");

    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("at least 30 days"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_malformed_age_is_a_usage_error() {
    let output = Sandbox::new()
        .asqr_in_queue(&["history", "prune", "--older-than", "soon"])
        .output()
        .expect("runs");

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn status_since_still_takes_hours_and_minutes() {
    let sandbox = Sandbox::new();
    queue(&sandbox);

    for age in ["2h", "30m", "45s"] {
        sandbox
            .asqr_in_queue(&["status", "--since", age])
            .assert()
            .success();
    }
}

#[test]
fn fails_when_the_archive_cannot_be_read() {
    let sandbox = Sandbox::new();
    queue(&sandbox);
    let archive = sandbox.queue_dir().join("archive");
    std::fs::remove_dir_all(&archive).expect("removed");
    std::fs::write(&archive, "not a directory").expect("written");

    let output = sandbox
        .asqr_in_queue(&["history", "prune", "--older-than", "30d"])
        .output()
        .expect("runs");

    assert_eq!(output.status.code(), Some(1));
}

// =========================================================
// One session
// =========================================================

fn reference_of(ulid: Ulid) -> String {
    let text = ulid.to_string();
    text[text.len() - 8..].to_owned()
}

/// A ULID `days` ago whose reference differs from every other day's.
fn distinct(days: u64) -> Ulid {
    let millis = ago(days)
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("after the epoch")
        .as_millis() as u64;
    Ulid::from_parts(millis, 0x1000_0000_0000 + u128::from(days) * 7919)
}

/// A session archived loose `days` ago; its path and reference.
fn loose_distinct(location: &QueueLocation, id: &str, days: u64) -> (PathBuf, String) {
    let ulid = distinct(days);
    let path = location
        .archive()
        .join(archive_name(id, ulid, Archived::Session));
    std::fs::write(&path, "{}").expect("written");
    (path, reference_of(ulid))
}

/// A bundle holding one session finished `days` ago; its path and the
/// session's reference.
fn bundle_distinct(location: &QueueLocation, days: u64) -> (PathBuf, String) {
    let ulid = distinct(days);
    let name = EntryName {
        kind: EntryKind::Session,
        id: "a".to_owned(),
        ulid,
    };
    add_entries(
        location,
        Month::of(ulid),
        &[NewEntry::named(name, b"{}".to_vec())],
        SystemTime::now(),
    )
    .expect("bundled");
    (bundle_path(location, Month::of(ulid)), reference_of(ulid))
}
/// `asqr history delete <args>` in the queue of `sandbox`.
fn delete_session(sandbox: &Sandbox, args: &[&str]) -> std::process::Output {
    sandbox
        .asqr_in_queue(&["history", "delete"])
        .args(args)
        .output()
        .expect("runs")
}

#[test]
fn delete_session_lists_what_it_would_remove_and_removes_nothing_without_yes() {
    let sandbox = Sandbox::new();
    let location = queue(&sandbox);
    let (path, reference) = loose_distinct(&location, "old", 3);

    let output = delete_session(&sandbox, &[&reference]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        format!(
            "would remove {}\nnothing was removed; run again with --yes to remove these\n",
            path.display()
        )
    );
    assert!(path.exists());
}

#[test]
fn delete_session_with_yes_removes_the_session_and_leaves_the_rest() {
    let sandbox = Sandbox::new();
    let location = queue(&sandbox);
    let (doomed, reference) = loose_distinct(&location, "old", 3);
    let (other, _) = loose_distinct(&location, "other", 5);

    let output = delete_session(&sandbox, &[&reference.to_lowercase(), "--yes"]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), format!("removed {}\n", doomed.display()));
    assert!(!doomed.exists() && other.exists());
}

#[test]
fn delete_session_rewrites_the_bundle_of_a_bundled_session() {
    let sandbox = Sandbox::new();
    let location = queue(&sandbox);
    let (path, reference) = bundle_distinct(&location, 60);

    let output = delete_session(&sandbox, &[&reference, "--yes"]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).starts_with("removed "),
        "{}",
        stdout(&output)
    );
    assert!(
        stdout(&output).contains("2026") || stdout(&output).contains(".zip"),
        "{}",
        stdout(&output)
    );
    assert!(!path.exists(), "the bundle held only that session");
}

#[test]
fn delete_session_with_a_reference_that_ends_nothing_says_so() {
    let sandbox = Sandbox::new();
    queue(&sandbox);

    let output = delete_session(&sandbox, &["ZZZZZZ", "--yes"]);

    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("no finished session ends in \"ZZZZZZ\""),
        "{}",
        stderr(&output)
    );
}

#[test]
fn delete_session_with_a_reference_that_ends_two_removes_nothing() {
    let sandbox = Sandbox::new();
    let location = queue(&sandbox);
    // Two sessions in one queue with the same last 30 bits.
    let first = Ulid::from_parts(1_788_000_000_000, 0x01_2345_6789);
    let second = Ulid::from_parts(1_788_000_100_000, 0x02_2345_6789);
    let paths: Vec<_> = [first, second]
        .iter()
        .map(|ulid| {
            let path = location
                .archive()
                .join(archive_name("x", *ulid, Archived::Session));
            std::fs::write(&path, "{}").expect("written");
            path
        })
        .collect();
    let shared = reference_of(first)[2..].to_owned();

    let output = delete_session(&sandbox, &[&shared, "--yes"]);

    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("ends 2 finished sessions"),
        "{}",
        stderr(&output)
    );
    assert!(paths.iter().all(|path| path.exists()));
}

#[test]
fn history_prune_and_history_delete_each_need_their_argument() {
    let sandbox = Sandbox::new();

    let no_age = sandbox
        .asqr_in_queue(&["history", "prune"])
        .output()
        .expect("runs");
    let no_reference = delete_session(&sandbox, &[]);

    assert_eq!(no_age.status.code(), Some(2));
    assert!(
        stderr(&no_age).contains("--older-than"),
        "{}",
        stderr(&no_age)
    );
    assert_eq!(no_reference.status.code(), Some(2));
    assert!(
        stderr(&no_reference).contains("<REF>"),
        "{}",
        stderr(&no_reference)
    );
}

/// An empty named queue `scratch` and a queue `work` with a month that is
/// old, both under the sandbox's data directory.
#[test]
fn history_prune_keeps_a_queue_that_holds_nothing() {
    let sandbox = Sandbox::new();
    let scratch = QueueLocation::named(&sandbox.data_dir(), "scratch");
    scratch.create_layout().expect("layout");
    let work = QueueLocation::named(&sandbox.data_dir(), "work");
    work.create_layout().expect("layout");
    let old = loose(&work, "old", 400);

    let output = sandbox
        .asqr()
        .args([
            "--queue",
            "work",
            "history",
            "prune",
            "--older-than",
            "90d",
            "--yes",
        ])
        .output()
        .expect("runs");

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!old.exists(), "the old month goes");
    assert!(
        scratch.dir().is_dir(),
        "an empty queue is no business of prune"
    );
}

/// The old cleanup commands are unknown to asqr, as any other command.
#[test]
fn the_old_cleanup_forms_are_unknown() {
    let sandbox = Sandbox::new();
    queue(&sandbox);

    for args in [
        vec!["compact"],
        vec!["prune", "--older-than", "90d"],
        vec!["prune", "--session", "abcdef"],
        vec!["history", "prune", "--session", "abcdef"],
    ] {
        let output = sandbox.asqr_in_queue(&args).output().expect("runs");

        assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
    }
}

#[test]
fn history_flags_before_a_subcommand_are_a_usage_error() {
    let sandbox = Sandbox::new();
    queue(&sandbox);

    for args in [
        vec!["history", "--json", "compact"],
        vec!["history", "--all", "prune", "--older-than", "30d"],
        vec!["history", "--limit", "3", "delete", "abcdef"],
    ] {
        let output = sandbox.asqr_in_queue(&args).output().expect("runs");

        assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
        assert_eq!(
            stderr(&output),
            "error: --json, --all, --limit and --since only apply to listing the history\n",
            "{args:?}"
        );
    }
}

#[test]
fn delete_session_in_a_busy_queue_is_an_error_and_removes_nothing() {
    let sandbox = Sandbox::new();
    let location = queue(&sandbox);
    let (path, reference) = loose_distinct(&location, "old", 3);
    let _held = asqr::queue::lock_drafts(&location, 1).expect("locks");

    let output = delete_session(&sandbox, &[&reference, "--yes"]);

    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).starts_with("error: cannot delete the session: "),
        "{}",
        stderr(&output)
    );
    assert!(path.exists());
}

#[test]
fn delete_session_refuses_while_a_bundle_cannot_be_read_and_names_it() {
    let sandbox = Sandbox::new();
    let location = queue(&sandbox);
    let (path, reference) = loose_distinct(&location, "old", 3);
    std::fs::write(location.archive().join("2019-01.zip"), "no zip").expect("written");

    let output = delete_session(&sandbox, &[&reference, "--yes"]);

    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output)
            .starts_with("error: cannot delete the session while a bundle cannot be read: "),
        "{}",
        stderr(&output)
    );
    assert!(
        stderr(&output).contains("2019-01.zip"),
        "{}",
        stderr(&output)
    );
    assert!(path.exists());
}

#[test]
fn the_delete_session_dry_run_refuses_while_a_bundle_cannot_be_read_too() {
    let sandbox = Sandbox::new();
    let location = queue(&sandbox);
    let (_, reference) = loose_distinct(&location, "old", 3);
    std::fs::write(location.archive().join("2019-01.zip"), "no zip").expect("written");

    let output = delete_session(&sandbox, &[&reference]);

    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).contains("2019-01.zip"),
        "{}",
        stderr(&output)
    );
    assert!(stdout(&output).is_empty(), "{}", stdout(&output));
}
