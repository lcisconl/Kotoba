//! FSRS-6 model and the ts-fsrs 6.0.1 `DefaultScheduler` pipeline.
//!
//! Port of `DefaultScheduler({ version: 'FSRS-6', enableFuzz: false, ... })`: the FSRS-6
//! algorithm (`fsrs-6/algorithm.ts`) plus the default middleware chain
//! (desired-retention -> fuzzing (off) -> stats -> scheduled-days -> learning-steps ->
//! maximum-interval -> monotonic-interval) on the srs-kit base scheduler with the `Date` chrono
//! (elapsed days = difference of UTC calendar dates; due = `new Date(now + days * 864e5)`).
//! It mirrors the server's verified C# port (`server/src/Kotoba.Srs/Fsrs6Scheduler.cs`)
//! statement by statement, including the evaluation order of every floating-point expression,
//! so results are bit-identical to ts-fsrs (see `tests/srs_golden.rs`).

use crate::error::CoreError;
use crate::model::{CardState, ReviewRating, ScheduleStatus};

use super::card::{SrsCard, SrsReviewLog, SrsReviewOutcome};
use super::js::{clamp, js_max, js_min, js_round, round_to};

/// ts-fsrs 6.0.1 default FSRS-6 weights (`FSRS6_DEFAULT_WEIGHTS`).
pub const DEFAULT_WEIGHTS: [f64; 21] = [
    0.212, 1.2931, 2.3065, 8.2956, 6.4133, 0.8334, 3.0194, 0.001, 1.8722, 0.1666, 0.796, 1.4835,
    0.0614, 0.2629, 1.6483, 0.6014, 1.8729, 0.5425, 0.0912, 0.0658, 0.1542,
];

/// Model name stored with each card on the server.
pub const MODEL_NAME: &str = "FSRS-6";

const S_MIN: f64 = 0.001;
const S_MAX: f64 = 36500.0;
const MS_PER_DAY: i64 = 86_400_000;
const MS_PER_DAY_F: f64 = 86_400_000.0;

const AGAIN: usize = 1;
const HARD: usize = 2;
const GOOD: usize = 3;
const EASY: usize = 4;

/// Scheduler options. [`Default`] is exactly the configuration of docs/api.md.
#[derive(Debug, Clone, PartialEq)]
pub struct Fsrs6Options {
    pub desired_retention: f64,
    pub maximum_interval: i32,
    pub enable_short_term: bool,
    /// Learning steps in minutes (ts-fsrs `['1m', '10m']`).
    pub learning_steps: Vec<f64>,
    /// Relearning steps in minutes (ts-fsrs `['10m']`).
    pub relearning_steps: Vec<f64>,
    /// Days; ts-fsrs `defaultGraduatingInterval` (1).
    pub graduating_interval: f64,
    /// 21 FSRS-6 weights; `None` = [`DEFAULT_WEIGHTS`].
    pub weights: Option<Vec<f64>>,
}

impl Default for Fsrs6Options {
    fn default() -> Self {
        Self {
            desired_retention: 0.9,
            maximum_interval: 36500,
            enable_short_term: true,
            learning_steps: vec![1.0, 10.0],
            relearning_steps: vec![10.0],
            graduating_interval: 1.0,
            weights: None,
        }
    }
}

/// The FSRS-6 scheduler. Cheap to build; immutable and `Sync` once built.
#[derive(Debug, Clone)]
pub struct Fsrs6Scheduler {
    options: Fsrs6Options,
    w: [f64; 21],
    decay: f64,
    factor: f64,
}

impl Default for Fsrs6Scheduler {
    fn default() -> Self {
        Self::build(Fsrs6Options::default(), DEFAULT_WEIGHTS)
    }
}

/// A (re)learning step: delay in minutes and the step index the card moves to.
#[derive(Debug, Clone, Copy)]
struct StepPlan {
    scheduled_minutes: f64,
    next_step: i32,
}

