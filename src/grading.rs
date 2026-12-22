//! The grade, worked out with no database: of an attempt, of a quiz — the
//! best of its attempts — and of an enrollment — the plain average of its
//! version's quizzes, a quiz never taken counting as zero — and where the
//! enrollment stands for it.

use serde::Serialize;

/// How far a grade may sit below the grade that certifies and still reach
/// it: the error of adding up the quizzes' percentages, far below the
/// smallest difference two real grades have.
const TOLERANCE: f64 = 1e-9;

/// What an attempt scored: the questions answered right, of those asked.
///
/// ```
/// use magic_certifications::Score;
///
/// assert_eq!(Score::new(4, 5).percent(), 80.0);
/// assert_eq!(Score::new(0, 0).percent(), 0.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationScore,
        description = "What an attempt of a quiz scored: the questions answered right, of those asked."
    )
)]
#[non_exhaustive]
pub struct Score {
    /// The questions answered right.
    #[cfg_attr(feature = "utoipa", schema(minimum = 0, maximum = 500))]
    pub correct: u16,
    /// The questions asked.
    #[cfg_attr(feature = "utoipa", schema(minimum = 0, maximum = 500))]
    pub asked: u16,
}

impl Score {
    /// `correct` questions answered right of `asked`; more right than
    /// asked counts as all of them.
    #[must_use]
    pub fn new(correct: u16, asked: u16) -> Self {
        Self {
            correct: correct.min(asked),
            asked,
        }
    }

    /// The score from 0 to 100: right over asked, unrounded; 0 when none
    /// was asked.
    #[must_use]
    pub fn percent(self) -> f64 {
        if self.asked == 0 {
            0.0
        } else {
            100.0 * f64::from(self.correct) / f64::from(self.asked)
        }
    }
}

/// The best of `scores`, the grade of a quiz: the first of the highest;
/// none when there is none.
///
/// ```
/// use magic_certifications::{grading, Score};
///
/// let best = grading::best([Score::new(1, 4), Score::new(3, 4), Score::new(2, 4)]);
/// assert_eq!(best, Some(Score::new(3, 4)));
/// assert_eq!(grading::best([]), None);
/// ```
pub fn best(scores: impl IntoIterator<Item = Score>) -> Option<Score> {
    scores.into_iter().fold(None, |best, score| match best {
        Some(b) if b.percent() >= score.percent() => Some(b),
        _ => Some(score),
    })
}

/// A final grade, from 0 to 100, unrounded.
///
/// It is compared with the grade that certifies as it is, and shown with
/// one decimal: 79.96 is shown as 80.0, and does not certify at 80.
///
/// ```
/// use magic_certifications::{grading, Score};
///
/// use magic_certifications::Grade;
///
/// // 80 and 79.8: 79.9, short of 80.
/// let grade = grading::final_grade(&[Some(Score::new(4, 5)), Some(Score::new(399, 500))]);
/// assert_eq!((grade.to_string(), grade.reaches(80)), ("79.9".to_owned(), false));
/// // 79.96 is shown as 80.0, and does not certify at 80 either.
/// let grade = Grade::new(79.96);
/// assert_eq!((grade.to_string(), grade.reaches(80)), ("80.0".to_owned(), false));
/// let grade = grading::final_grade(&[Some(Score::new(1, 1)), Some(Score::new(2, 3))]);
/// assert_eq!((grade.shown(), grade.reaches(80)), (83.3, true));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Grade(f64);

impl Grade {
    /// `value`, from 0 to 100; outside that, the nearest end.
    #[must_use]
    pub fn new(value: f64) -> Self {
        Self(if value.is_nan() {
            0.0
        } else {
            value.clamp(0.0, 100.0)
        })
    }

    /// The grade, unrounded: what is compared with the grade that
    /// certifies.
    #[must_use]
    pub fn value(self) -> f64 {
        self.0
    }

