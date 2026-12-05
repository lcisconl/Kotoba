//! Replays the ts-fsrs 6.0.1 golden sequences (server/tools/fsrs-fixtures/generate.mjs) through
//! the Rust FSRS-6 port. Every field of every review result must be exactly equal: f64 `==`,
//! timestamps in ms, state, schedule status, learning step, scheduled days, reps and lapses.

use std::path::PathBuf;

use kotoba_core::model::{CardState, ReviewRating, ScheduleStatus};
use kotoba_core::srs::{self, SrsCard, SrsReplayLog};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Expected {
    due_at: i64,
    last_review_at: Option<i64>,
    stability: f64,
    difficulty: f64,
    state: i32,
    schedule_status: String,
    learning_step: i32,
    scheduled_days: i32,
    reps: i32,
    lapses: i32,
}

#[derive(Deserialize)]
struct Review {
    rating: i32,
    at: i64,
    expected: Expected,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sequence {
    card_id: i64,
    created_at: i64,
    reviews: Vec<Review>,
}

#[derive(Deserialize)]
struct Fixture {
    generator: String,
    sequences: Vec<Sequence>,
}

fn load() -> Fixture {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fsrs6-golden.json");
    let text = std::fs::read_to_string(&path).expect("read golden fixture");
    serde_json::from_str(&text).expect("parse golden fixture")
}

fn rating(v: i32) -> ReviewRating {
    ReviewRating::from_i32(v).expect("rating 1..=4")
}

fn expected_card(e: &Expected) -> SrsCard {
    SrsCard {
        due_at: e.due_at,
        last_review_at: e.last_review_at,
        stability: e.stability,
        difficulty: e.difficulty,
        state: CardState::from_i32(e.state).expect("state 0..=3"),
        schedule_status: ScheduleStatus::from_wire(&e.schedule_status).expect("schedule status"),
        learning_step: e.learning_step,
        scheduled_days: e.scheduled_days,
        reps: e.reps,
        lapses: e.lapses,
    }
}

fn diff(got: &SrsCard, want: &SrsCard) -> Vec<String> {
    let mut p = Vec::new();
    if got.due_at != want.due_at {
        p.push(format!("dueAt {} != {}", got.due_at, want.due_at));
    }
    if got.last_review_at != want.last_review_at {
        p.push(format!(
            "lastReviewAt {:?} != {:?}",
            got.last_review_at, want.last_review_at
        ));
    }
    if got.stability.to_bits() != want.stability.to_bits() {
        p.push(format!("S {:?} != {:?}", got.stability, want.stability));
    }
    if got.difficulty.to_bits() != want.difficulty.to_bits() {
        p.push(format!("D {:?} != {:?}", got.difficulty, want.difficulty));
    }
    if got.state != want.state {
        p.push(format!("state {:?} != {:?}", got.state, want.state));
    }
    if got.schedule_status != want.schedule_status {
        p.push(format!(
            "status {:?} != {:?}",
            got.schedule_status, want.schedule_status
        ));
    }
    if got.learning_step != want.learning_step {
        p.push(format!(
            "learningStep {} != {}",
            got.learning_step, want.learning_step
        ));
    }
    if got.scheduled_days != want.scheduled_days {
        p.push(format!(
            "scheduledDays {} != {}",
            got.scheduled_days, want.scheduled_days
        ));
    }
    if got.reps != want.reps || got.lapses != want.lapses {
        p.push(format!(
            "reps/lapses {}/{} != {}/{}",
            got.reps, got.lapses, want.reps, want.lapses
        ));
    }
    p
}

#[test]
fn every_golden_review_matches_ts_fsrs_exactly() {
    let fixture = load();
    assert!(
        fixture.generator.starts_with("ts-fsrs 6.0.1"),
        "generator: {}",
        fixture.generator
    );
    let mut failures = Vec::new();
    let mut reviews = 0usize;
    for seq in &fixture.sequences {
        let mut card = srs::new_card(seq.created_at);
        assert_eq!(card.due_at, seq.created_at);
        for (i, r) in seq.reviews.iter().enumerate() {
            reviews += 1;
            let want = expected_card(&r.expected);
            let problems = match srs::review(&card, rating(r.rating), r.at) {
                Ok(out) => {
                    assert_eq!(out.log.reviewed_at, r.at);
                    assert_eq!(out.log.state, card.state);
                    diff(&out.card, &want)
                }
                Err(e) => vec![format!("error: {e}")],
            };
            if !problems.is_empty() {
                failures.push(format!(
                    "card {} review {i} (rating {}): {}",
                    seq.card_id,
                    r.rating,
                    problems.join("; ")
                ));
            }
            // Continue from the expected state so one divergence is reported once.
            card = want;
        }
    }
    assert_eq!(reviews, 17_919, "review count in the fixture");
    assert!(
        failures.is_empty(),
        "{} of {reviews} reviews differ:\n{}",
        failures.len(),
        failures
            .iter()
            .take(25)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn preview_equals_individual_reviews() {
    let fixture = load();
    for seq in fixture.sequences.iter().take(400) {
        let mut card = srs::new_card(seq.created_at);
        for r in &seq.reviews {
            let p = srs::preview(&card, r.at).expect("preview");
            for item in p.all() {
                let single = srs::review(&card, item.rating, r.at).expect("review");
                assert_eq!(item.card, single.card);
                assert_eq!(item.interval_ms, single.card.due_at - r.at);
            }
            assert_eq!(p.get(rating(r.rating)).card, expected_card(&r.expected));
            card = expected_card(&r.expected);
        }
    }
}

#[test]
fn replay_equals_step_by_step_reviews() {
    let fixture = load();
    for seq in &fixture.sequences {
        let logs: Vec<SrsReplayLog> = seq
            .reviews
            .iter()
            .map(|r| SrsReplayLog {
                rating: rating(r.rating),
                reviewed_at: r.at,
            })
            .collect();
        let replayed = srs::replay(seq.created_at, &logs).expect("replay");
        let last = seq.reviews.last().expect("non-empty sequence");
        assert!(
            diff(&replayed, &expected_card(&last.expected)).is_empty(),
            "card {} replay differs",
            seq.card_id
        );
    }
}