/// Per-grade tables are indexed by grade 1..=4 (index 0 unused).
type ByGrade<T> = [Option<T>; 5];

impl Fsrs6Scheduler {
    /// A scheduler with custom options. Fails unless there are exactly 21 finite weights and
    /// the desired retention is in (0, 1].
    pub fn new(options: Fsrs6Options) -> Result<Self, CoreError> {
        let weights: [f64; 21] = match &options.weights {
            None => DEFAULT_WEIGHTS,
            Some(w) => w
                .as_slice()
                .try_into()
                .map_err(|_| CoreError::InvalidInput {
                    reason: format!("FSRS-6 needs 21 weights, got {}", w.len()),
                })?,
        };
        if weights.iter().any(|w| !w.is_finite()) {
            return Err(CoreError::InvalidInput {
                reason: "FSRS-6 weights must be finite".into(),
            });
        }
        let r = options.desired_retention;
        if !r.is_finite() || r <= 0.0 || r > 1.0 {
            return Err(CoreError::InvalidInput {
                reason: "desired retention must be in (0, 1]".into(),
            });
        }
        Ok(Self::build(options, weights))
    }

    fn build(options: Fsrs6Options, weights: [f64; 21]) -> Self {
        let w = clip_parameters(
            weights,
            options.relearning_steps.len(),
            options.enable_short_term,
        );
        let decay = -w[20];
        let factor = round_to((decay.powf(-1.0) * 0.9f64.ln()).exp() - 1.0, 8);
        Self {
            options,
            w,
            decay,
            factor,
        }
    }

    /// The options this scheduler was built with.
    pub fn options(&self) -> &Fsrs6Options {
        &self.options
    }

    // ---- FSRS-6 algorithm (fsrs-6/algorithm.ts) ---------------------------------------------

    fn forgetting_curve(&self, elapsed_days: f64, stability: f64) -> f64 {
        round_to(
            (1.0 + self.factor * elapsed_days / stability).powf(self.decay),
            8,
        )
    }

    fn init_stability(&self, g: usize) -> f64 {
        clamp(self.w[g - 1], S_MIN, S_MAX)
    }

    fn init_difficulty(&self, g: usize) -> f64 {
        round_to(self.w[4] - ((g as f64 - 1.0) * self.w[5]).exp() + 1.0, 8)
    }

    fn next_interval_days(&self, s: f64) -> f64 {
        let r = self.options.desired_retention;
        js_max(
            js_round(s / self.factor * (r.powf(1.0 / self.decay) - 1.0)),
            1.0,
        )
    }

    fn linear_damping(delta_d: f64, old_d: f64) -> f64 {
        round_to(delta_d * (10.0 - old_d) / 9.0, 8)
    }

    fn mean_reversion(&self, init: f64, current: f64) -> f64 {
        round_to(self.w[7] * init + (1.0 - self.w[7]) * current, 8)
    }

    fn next_difficulty(&self, d: f64, g: usize) -> f64 {
        let delta_d = -self.w[6] * (g as f64 - 3.0);
        let next_d = d + Self::linear_damping(delta_d, d);
        clamp(
            self.mean_reversion(self.init_difficulty(EASY), next_d),
            1.0,
            10.0,
        )
    }

    fn next_recall_stability(&self, d: f64, s: f64, r: f64, g: usize) -> f64 {
        let w = &self.w;
        let hard_penalty = if g == HARD { w[15] } else { 1.0 };
        let easy_bound = if g == EASY { w[16] } else { 1.0 };
        round_to(
            clamp(
                s * (1.0
                    + w[8].exp()
                        * (11.0 - d)
                        * s.powf(-w[9])
                        * (((1.0 - r) * w[10]).exp() - 1.0)
                        * hard_penalty
                        * easy_bound),
                S_MIN,
                S_MAX,
            ),
            8,
        )
    }