    /// The grade as it is shown: rounded to one decimal, halves away from
    /// zero.
    #[must_use]
    pub fn shown(self) -> f64 {
        (self.0 * 10.0).round() / 10.0
    }

    /// Whether it is at or above `passing`, unrounded.
    #[must_use]
    pub fn reaches(self, passing: u8) -> bool {
        self.0 + TOLERANCE >= f64::from(passing)
    }
}

/// The schema of a grade: the number its JSON is, which a derived schema
/// of a newtype cannot bound.
#[cfg(feature = "utoipa")]
mod grade_schema {
    use super::Grade;
    use std::borrow::Cow;
    use utoipa::openapi::schema::{ObjectBuilder, Schema, Type};
    use utoipa::openapi::RefOr;
    use utoipa::{PartialSchema, ToSchema};

    impl PartialSchema for Grade {
        fn schema() -> RefOr<Schema> {
            ObjectBuilder::new()
                .schema_type(Type::Number)
                .description(Some(
                    "A final grade, from 0 to 100, with one decimal. Whether it certifies is compared unrounded: 79.96 reads 80.0 and does not certify at 80.",
                ))
                .minimum(Some(0.0))
                .maximum(Some(100.0))
                .into()
        }
    }

    impl ToSchema for Grade {
        fn name() -> Cow<'static, str> {
            "CertificationGrade".into()
        }
    }
}

impl std::fmt::Display for Grade {
    /// The grade as it is shown, with its one decimal: `80.0`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:.1}", self.shown())
    }
}

impl Serialize for Grade {
    /// The grade as it is shown: a number with one decimal.
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(self.shown())
    }
}

/// The final grade of a version's quizzes, each the best of its
/// attempts: their plain average, a quiz never taken counting as 0. Zero
/// for no quiz.
///
/// ```
/// use magic_certifications::{grading, Score};
///
/// // One quiz of ten taken, all right: 10.
/// let mut quizzes = vec![None; 10];
/// quizzes[0] = Some(Score::new(5, 5));
/// assert_eq!(grading::final_grade(&quizzes).value(), 10.0);
/// ```
#[must_use]
pub fn final_grade(quizzes: &[Option<Score>]) -> Grade {
    average(quizzes.iter().map(|q| q.map_or(0.0, Score::percent)))
}

/// Where an enrollment stands on one quiz of its version: the best of the
/// attempts it submitted, and how many it may still submit — one that is
/// open counts among those.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationQuizStanding,
        description = "Where an enrollment stands on one quiz, as its grade is worked out: the best of the attempts it submitted, and how many it may still submit."
    )
)]
#[non_exhaustive]
pub struct QuizStanding {
    /// The best of its submitted attempts; none before the first.
    pub best: Option<Score>,
    /// How many attempts it may still submit.
    #[cfg_attr(feature = "utoipa", schema(minimum = 0, maximum = 10))]
    pub attempts_left: u8,
}

impl QuizStanding {
    /// A quiz whose best is `best`, with `attempts_left` attempts left.
    #[must_use]
    pub fn new(best: Option<Score>, attempts_left: u8) -> Self {
        Self {
            best,
            attempts_left,
        }
    }
}

/// The highest final grade the enrollment can still have: 100 for every
/// quiz with an attempt left, and the best of each other, a quiz never
/// taken counting as 0.
#[must_use]
pub fn reachable(quizzes: &[QuizStanding]) -> Grade {
    average(quizzes.iter().map(|q| {
        if q.attempts_left > 0 {
            100.0
        } else {
            q.best.map_or(0.0, Score::percent)
        }
    }))
}

/// Where an enrollment stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationStatus,
        description = "Where an enrollment stands: in_progress (its grade does not certify yet, and still can), claimable (its grade certifies, and the certificate can be claimed), claimed (the certificate was claimed, and the grade no longer moves) or failed (its grade can no longer certify: its lessons stay open, and it takes no more attempts)."
    )
)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Status {
    /// Its grade does not certify yet, and still can.
    InProgress,
    /// Its grade certifies: the certificate can be claimed.
    Claimable,
    /// The certificate was claimed: the grade no longer moves.
    Claimed,
    /// Its grade can no longer certify: its lessons stay open, and it
    /// takes no more attempts.
    Failed,
}

