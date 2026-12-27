// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Result and draft files (spec sections 4.1 and 4.3). A draft is a result
//! in progress: the same shape with the status `draft`, so restoring and
//! finishing work on one type.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::FORMAT_VERSION;

/// The file asqr writes into the outbox when a session is finished, or into
/// `drafts/` while it is being answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SessionResult {
    /// The format version, `2`.
    #[schemars(extend("const" = FORMAT_VERSION))]
    pub asqr: u32,

    pub id: String,

    pub status: Status,

    /// When the session was finished, as RFC 3339 with the offset. Absent in
    /// drafts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submitted_at: Option<String>,

    /// The SHA-256 of the session file's bytes as read from the inbox. It
    /// ties the result to one version of a session that may have been
    /// replaced, and lets recovery tell an interrupted finish from a new
    /// session under the same id (spec section 5.7). Absent in drafts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_sha256: Option<String>,

    /// The person's note to the whole session, given on the review tab. A
    /// submitted or cancelled result carries it; a draft keeps it as typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,

    /// Why the person rejected the session, if they said so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,

    /// What is wrong with an invalid session file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,

    /// The question the cursor was on, so a restored draft continues there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<String>,

    /// A submitted result holds every question once, in session order,
    /// apart from info items: an info item takes no answer and appears only
    /// with a note. A cancelled result holds only the questions with an
    /// answer, an untouched default included, or a note, in session order.
    /// An error result and a withdrawn result hold none.
    #[serde(default)]
    pub answers: Vec<Answer>,

    /// A withdrawn result's unsent draft: what the person had answered and
    /// noted when the asker withdrew the session. These are no decisions,
    /// as the person never sent them. `asqr ask --replaces` carries what
    /// fits over into the replacement session itself. Absent when the
    /// person had entered nothing it can carry, such as only a cleared
    /// default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<UnsentDraft>,

    /// Drafts only: the session whose draft asqr carried over into this one
    /// when the asker replaced that session (spec section 4.3). The TUI
    /// says so in the session header. A result never carries it, so the
    /// result schema leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub carried_from: Option<CarriedFrom>,
}

/// The session a draft was carried over from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CarriedFrom {
    pub id: String,

    /// The title of that session, where it had one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// The answers and the note of a draft that was never sent, as the `draft`
/// field of a withdrawn result carries them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct UnsentDraft {
    /// The person's note to the whole session, trimmed; absent when blank.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,

    /// The questions the person answered or noted, in session order and in
    /// the shape of a submitted result. An untouched default is the
    /// asker's preset, not the person's answer, and is left out.
    #[serde(default)]
    pub answers: Vec<Answer>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// The person submitted, possibly with skipped questions.
    Submitted,
    /// The person rejected the whole session.
    Cancelled,
    /// The session file was invalid.
    Error,
    /// The asker withdrew the session.
    Withdrawn,
    /// Answers in progress; never found in the outbox.
    Draft,
}

/// The answer to one question. Which fields appear depends on the question
/// kind and the answer state (spec section 4.2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Answer {
    pub question: String,

    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub selected: Vec<String>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<String>,

    /// Drafts only: on a `single`, the own text stays typed but is not the
    /// pick, so it answers nothing (spec section 4.3). A result never
    /// carries it, so the result schema leaves it out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[schemars(skip)]
    pub custom_unpicked: bool,

    /// Drafts only: the person changed the question and left no
    /// selection, typed text that is not blank or note that is not blank
    /// in it, as when they clear its default. It counts as having started
    /// on the question (spec section 4.3). A result never carries it, so
    /// the result schema leaves it out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[schemars(skip)]
    pub cleared: bool,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,

    /// The selection is the question's default and the person never edited
    /// the question.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub defaulted: bool,

    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub skipped: bool,
}

impl Answer {
    /// An empty answer to `question`, to fill in with struct update syntax.
    pub fn new(question: impl Into<String>) -> Self {
        Answer {
            question: question.into(),
            ..Answer::default()
        }
    }

    pub fn skipped(question: impl Into<String>) -> Self {
        Answer {
            skipped: true,
            ..Answer::new(question)
        }
    }
}

impl SessionResult {
    fn finished(id: &str, status: Status, session_sha256: &str, submitted_at: &str) -> Self {
        SessionResult {
            asqr: FORMAT_VERSION,
            id: id.to_owned(),
            status,
            submitted_at: Some(submitted_at.to_owned()),
            session_sha256: Some(session_sha256.to_owned()),
            note: None,
            reason: None,
            error: None,
            current: None,
            answers: Vec::new(),
            draft: None,
            carried_from: None,
        }
    }

    /// `answers` holds every question of the session once, in session order,
    /// and an info item only with a note (see [`super::result_answers`]);
    /// `note` is the person's note to the whole session.
    pub fn submitted(
        id: &str,
        session_sha256: &str,
        submitted_at: &str,
        note: Option<String>,
        answers: Vec<Answer>,
    ) -> Self {
        SessionResult {
            note,
            answers,
            ..Self::finished(id, Status::Submitted, session_sha256, submitted_at)
        }
    }