    fn next_forget_stability(&self, d: f64, s: f64, r: f64) -> f64 {
        let w = &self.w;
        round_to(
            clamp(
                w[11] * d.powf(-w[12]) * ((s + 1.0).powf(w[13]) - 1.0) * ((1.0 - r) * w[14]).exp(),
                S_MIN,
                S_MAX,
            ),
            8,
        )
    }

    fn next_short_term_stability(&self, s: f64, g: usize) -> f64 {
        let w = &self.w;
        let sinc = s.powf(-w[19]) * (w[17] * (g as f64 - 3.0 + w[18])).exp();
        let masked = if g >= HARD { js_max(sinc, 1.0) } else { sinc };
        round_to(clamp(s * masked, S_MIN, S_MAX), 8)
    }

    /// Next (difficulty, stability). `r` is NaN when ts-fsrs passes no retrievability.
    fn next_state(
        &self,
        d: f64,
        s: f64,
        t: f64,
        g: usize,
        r: f64,
    ) -> Result<(f64, f64), CoreError> {
        if t < 0.0 {
            return Err(CoreError::InvalidInput {
                reason: format!("Invalid delta_t \"{t}\""),
            });
        }
        if d == 0.0 && s == 0.0 {
            return Ok((
                clamp(self.init_difficulty(g), 1.0, 10.0),
                self.init_stability(g),
            ));
        }
        if d < 1.0 || s < S_MIN || d.is_nan() || s.is_nan() {
            return Err(CoreError::InvalidInput {
                reason: format!("Invalid memory state {{ difficulty: {d}, stability: {s} }}"),
            });
        }
        let r = if r.is_nan() {
            self.forgetting_curve(t, s)
        } else {
            r
        };
        let new_s = if t == 0.0 && self.options.enable_short_term {
            self.next_short_term_stability(s, g)
        } else if g == AGAIN {
            let after_fail = self.next_forget_stability(d, s, r);
            let (w17, w18) = if self.options.enable_short_term {
                (self.w[17], self.w[18])
            } else {
                (0.0, 0.0)
            };
            let next_s_min = s / (w17 * w18).exp();
            clamp(round_to(next_s_min, 8), S_MIN, after_fail)
        } else {
            self.next_recall_stability(d, s, r, g)
        };
        Ok((self.next_difficulty(d, g), new_s))
    }

    // ---- learning steps (middlewares/learning-steps) ----------------------------------------

    fn steps_for(&self, state: CardState) -> &[f64] {
        match state {
            CardState::Relearning | CardState::Review => &self.options.relearning_steps,
            CardState::New | CardState::Learning => &self.options.learning_steps,
        }
    }

    fn calculate_learning_steps(&self, state: CardState, learning_step: i32) -> ByGrade<StepPlan> {
        let mut result: ByGrade<StepPlan> = [None; 5];
        let steps = self.steps_for(state);
        let len = steps.len() as i64;
        let ls = i64::from(learning_step);
        if len == 0 || ls >= len {
            return result;
        }
        let step_unit = steps[ls.max(0) as usize];
        if state == CardState::Review {
            result[AGAIN] = Some(StepPlan {
                scheduled_minutes: step_unit,
                next_step: 0,
            });
            return result;
        }
        let first = steps[0];
        let second = steps.get(1).copied();
        let hard = match second {
            None => first * 1.5,
            Some(second) => (first + second) / 2.0,
        };
        result[AGAIN] = Some(StepPlan {
            scheduled_minutes: first,
            next_step: 0,
        });
        result[HARD] = Some(StepPlan {
            scheduled_minutes: hard,
            next_step: learning_step,
        });
        if ls + 1 < len {
            let next_minutes = match second {
                Some(second) if ls == 0 => second,
                _ => steps[(ls + 1) as usize],
            };
            if next_minutes > 0.0 {
                result[GOOD] = Some(StepPlan {
                    scheduled_minutes: next_minutes,
                    next_step: learning_step.saturating_add(1),
                });
            }
        }
        result
    }

    // ---- review pipeline ---------------------------------------------------------------------