/// Where an enrollment on `quizzes`, certified at `passing`, stands:
/// claimed when it was; claimable when its final grade reaches `passing`;
/// failed when the [highest it can still reach](reachable) does not; in
/// progress otherwise.
///
/// ```
/// use magic_certifications::grading::{self, QuizStanding};
/// use magic_certifications::{Score, Status};
///
/// let spent = |correct| QuizStanding::new(Some(Score::new(correct, 10)), 0);
/// // 10 and 6, nothing left: 80, which certifies at 80.
/// assert_eq!(grading::status(&[spent(10), spent(6)], 80, false), Status::Claimable);
/// // 10 and 5: 75, and nothing can raise it.
/// assert_eq!(grading::status(&[spent(10), spent(5)], 80, false), Status::Failed);
/// // 10 and 5 with an attempt left: 75, and 100 still reachable.
/// let open = QuizStanding::new(Some(Score::new(5, 10)), 1);
/// assert_eq!(grading::status(&[spent(10), open], 80, false), Status::InProgress);
/// ```
#[must_use]
pub fn status(quizzes: &[QuizStanding], passing: u8, claimed: bool) -> Status {
    if claimed {
        Status::Claimed
    } else if final_grade(&quizzes.iter().map(|q| q.best).collect::<Vec<_>>()).reaches(passing) {
        Status::Claimable
    } else if !reachable(quizzes).reaches(passing) {
        Status::Failed
    } else {
        Status::InProgress
    }
}