    /// `note` is the person's note to the whole session, and `answers` are
    /// those of the questions with an answer or a note (see
    /// [`super::rejected_answers`]).
    pub fn cancelled(
        id: &str,
        session_sha256: &str,
        submitted_at: &str,
        reason: Option<String>,
        note: Option<String>,
        answers: Vec<Answer>,
    ) -> Self {
        SessionResult {
            reason,
            note,
            answers,
            ..Self::finished(id, Status::Cancelled, session_sha256, submitted_at)
        }
    }

    pub fn error(
        id: &str,
        session_sha256: &str,
        submitted_at: &str,
        message: impl Into<String>,
    ) -> Self {
        SessionResult {
            error: Some(message.into()),
            ..Self::finished(id, Status::Error, session_sha256, submitted_at)
        }
    }

    pub fn draft(id: &str, current: &str, answers: Vec<Answer>) -> Self {
        SessionResult {
            asqr: FORMAT_VERSION,
            id: id.to_owned(),
            status: Status::Draft,
            submitted_at: None,
            session_sha256: None,
            note: None,
            reason: None,
            error: None,
            current: Some(current.to_owned()),
            answers,
            draft: None,
            carried_from: None,
        }
    }

    /// The asker withdrew the session. `draft` is what the person had
    /// entered and not sent, if anything.
    pub fn withdrawn(
        id: &str,
        session_sha256: &str,
        submitted_at: &str,
        draft: Option<UnsentDraft>,
    ) -> Self {
        SessionResult {
            draft,
            ..Self::finished(id, Status::Withdrawn, session_sha256, submitted_at)
        }
    }
}