    fn prepare(&self, card: &SrsCard, now: i64) -> Result<Candidate<'_>, CoreError> {
        let elapsed = if card.state == CardState::New {
            0.0
        } else {
            date_diff_in_days(card.last_review_at.unwrap_or(card.due_at), now) as f64
        };
        if elapsed < 0.0 {
            return Err(CoreError::InvalidInput {
                reason: format!(
                    "review time {now} is on an earlier UTC day than the last review {:?}",
                    card.last_review_at
                ),
            });
        }
        let retrievability = if card.state == CardState::New || card.stability == 0.0 {
            f64::NAN
        } else {
            self.forgetting_curve(elapsed, card.stability)
        };
        let steps = if self.options.enable_short_term {
            self.calculate_learning_steps(card.state, card.learning_step)
        } else {
            [None; 5]
        };
        let mut step_intervals: ByGrade<f64> = [None; 5];
        for (grade, plan) in steps.iter().enumerate() {
            if let Some(plan) = plan {
                let minutes = js_round(js_max(0.0, plan.scheduled_minutes) * 60.0) / 60.0;
                if minutes > 0.0 {
                    step_intervals[grade] = Some(minutes / 1440.0);
                }
            }
        }
        Ok(Candidate {
            owner: self,
            d: card.difficulty,
            s: card.stability,
            elapsed_days: elapsed,
            retrievability,
            steps,
            step_intervals,
            has_steps: !self.steps_for(card.state).is_empty(),
            overrides_step: [false; 5],
            memory: [None; 5],
        })
    }

    fn run_review(
        &self,
        card: &SrsCard,
        c: &mut Candidate<'_>,
        rating: ReviewRating,
        now: i64,
    ) -> Result<SrsReviewOutcome, CoreError> {
        let grade = grade_of(rating);
        let max_interval = f64::from(self.options.maximum_interval);
        let short_term = self.options.enable_short_term;

        // core: scheduledDays = candidate.nextInterval(step(grade))
        let (new_d, new_s) = c.step(grade)?;
        let mut scheduled_days = c.next_interval(grade)?;

        // monotonic-interval (after next())
        scheduled_days = match grade {
            AGAIN => calculate_schedule_day(&[scheduled_days], max_interval),
            HARD => {
                calculate_schedule_day(&[c.next_interval(AGAIN)?, scheduled_days], max_interval)
            }
            GOOD => calculate_schedule_day(
                &[
                    c.next_interval(AGAIN)?,
                    c.next_interval(HARD)?,
                    scheduled_days,
                ],
                max_interval,
            ),
            _ => calculate_schedule_day(
                &[
                    c.next_interval(AGAIN)?,
                    c.next_interval(HARD)?,
                    c.next_interval(GOOD)?,
                    scheduled_days,
                ],
                max_interval,
            ),
        };
        // maximum-interval
        scheduled_days = js_min(scheduled_days, max_interval);
        // learning-steps nextInterval (after next()): explicit steps keep their exact delay
        if short_term
            && let Some(step_interval) = c.step_intervals[grade]
            && !c.overrides_step[grade]
        {
            scheduled_days = step_interval;
        }

        // finalizeReview: new memory state, state Review
        let mut state = CardState::Review;
        let mut schedule_status = ScheduleStatus::Review;
        let mut learning_step = 0;
        // learning-steps review (after next()); `resolved` only exists with short-term enabled
        let step = if short_term && c.step_intervals[grade].is_some() {
            c.steps[grade]
        } else {
            None
        };
        if (short_term && grade == AGAIN && c.overrides_step[AGAIN])
            || scheduled_days < self.options.graduating_interval
        {
            state = match card.state {
                CardState::New => CardState::Learning,
                CardState::Review => CardState::Relearning,
                other => other,
            };
            schedule_status = ScheduleStatus::Learning;
            if let Some(step) = step {
                learning_step = step.next_step.max(0);
            }
        }
        // stats
        let is_lapse = grade == AGAIN && card.state == CardState::Review;
        // scheduled-days: integer days on the card (fractionalDays = false for FSRS-6)
        let card_scheduled_days = js_max(0.0, scheduled_days).floor() as i32;
        // chrono defaults: dueAt = now + scheduledDays, lastReviewAt = now
        let next = SrsCard {
            due_at: add_days(now, scheduled_days),
            last_review_at: Some(now),
            stability: new_s,
            difficulty: new_d,
            state,
            schedule_status,
            learning_step,
            scheduled_days: card_scheduled_days,
            reps: card.reps.saturating_add(1),
            lapses: if is_lapse {
                card.lapses.saturating_add(1)
            } else {
                card.lapses
            },
        };
        let log = SrsReviewLog {
            rating,
            reviewed_at: now,
            state: card.state,
            scheduled_days: card.scheduled_days,
            learning_step: card.learning_step,
            stability: card.stability,
            difficulty: card.difficulty,
            due_at: card.due_at,
        };
        Ok(SrsReviewOutcome { card: next, log })
    }

    // ---- public API ------------------------------------------------------------------------

    /// A new, never reviewed card due at `now_ms` (ts-fsrs `createEmptyCard`).
    pub fn new_card(&self, now_ms: i64) -> SrsCard {
        SrsCard {
            due_at: now_ms,
            last_review_at: None,
            stability: 0.0,
            difficulty: 0.0,
            state: CardState::New,
            schedule_status: ScheduleStatus::New,
            learning_step: 0,
            scheduled_days: 0,
            reps: 0,
            lapses: 0,
        }
    }

    /// Grades `card` at `now_ms` (ts-fsrs `scheduler.review`).
    ///
    /// Fails with [`CoreError::InvalidInput`] like ts-fsrs does when `now_ms` lies on an earlier
    /// UTC day than the last review, or when a reviewed card has an impossible memory state
    /// (difficulty < 1 or stability < 0.001).
    pub fn review(
        &self,
        card: &SrsCard,
        rating: ReviewRating,
        now_ms: i64,
    ) -> Result<SrsReviewOutcome, CoreError> {
        let mut c = self.prepare(card, now_ms)?;
        self.run_review(card, &mut c, rating, now_ms)
    }

    /// The outcome of each of the four ratings at `now_ms`, in rating order
    /// (ts-fsrs `scheduler.preview`).
    pub fn preview(&self, card: &SrsCard, now_ms: i64) -> Result<[SrsReviewOutcome; 4], CoreError> {
        let mut c = self.prepare(card, now_ms)?;
        Ok([
            self.run_review(card, &mut c, ReviewRating::Again, now_ms)?,
            self.run_review(card, &mut c, ReviewRating::Hard, now_ms)?,
            self.run_review(card, &mut c, ReviewRating::Good, now_ms)?,
            self.run_review(card, &mut c, ReviewRating::Easy, now_ms)?,
        ])
    }

    /// Rebuilds a card's state from its review history, as the server does: a new card created
    /// at `created_at_ms`, then every log in the given order (sort by `reviewed_at`, ties by
    /// server log id, before calling). A log stamped before the previous review (device clock
    /// skew) is applied at the previous review time so elapsed days never go negative.
    pub fn replay(
        &self,
        created_at_ms: i64,
        logs: &[super::SrsReplayLog],
    ) -> Result<SrsCard, CoreError> {
        let mut card = self.new_card(created_at_ms);
        for log in logs {
            let at = match card.last_review_at {
                Some(last) if log.reviewed_at < last => last,
                _ => log.reviewed_at,
            };
            card = self.review(&card, log.rating, at)?.card;
        }
        Ok(card)
    }

    /// Probability of recall at `now_ms` (0..1); 0 for new cards and cards without stability.
    /// Elapsed time is counted in whole UTC days like ts-fsrs' date chrono.
    pub fn retrievability(&self, card: &SrsCard, now_ms: i64) -> f64 {
        if card.state == CardState::New || card.stability.is_nan() || card.stability <= 0.0 {
            return 0.0;
        }
        let from = card.last_review_at.unwrap_or(card.due_at);
        let elapsed = date_diff_in_days(from, now_ms).max(0) as f64;
        self.forgetting_curve(elapsed, card.stability)
    }
}