fn average(percents: impl ExactSizeIterator<Item = f64>) -> Grade {
    let n = percents.len();
    if n == 0 {
        return Grade::new(0.0);
    }
    // A syllabus holds at most 200 items, so `n` fits a u32 and is exact as an f64.
    let n = f64::from(u32::try_from(n).unwrap_or(u32::MAX));
    Grade::new(percents.sum::<f64>() / n)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn spent(correct: u16, asked: u16) -> QuizStanding {
        QuizStanding::new(Some(Score::new(correct, asked)), 0)
    }

    #[test]
    fn a_quiz_s_grade_is_its_best_attempt() {
        assert_eq!(best([Score::new(2, 5)]), Some(Score::new(2, 5)));
        assert_eq!(
            best([Score::new(2, 5), Score::new(5, 5), Score::new(4, 5)]),
            Some(Score::new(5, 5))
        );
        // A later attempt that scores less leaves the best.
        assert_eq!(
            best([Score::new(4, 5), Score::new(1, 5)]),
            Some(Score::new(4, 5))
        );
        assert_eq!(best([]), None);
    }

    #[test]
    fn the_final_grade_is_the_plain_average_a_quiz_never_taken_zero() {
        let mut ten = vec![None; 10];
        ten[3] = Some(Score::new(3, 3));
        assert_eq!(final_grade(&ten).value(), 10.0);
        assert_eq!(
            final_grade(&[Some(Score::new(1, 2)), Some(Score::new(3, 3))]).value(),
            75.0
        );
        // Plain: a quiz of two questions weighs what one of a hundred does.
        assert_eq!(
            final_grade(&[Some(Score::new(2, 2)), Some(Score::new(0, 100))]).value(),
            50.0
        );
        assert_eq!(final_grade(&[None, None]).value(), 0.0);
        assert_eq!(final_grade(&[]).value(), 0.0);
    }

    #[test]
    fn the_grade_is_shown_with_one_decimal_and_compared_unrounded() {
        // 2/3 of 100 is 66.666…, shown 66.7.
        let grade = final_grade(&[Some(Score::new(2, 3))]);
        assert_eq!(
            (grade.shown(), grade.to_string()),
            (66.7, "66.7".to_owned())
        );
        // 79.96 is shown as 80.0 and does not certify at 80.
        let grade = Grade::new(79.96);
        assert_eq!(
            (grade.to_string(), grade.reaches(80)),
            ("80.0".to_owned(), false)
        );
        assert_eq!(
            serde_json::to_value(grade).unwrap(),
            serde_json::json!(80.0)
        );
        assert!(Grade::new(80.0).reaches(80));
        assert!(!Grade::new(79.999_999).reaches(80));
    }

    #[test]
    fn exactly_the_certifying_grade_certifies_whatever_the_fractions() {
        // Thirds, sevenths and fifths that add up to exactly 80.
        let thirds = [
            Some(Score::new(2, 3)),
            Some(Score::new(3, 3)),
            Some(Score::new(11, 15)),
        ];
        assert!(
            final_grade(&thirds).reaches(80),
            "{:?}",
            final_grade(&thirds)
        );
        let sevenths = [
            Some(Score::new(4, 7)),
            Some(Score::new(7, 7)),
            Some(Score::new(6, 7)),
            Some(Score::new(5, 7)),
            Some(Score::new(6, 7)),
        ];
        // 4+7+6+5+6 = 28 of 35: 80.
        assert!(final_grade(&sevenths).reaches(80));
        assert_eq!(
            status(&sevenths.map(|s| QuizStanding::new(s, 0)), 80, false),
            Status::Claimable
        );
        // One less is 79.43: short.
        let short = [Some(Score::new(27, 35))];
        assert!(!final_grade(&short).reaches(80));
    }

    #[test]
    fn claimable_at_the_certifying_grade_not_below() {
        assert_eq!(status(&[spent(8, 10)], 80, false), Status::Claimable);
        assert_eq!(status(&[spent(79, 100)], 80, false), Status::Failed);
        // Claimable with attempts left too: the best so far certifies.
        let left = QuizStanding::new(Some(Score::new(9, 10)), 2);
        assert_eq!(status(&[left], 80, false), Status::Claimable);
        // At 100, only all right.
        assert_eq!(status(&[spent(99, 100)], 100, false), Status::Failed);
        assert_eq!(status(&[spent(1, 1)], 100, false), Status::Claimable);
        // Claimed stays claimed.
        assert_eq!(status(&[spent(0, 1)], 80, true), Status::Claimed);
    }

    #[test]
    fn failed_exactly_when_the_certifying_grade_is_out_of_reach() {
        // Three quizzes, the first two spent at 100 and 40, the third never
        // taken with attempts left: at most (100 + 40 + 100) / 3 = 80.
        let third = QuizStanding::new(None, 3);
        assert_eq!(
            status(&[spent(10, 10), spent(4, 10), third], 80, false),
            Status::InProgress
        );
        // At 30 the most is 76.7: failed.
        assert_eq!(
            status(&[spent(10, 10), spent(3, 10), third], 80, false),
            Status::Failed
        );
        assert_eq!(
            reachable(&[spent(10, 10), spent(3, 10), third]).shown(),
            76.7
        );
        // A quiz never taken and with no attempt left counts 0.
        assert_eq!(
            status(&[spent(10, 10), QuizStanding::new(None, 0)], 50, false),
            Status::Claimable
        );
        assert_eq!(
            status(&[spent(9, 10), QuizStanding::new(None, 0)], 50, false),
            Status::Failed
        );
        // Nothing taken yet: in progress.
        assert_eq!(
            status(&[QuizStanding::new(None, 3)], 80, false),
            Status::InProgress
        );
    }

    #[test]
    fn a_score_never_counts_more_right_than_asked() {
        assert_eq!(Score::new(7, 5), Score::new(5, 5));
        assert_eq!(Grade::new(120.0).value(), 100.0);
        assert_eq!(Grade::new(-1.0).value(), 0.0);
        assert_eq!(Grade::new(f64::NAN).value(), 0.0);
    }
}