/// `time` as RFC 3339 with its offset and whole seconds, the form results
/// use: `2026-09-27T17:05:12+02:00`.
pub fn rfc3339(time: &jiff::ZonedDateTime) -> String {
    time.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

/// The current local time in the form [`rfc3339`] writes.
pub fn now_rfc3339() -> String {
    rfc3339(&jiff::ZonedDateTime::now())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const AT: &str = "2026-09-27T17:05:12+02:00";

    #[test]
    fn a_submitted_result_writes_only_the_fields_in_use() {
        let result = SessionResult::submitted(
            "batch-01",
            "9f2c",
            AT,
            None,
            vec![
                Answer {
                    selected: vec!["new1".into()],
                    note: Some("maybe shorter".into()),
                    ..Answer::new("q1")
                },
                Answer {
                    selected: vec!["old".into()],
                    defaulted: true,
                    ..Answer::new("q2")
                },
                Answer {
                    note: Some("skip, the image is wrong".into()),
                    ..Answer::skipped("q3")
                },
                Answer {
                    custom: Some("Snappy -- own".into()),
                    ..Answer::new("q4")
                },
            ],
        );

        assert_eq!(
            serde_json::to_value(&result).expect("result serializes"),
            json!({
                "asqr": 2,
                "id": "batch-01",
                "status": "submitted",
                "submitted_at": AT,
                "session_sha256": "9f2c",
                "answers": [
                    { "question": "q1", "selected": ["new1"], "note": "maybe shorter" },
                    { "question": "q2", "selected": ["old"], "defaulted": true },
                    { "question": "q3", "skipped": true, "note": "skip, the image is wrong" },
                    { "question": "q4", "custom": "Snappy -- own" }
                ]
            })
        );
    }

    #[test]
    fn a_submitted_result_carries_the_session_note_when_there_is_one() {
        let result = SessionResult::submitted(
            "batch-01",
            "9f2c",
            AT,
            Some("approved if the tests pass".into()),
            vec![Answer::skipped("q1")],
        );

        assert_eq!(
            serde_json::to_value(&result).expect("result serializes"),
            json!({
                "asqr": 2,
                "id": "batch-01",
                "status": "submitted",
                "submitted_at": AT,
                "session_sha256": "9f2c",
                "note": "approved if the tests pass",
                "answers": [{ "question": "q1", "skipped": true }]
            })
        );
    }

    #[test]
    fn a_cancelled_result_carries_the_reason_and_no_answers() {
        let result = SessionResult::cancelled(
            "batch-01",
            "9f2c",
            AT,
            Some("out of date".into()),
            None,
            Vec::new(),
        );

        assert_eq!(
            serde_json::to_value(&result).expect("result serializes"),
            json!({
                "asqr": 2,
                "id": "batch-01",
                "status": "cancelled",
                "submitted_at": AT,
                "session_sha256": "9f2c",
                "reason": "out of date",
                "answers": []
            })
        );
    }

    #[test]
    fn a_cancelled_result_carries_the_reason_the_note_and_the_answers() {
        let result = SessionResult::cancelled(
            "batch-01",
            "9f2c",
            AT,
            Some("see the note on q1".into()),
            Some("look at q1 first".into()),
            vec![Answer {
                selected: vec!["new1".into()],
                note: Some("maybe shorter".into()),
                ..Answer::new("q1")
            }],
        );

        assert_eq!(
            serde_json::to_value(&result).expect("result serializes"),
            json!({
                "asqr": 2,
                "id": "batch-01",
                "status": "cancelled",
                "submitted_at": AT,
                "session_sha256": "9f2c",
                "note": "look at q1 first",
                "reason": "see the note on q1",
                "answers": [
                    { "question": "q1", "selected": ["new1"], "note": "maybe shorter" }
                ]
            })
        );
    }

    #[test]
    fn an_error_result_carries_the_message() {
        let result =
            SessionResult::error("batch-01", "9f2c", AT, "asqr: unsupported format version 3");

        assert_eq!(
            serde_json::to_value(&result).expect("result serializes"),
            json!({
                "asqr": 2,
                "id": "batch-01",
                "status": "error",
                "submitted_at": AT,
                "session_sha256": "9f2c",
                "error": "asqr: unsupported format version 3",
                "answers": []
            })
        );
    }

    #[test]
    fn a_withdrawn_result_without_a_draft_has_no_answers() {
        let result = SessionResult::withdrawn("batch-01", "9f2c", AT, None);

        assert_eq!(
            serde_json::to_value(&result).expect("result serializes"),
            json!({
                "asqr": 2,
                "id": "batch-01",
                "status": "withdrawn",
                "submitted_at": AT,
                "session_sha256": "9f2c",
                "answers": []
            })
        );
    }

    #[test]
    fn a_withdrawn_result_carries_the_unsent_draft_apart_from_its_answers() {
        let draft = UnsentDraft {
            note: Some("keep the old line".into()),
            answers: vec![Answer {
                selected: vec!["new1".into()],
                note: Some("maybe shorter".into()),
                ..Answer::new("q1")
            }],
        };

        let result = SessionResult::withdrawn("batch-01", "9f2c", AT, Some(draft));

        assert_eq!(
            serde_json::to_value(&result).expect("result serializes"),
            json!({
                "asqr": 2,
                "id": "batch-01",
                "status": "withdrawn",
                "submitted_at": AT,
                "session_sha256": "9f2c",
                "answers": [],
                "draft": {
                    "note": "keep the old line",
                    "answers": [
                        { "question": "q1", "selected": ["new1"], "note": "maybe shorter" }
                    ]
                }
            })
        );
    }

    #[test]
    fn a_draft_has_the_cursor_but_no_time_and_no_hash() {
        let draft = SessionResult::draft("batch-01", "q2", vec![Answer::new("q1")]);

        assert_eq!(
            serde_json::to_value(&draft).expect("draft serializes"),
            json!({
                "asqr": 2,
                "id": "batch-01",
                "status": "draft",
                "current": "q2",
                "answers": [{ "question": "q1" }]
            })
        );
    }

    #[test]
    fn a_draft_marks_own_text_the_person_unpicked() {
        let draft = SessionResult::draft(
            "batch-01",
            "q1",
            vec![Answer {
                custom: Some("own".into()),
                custom_unpicked: true,
                ..Answer::new("q1")
            }],
        );
        let written = serde_json::to_value(&draft).expect("draft serializes");

        assert_eq!(
            written["answers"],
            json!([{ "question": "q1", "custom": "own", "custom_unpicked": true }])
        );
        assert_eq!(
            serde_json::from_value::<SessionResult>(written).expect("parses"),
            draft
        );
    }

    #[test]
    fn a_draft_marks_a_question_the_person_cleared() {
        let draft = SessionResult::draft(
            "batch-01",
            "q1",
            vec![Answer {
                cleared: true,
                ..Answer::new("q1")
            }],
        );
        let written = serde_json::to_value(&draft).expect("draft serializes");

        assert_eq!(
            written["answers"],
            json!([{ "question": "q1", "cleared": true }])
        );
        assert_eq!(
            serde_json::from_value::<SessionResult>(written).expect("parses"),
            draft
        );
    }

    #[test]
    fn round_trips_through_json() {
        let result = SessionResult::submitted(
            "batch-01",
            "9f2c",
            AT,
            Some("note".into()),
            vec![Answer {
                selected: vec!["a".into(), "b".into()],
                custom: Some("c".into()),
                ..Answer::new("q")
            }],
        );
        let written = serde_json::to_string(&result).expect("result serializes");

        assert_eq!(
            serde_json::from_str::<SessionResult>(&written).expect("parses"),
            result
        );
    }

    #[test]
    fn formats_times_as_rfc_3339_with_the_offset() {
        let zoned: jiff::ZonedDateTime = "2026-09-27T17:05:12+02:00[Europe/Berlin]"
            .parse()
            .expect("test time parses");

        assert_eq!(rfc3339(&zoned), AT);
    }

    #[test]
    fn the_current_time_has_the_rfc_3339_shape() {
        let now = now_rfc3339();

        // "2026-09-27T17:05:12+02:00": 25 characters, with the offset last.
        assert_eq!(now.len(), 25, "{now}");
        assert!(now.parse::<jiff::Timestamp>().is_ok(), "{now}");
    }
}