/// Per-review state shared by the four grades (the srs-kit "candidate").
struct Candidate<'a> {
    owner: &'a Fsrs6Scheduler,
    d: f64,
    s: f64,
    elapsed_days: f64,
    retrievability: f64,
    steps: ByGrade<StepPlan>,
    step_intervals: ByGrade<f64>,
    has_steps: bool,
    overrides_step: [bool; 5],
    memory: ByGrade<(f64, f64)>,
}

impl Candidate<'_> {
    /// Memoized next memory state (difficulty, stability) for `grade`.
    fn step(&mut self, grade: usize) -> Result<(f64, f64), CoreError> {
        if let Some(m) = self.memory[grade] {
            return Ok(m);
        }
        let m = self.owner.next_state(
            self.d,
            self.s,
            self.elapsed_days,
            grade,
            self.retrievability,
        )?;
        self.memory[grade] = Some(m);
        Ok(m)
    }

    /// Model interval wrapped by the learning-steps policy (allowModelOverride = false).
    fn next_interval(&mut self, grade: usize) -> Result<f64, CoreError> {
        let opts = &self.owner.options;
        let short_term = opts.enable_short_term;
        let graduating = opts.graduating_interval;
        let step_interval = self.step_intervals[grade];
        let interval = if !short_term {
            self.model_interval(grade)?
        } else if grade == AGAIN {
            match step_interval {
                Some(si) => si,
                None => self.model_interval(grade)?,
            }
        } else {
            match step_interval {
                None if self.has_steps => js_max(self.model_interval(grade)?, graduating),
                None => self.model_interval(grade)?,
                Some(si) => si,
            }
        };
        if short_term {
            self.overrides_step[grade] = step_interval.is_some_and(|si| interval != si);
        }
        Ok(interval)
    }

    fn model_interval(&mut self, grade: usize) -> Result<f64, CoreError> {
        let (_, s) = self.step(grade)?;
        Ok(self.owner.next_interval_days(s))
    }
}

// ---- helpers -------------------------------------------------------------------------------

fn grade_of(rating: ReviewRating) -> usize {
    match rating {
        ReviewRating::Again => AGAIN,
        ReviewRating::Hard => HARD,
        ReviewRating::Good => GOOD,
        ReviewRating::Easy => EASY,
    }
}

/// ts-fsrs `clipFSRS6Parameters` (with `numRelearningSteps` and `enableShortTerm`).
fn clip_parameters(
    p: [f64; 21],
    num_relearning_steps: usize,
    enable_short_term: bool,
) -> [f64; 21] {
    let mut bounds: [[f64; 2]; 21] = [
        [S_MIN, 100.0],
        [S_MIN, 100.0],
        [S_MIN, 100.0],
        [S_MIN, 100.0],
        [1.0, 10.0],
        [0.001, 4.0],
        [0.001, 4.0],
        [0.001, 0.75],
        [0.0, 4.5],
        [0.0, 0.8],
        [0.001, 3.5],
        [0.001, 5.0],
        [0.001, 0.25],
        [0.001, 0.9],
        [0.0, 4.0],
        [0.0, 1.0],
        [1.0, 6.0],
        [0.0, 2.0],
        [0.0, 2.0],
        [if enable_short_term { 0.01 } else { 0.0 }, 0.8],
        [0.1, 0.8],
    ];
    if num_relearning_steps > 1 {
        let w11 = clamp(p[11], bounds[11][0], bounds[11][1]);
        let w13 = clamp(p[13], bounds[13][0], bounds[13][1]);
        let w14 = clamp(p[14], bounds[14][0], bounds[14][1]);
        let value =
            -(w11.ln() + (2f64.powf(w13) - 1.0).ln() + w14 * 0.3) / num_relearning_steps as f64;
        let ceiling = clamp(round_to(js_max(value, 0.0).sqrt(), 8), 0.01, 2.0);
        bounds[17][1] = ceiling;
        bounds[18][1] = ceiling;
    }
    let mut out = [0.0; 21];
    for (i, v) in out.iter_mut().enumerate() {
        *v = clamp(p[i], bounds[i][0], bounds[i][1]);
    }
    out
}

/// srs-kit Date chrono `dateDiffInDays`: difference of the UTC calendar dates, in days.
pub(crate) fn date_diff_in_days(last_ms: i64, cur_ms: i64) -> i64 {
    cur_ms.div_euclid(MS_PER_DAY) - last_ms.div_euclid(MS_PER_DAY)
}

/// `new Date(from.getTime() + days * 864e5)`: Date's TimeClip truncates towards zero.
pub(crate) fn add_days(from_ms: i64, days: f64) -> i64 {
    let ms = from_ms as f64 + days * MS_PER_DAY_F;
    // `as` saturates on overflow and maps NaN to 0, so this never panics.
    ms.trunc() as i64
}

/// JS `Math.round(days * 86400)`.
fn to_seconds(days: f64) -> f64 {
    js_round(days * 86400.0)
}

/// middlewares/monotonic-interval `calculateScheduleDay`: makes the intervals of the grades
/// non-decreasing (Again <= Hard <= Good <= Easy) and returns the last one.
fn calculate_schedule_day(candidates: &[f64], maximum_interval: f64) -> f64 {
    let mut scheduled_day: Option<f64> = None;
    let mut sub_day = candidates.first().copied().unwrap_or(0.0);
    for (i, &interval) in candidates.iter().enumerate() {
        if interval >= 1.0 {
            let raised = match scheduled_day {
                None => interval,
                Some(prev) => js_max(interval, prev + 1.0),
            };
            scheduled_day = Some(js_min(raised, maximum_interval));
        } else if scheduled_day.is_none() && i > 0 {
            let raised = js_max(interval, sub_day);
            sub_day = if sub_day > 0.0
                && to_seconds(interval) >= to_seconds(candidates[i - 1])
                && to_seconds(raised) == to_seconds(sub_day)
            {
                sub_day + 1.0 / 86400.0
            } else {
                raised
            };
        }
    }
    scheduled_day.unwrap_or(sub_day)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;

    fn t0() -> i64 {
        // 2026-12-05T00:00:00Z
        1_796_428_800_000
    }

    #[test]
    fn new_card_good_then_good_matches_the_documented_example() {
        let s = Fsrs6Scheduler::default();
        let c1 = s
            .review(&s.new_card(t0()), ReviewRating::Good, t0())
            .unwrap()
            .card;
        assert_eq!(c1.state, CardState::Learning);
        assert_eq!(c1.schedule_status, ScheduleStatus::Learning);
        assert_eq!(c1.learning_step, 1);
        assert_eq!(c1.due_at, t0() + 10 * MIN);
        assert_eq!(c1.stability, 2.3065);
        assert_eq!(c1.difficulty, 2.118_103_97);
        let c2 = s
            .review(&c1, ReviewRating::Good, t0() + 10 * MIN)
            .unwrap()
            .card;
        assert_eq!(c2.state, CardState::Review);
        assert_eq!(c2.scheduled_days, 2);
        assert_eq!(c2.due_at, t0() + 2 * MS_PER_DAY + 10 * MIN);
        assert_eq!(c2.difficulty, 2.111_214_24);
        assert_eq!(c2.reps, 2);
    }

    #[test]
    fn new_card_steps() {
        let s = Fsrs6Scheduler::default();
        let p = s.preview(&s.new_card(t0()), t0()).unwrap();
        let due: Vec<i64> = p.iter().map(|o| o.card.due_at - t0()).collect();
        assert_eq!(due, vec![MIN, 330_000, 10 * MIN, 8 * MS_PER_DAY]);
        assert_eq!(p[3].card.state, CardState::Review);
        assert_eq!(p[3].card.scheduled_days, 8);
        assert!(p[..3].iter().all(|o| o.card.state == CardState::Learning));
    }

    #[test]
    fn lapse_goes_to_relearning() {
        let s = Fsrs6Scheduler::default();
        let c = s
            .review(&s.new_card(t0()), ReviewRating::Easy, t0())
            .unwrap()
            .card;
        let due = c.due_at;
        let out = s.review(&c, ReviewRating::Again, due).unwrap();
        assert_eq!(out.card.state, CardState::Relearning);
        assert_eq!(out.card.lapses, 1);
        assert_eq!(out.card.due_at, due + 10 * MIN);
        assert_eq!(out.log.state, CardState::Review);
        assert_eq!(out.log.rating, ReviewRating::Again);
        assert_eq!(out.log.due_at, due);
    }

    #[test]
    fn review_before_last_review_day_is_rejected() {
        let s = Fsrs6Scheduler::default();
        let c = s
            .review(&s.new_card(t0()), ReviewRating::Easy, t0())
            .unwrap()
            .card;
        assert!(matches!(
            s.review(&c, ReviewRating::Good, t0() - MS_PER_DAY),
            Err(CoreError::InvalidInput { .. })
        ));
        // Earlier on the same UTC day is fine (elapsed = 0).
        assert!(s.review(&c, ReviewRating::Good, t0() + 1).is_ok());
    }

    #[test]
    fn corrupt_memory_state_is_an_error_not_a_panic() {
        let s = Fsrs6Scheduler::default();
        let mut c = s
            .review(&s.new_card(t0()), ReviewRating::Good, t0())
            .unwrap()
            .card;
        c.difficulty = 0.5;
        assert!(s.review(&c, ReviewRating::Good, t0() + MS_PER_DAY).is_err());
        c.difficulty = f64::NAN;
        assert!(s.review(&c, ReviewRating::Good, t0() + MS_PER_DAY).is_err());
    }

    #[test]
    fn options_are_validated() {
        let bad = Fsrs6Options {
            weights: Some(vec![1.0; 19]),
            ..Default::default()
        };
        assert!(Fsrs6Scheduler::new(bad).is_err());
        let bad = Fsrs6Options {
            desired_retention: 0.0,
            ..Default::default()
        };
        assert!(Fsrs6Scheduler::new(bad).is_err());
        assert!(Fsrs6Scheduler::new(Fsrs6Options::default()).is_ok());
    }

    #[test]
    fn utc_day_difference() {
        let midnight = t0();
        assert_eq!(date_diff_in_days(midnight - 1, midnight), 1);
        assert_eq!(date_diff_in_days(midnight, midnight + MS_PER_DAY - 1), 0);
        assert_eq!(date_diff_in_days(midnight, midnight - 1), -1);
        assert_eq!(date_diff_in_days(-1, 0), 1);
    }

    #[test]
    fn monotonic_schedule_day() {
        assert_eq!(calculate_schedule_day(&[3.0, 3.0], 36500.0), 4.0);
        assert_eq!(calculate_schedule_day(&[1.0, 2.0, 2.0, 2.0], 36500.0), 4.0);
        assert_eq!(calculate_schedule_day(&[1.0, 5.0], 3.0), 3.0);
    }

    #[test]
    fn retrievability_of_new_and_reviewed_cards() {
        let s = Fsrs6Scheduler::default();
        let n = s.new_card(t0());
        assert_eq!(s.retrievability(&n, t0()), 0.0);
        let c = s.review(&n, ReviewRating::Easy, t0()).unwrap().card;
        assert_eq!(s.retrievability(&c, t0()), 1.0);
        let r = s.retrievability(&c, c.due_at);
        assert!((r - 0.9).abs() < 0.02, "r = {r}");
    }
}
