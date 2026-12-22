//! Learners taking a course in a database of their own: enrolled in a
//! version they keep until the application moves them to a newer one,
//! attempts drawn and graded by the version they were started in, the
//! lessons seen, the certificate claimed and the grade frozen, and an
//! enrollment that can no longer certify.

use magic_certifications::{
    courses, enrollments, schema, Answer, Choice, Content, CourseId, EnrollmentId, Error,
    InvalidCode, Item, Lesson, Question, Quiz, Settings, Status,
};
use sqlx::pool::PoolConnection;
use sqlx::{PgPool, Postgres};

/// A question whose first choice, `yes`, is the correct one.
fn question(key: &str) -> Question {
    Question::new(
        key,
        format!("{key}?"),
        [
            Choice::new("yes", "Yes", true),
            Choice::new("no", "No", false),
        ],
    )
}

/// A lesson, and two quizzes drawing 2 of 3 questions, 3 attempts each.
fn content(title: &str) -> Content {
    let quiz = |key: &str| {
        Item::Quiz(
            Quiz::new(key, key, 2)
                .question(question("q1"))
                .question(question("q2"))
                .question(question("q3")),
        )
    };
    Content::new(title)
        .item(Item::Lesson(Lesson::new(
            "welcome",
            "Welcome",
            "videos/welcome.mp4",
        )))
        .item(quiz("first"))
        .item(quiz("second"))
}

/// A published course of `content`.
async fn published(conn: &mut PoolConnection<Postgres>, content: &Content) -> CourseId {
    let draft = courses::create(conn, content).await.unwrap();
    courses::publish(conn, draft.course, draft.number, None)
        .await
        .unwrap();
    draft.course
}

/// A course whose version 1, `content`, is published, written as a build
/// older than the schema's version 7 wrote it: this build's own functions
/// read a column that version adds.
async fn kept(conn: &mut PoolConnection<Postgres>, content: &Content) -> CourseId {
    let id: i64 = sqlx::query_scalar(
        "WITH course AS ( \
           INSERT INTO magic_certifications.courses DEFAULT VALUES RETURNING id) \
         INSERT INTO magic_certifications.versions (course_id, number, content, published_at) \
         SELECT id, 1, $1, now() FROM course RETURNING course_id",
    )
    .bind(sqlx::types::Json(content))
    .fetch_one(&mut **conn)
    .await
    .unwrap();
    CourseId(id)
}

/// `learner` enrolled in version `number` of `course`, written as a build
/// older than the schema's version 7 wrote it.
async fn kept_enrollment(
    conn: &mut PoolConnection<Postgres>,
    course: CourseId,
    number: i32,
    learner: &str,
) -> EnrollmentId {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO magic_certifications.enrollments (course_id, number, learner) \
         VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(course.0)
    .bind(number)
    .bind(learner)
    .fetch_one(&mut **conn)
    .await
    .unwrap();
    EnrollmentId(id)
}

async fn installed(pool: &PgPool) -> PoolConnection<Postgres> {
    schema::install(pool).await.unwrap();
    pool.acquire().await.unwrap()
}

fn refused(result: Result<impl std::fmt::Debug, Error>) -> (String, InvalidCode) {
    match result {
        Err(Error::Refused(invalid)) => (invalid.part().to_owned(), invalid.code()),
        other => panic!("not refused: {other:?}"),
    }
}

/// The first of what is left, every time: the pool in its order.
fn first(_: usize) -> usize {
    0
}

/// Takes an attempt of `quiz`, answering `right` of its questions right.
async fn take(
    conn: &mut PoolConnection<Postgres>,
    id: EnrollmentId,
    quiz: &str,
    right: usize,
) -> magic_certifications::Attempt {
    let attempt = enrollments::start(conn, id, quiz, true, &mut first)
        .await
        .unwrap();
    let answers: Vec<Answer> = attempt
        .questions
        .iter()
        .enumerate()
        .map(|(i, q)| Answer::new(q.key.clone(), [if i < right { "yes" } else { "no" }]))
        .collect();
    enrollments::submit(conn, attempt.id, &answers)
        .await
        .unwrap()
}

#[sqlx::test]
async fn the_schema_installs_the_enrollments_every_column_commented(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let missing: Vec<(String, String)> = sqlx::query_as(
        "SELECT c.relname::text, a.attname::text \
           FROM pg_attribute a JOIN pg_class c ON c.oid = a.attrelid \
           JOIN pg_namespace n ON n.oid = c.relnamespace \
          WHERE n.nspname = 'magic_certifications' AND c.relkind = 'r' \
            AND c.relname IN ('enrollments', 'attempts', 'lessons_seen') \
            AND a.attnum > 0 AND NOT a.attisdropped \
            AND coalesce(col_description(c.oid, a.attnum), '') = ''",
    )
    .fetch_all(&mut *conn)
    .await
    .unwrap();
    assert_eq!(missing, []);
}

#[sqlx::test]
async fn a_database_of_the_first_version_takes_the_second_step_alone(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    sqlx::raw_sql(&schema::migration(1).unwrap())
        .execute(&mut *conn)
        .await
        .unwrap();
    // What the first version kept: a course, published.
    let course = kept(&mut conn, &content("Course")).await;
    sqlx::raw_sql(&schema::migration(2).unwrap())
        .execute(&mut *conn)
        .await
        .unwrap();
    let version: i32 =
        sqlx::query_scalar("SELECT version FROM magic_certifications.version WHERE id = 1")
            .fetch_one(&mut *conn)
            .await
            .unwrap();
    assert_eq!(version, 2);
    let id = kept_enrollment(&mut conn, course, 1, "ana").await;
    // An attempt as the second version keeps it: this build writes one only
    // in a database of its own version.
    let attempts: i64 = sqlx::query_scalar(
        "WITH written AS ( \
           INSERT INTO magic_certifications.attempts \
                  (enrollment_id, quiz, number, questions, honor_code_accepted_at, \
                   submitted_at, answers, correct) \
           VALUES ($1, 'first', 1, '[\"q1\", \"q2\"]', now(), now(), '[]', 0) \
           RETURNING 1) \
         SELECT count(*) FROM written",
    )
    .bind(id.0)
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    assert_eq!(attempts, 1);
}

#[sqlx::test]
async fn a_database_of_the_fifth_version_takes_the_sixth_step_alone(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    for step in 1..=5 {
        sqlx::raw_sql(&schema::migration(step).unwrap())
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    // What the fifth version kept: an enrollment in version 2 of a course,
    // with an attempt submitted and one open, neither saying its version.
    let course = kept(&mut conn, &content("First")).await;
    sqlx::query(
        "INSERT INTO magic_certifications.versions (course_id, number, content, published_at) \
         SELECT course_id, 2, content, now() FROM magic_certifications.versions \
          WHERE course_id = $1",
    )
    .bind(course.0)
    .execute(&mut *conn)
    .await
    .unwrap();
    let id = kept_enrollment(&mut conn, course, 2, "ana").await;
    sqlx::query(
        "INSERT INTO magic_certifications.attempts \
                (enrollment_id, quiz, number, questions, honor_code_accepted_at, \
                 submitted_at, answers, correct) \
         VALUES ($1, 'first', 1, '[\"q1\", \"q2\"]', now(), now(), \
                 '[{\"question\": \"q1\", \"choices\": [\"yes\"]}]', 1), \
                ($1, 'second', 1, '[\"q3\", \"q1\"]', now(), NULL, NULL, NULL)",
    )
    .bind(id.0)
    .execute(&mut *conn)
    .await
    .unwrap();

    // The sixth step, and those after it, which this build reads through.
    for step in 6..=schema::SCHEMA_VERSION {
        sqlx::raw_sql(&schema::migration(step).unwrap())
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    schema::verify(&mut conn).await.unwrap();

    // Each attempt was started in the version its enrollment takes.
    let attempts = enrollments::attempts(&mut conn, id).await.unwrap();
    assert_eq!(
        attempts
            .iter()
            .map(|a| (a.quiz.as_str(), a.version, a.is_submitted()))
            .collect::<Vec<_>>(),
        [("first", 2, true), ("second", 2, false)]
    );
    let progress = enrollments::progress(&mut conn, id).await.unwrap();
    assert_eq!(progress.quizzes[0].best.map(|s| s.correct), Some(1));
    assert_eq!(progress.quizzes[1].open, Some(attempts[1].id));
    assert_eq!(progress.seen, Vec::<String>::new());
}

#[sqlx::test]
async fn an_enrollment_keeps_its_version_when_a_newer_one_is_published(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = published(&mut conn, &content("First")).await;
    let enrolled = enrollments::enroll(&mut conn, course, "ana@example.com")
        .await
        .unwrap();
    assert_eq!(
        (enrolled.version, enrolled.learner.as_str()),
        (1, "ana@example.com")
    );
    let started = enrollments::start(&mut conn, enrolled.id, "first", true, &mut first)
        .await
        .unwrap();

    let draft = courses::open_draft(&mut conn, course).await.unwrap();
    let mut second = content("Second");
    second.syllabus.truncate(2);
    courses::save(&mut conn, course, draft.number, &second)
        .await
        .unwrap();
    courses::publish(&mut conn, course, draft.number, None)
        .await
        .unwrap();

    // The enrollment still takes version 1, its two quizzes and its title;
    // a new one takes version 2.
    let version = enrollments::version(&mut conn, enrolled.id).await.unwrap();
    assert_eq!((version.version, version.title.as_str()), (1, "First"));
    let progress = enrollments::progress(&mut conn, enrolled.id).await.unwrap();
    assert_eq!(progress.quizzes.len(), 2);
    let later = enrollments::enroll(&mut conn, course, "ana@example.com")
        .await
        .unwrap();
    assert_eq!(later.version, 2);
    let mine = enrollments::of_learner(&mut conn, "ana@example.com")
        .await
        .unwrap();
    assert_eq!(mine.iter().map(|e| e.version).collect::<Vec<_>>(), [2, 1]);

    // An attempt reads, later, exactly what it drew.
    let read = enrollments::attempt(&mut conn, started.id).await.unwrap();
    assert_eq!(read, started);
    assert_eq!(
        read.questions
            .iter()
            .map(|q| q.key.as_str())
            .collect::<Vec<_>>(),
        ["q1", "q2"]
    );
}

/// Publishes, as the next version of `course`, `content`.
async fn publish_next(conn: &mut PoolConnection<Postgres>, course: CourseId, content: &Content) {
    let draft = courses::open_draft(conn, course).await.unwrap();
    courses::save(conn, course, draft.number, content)
        .await
        .unwrap();
    courses::publish(conn, course, draft.number, None)
        .await
        .unwrap();
}

#[sqlx::test]
async fn the_application_moves_the_enrollments_in_progress_to_the_newest_version(pool: PgPool) {
    let mut conn = installed(&pool).await;
    // Two quizzes of two attempts each, certifying at 75.
    let settings = Settings::default().attempts(2).passing_grade(75);
    let course = published(&mut conn, &content("First").settings(settings)).await;
    let enroll = async |conn: &mut PoolConnection<Postgres>, learner: &str| {
        enrollments::enroll(conn, course, learner).await.unwrap().id
    };
    // Ana: 100 on the first, and the second left open.
    let ana = enroll(&mut conn, "ana").await;
    take(&mut conn, ana, "first", 2).await;
    let left_open = enrollments::start(&mut conn, ana, "second", true, &mut first)
        .await
        .unwrap();
    // Bea claimed; Cid failed: 0 twice on the first, at most 50.
    let bea = enroll(&mut conn, "bea").await;
    take(&mut conn, bea, "first", 2).await;
    take(&mut conn, bea, "second", 2).await;
    enrollments::claim(&mut conn, bea).await.unwrap();
    let cid = enroll(&mut conn, "cid").await;
    take(&mut conn, cid, "first", 0).await;
    take(&mut conn, cid, "first", 0).await;
    // Dan: the first left open.
    let dan = enroll(&mut conn, "dan").await;
    let dans = enrollments::start(&mut conn, dan, "first", true, &mut first)
        .await
        .unwrap();

    // Nothing newer is published yet: no one moves.
    assert_eq!(enrollments::advance(&mut conn, course).await.unwrap(), []);

    // Version 2: the first quiz's `q1` is now answered `no`, the second
    // quiz is gone, a third is new, and a quiz allows three attempts.
    let mut second = content("Second").settings(settings.attempts(3));
    let Item::Quiz(quiz) = &mut second.syllabus[1] else {
        unreachable!()
    };
    quiz.questions[0].choices[0].correct = false;
    quiz.questions[0].choices[1].correct = true;
    let Item::Quiz(quiz) = &mut second.syllabus[2] else {
        unreachable!()
    };
    quiz.key = "third".into();
    publish_next(&mut conn, course, &second).await;

    // Publishing moves no one: the application does.
    assert_eq!(
        enrollments::enrollment(&mut conn, ana)
            .await
            .unwrap()
            .version,
        1
    );
    let moved = enrollments::advance(&mut conn, course).await.unwrap();
    assert_eq!(
        moved.iter().map(|e| (e.id, e.version)).collect::<Vec<_>>(),
        [(ana, 2), (dan, 2)]
    );
    for over in [bea, cid] {
        assert_eq!(
            enrollments::enrollment(&mut conn, over)
                .await
                .unwrap()
                .version,
            1
        );
    }
    assert_eq!(enrollments::advance(&mut conn, course).await.unwrap(), []);

    // Ana takes version 2, with what she did: her 100 on the first, graded
    // by the quiz she took, and one attempt of it spent of the three it
    // allows now. The second no longer counts; the third was never taken.
    let version = enrollments::version(&mut conn, ana).await.unwrap();
    assert_eq!((version.version, version.title.as_str()), (2, "Second"));
    let progress = enrollments::progress(&mut conn, ana).await.unwrap();
    assert_eq!(
        progress
            .quizzes
            .iter()
            .map(|q| (
                q.quiz.as_str(),
                q.best.map(|s| (s.correct, s.asked)),
                q.attempts,
                q.attempts_left,
                q.open
            ))
            .collect::<Vec<_>>(),
        [
            ("first", Some((2, 2)), 1, 2, None),
            ("third", None, 0, 3, None)
        ]
    );
    assert_eq!(
        (progress.status, progress.grade.shown()),
        (Status::InProgress, 50.0)
    );

    // The attempt she left open is read and submitted as it was started,
    // and counts for nothing version 2 has.
    let read = enrollments::attempt(&mut conn, left_open.id).await.unwrap();
    assert_eq!(read, left_open);
    assert_eq!(read.version, 1);
    let submitted = enrollments::submit(
        &mut conn,
        left_open.id,
        &[Answer::new("q1", ["yes"]), Answer::new("q2", ["yes"])],
    )
    .await
    .unwrap();
    assert_eq!(submitted.outcome.unwrap().score.correct, 2);
    assert_eq!(
        enrollments::progress(&mut conn, ana).await.unwrap().grade,
        progress.grade
    );

    // A new attempt of the first is started in version 2 and graded by it:
    // `yes` to `q1` is wrong now. Her best is still the one she had.
    let again = take(&mut conn, ana, "first", 2).await;
    assert_eq!(
        (
            again.version,
            again.number,
            again.outcome.unwrap().score.correct
        ),
        (2, 2, 1)
    );
    let progress = enrollments::progress(&mut conn, ana).await.unwrap();
    assert_eq!(
        (
            progress.quizzes[0].best.map(|s| s.correct),
            progress.quizzes[0].attempts_left
        ),
        (Some(2), 1)
    );
    assert_eq!(
        enrollments::attempts(&mut conn, ana)
            .await
            .unwrap()
            .iter()
            .map(|a| (a.quiz.as_str(), a.version))
            .collect::<Vec<_>>(),
        [("first", 1), ("second", 1), ("first", 2)]
    );

    // Dan's attempt is still the one open of the quiz: he submits it, with
    // the answers of the version he started it in, and it counts.
    let progress = enrollments::progress(&mut conn, dan).await.unwrap();
    assert_eq!(progress.quizzes[0].open, Some(dans.id));
    assert_eq!(
        refused(enrollments::start(&mut conn, dan, "first", true, &mut first).await),
        ("quiz".into(), InvalidCode::AttemptOpen)
    );
    enrollments::submit(
        &mut conn,
        dans.id,
        &[Answer::new("q1", ["yes"]), Answer::new("q2", ["yes"])],
    )
    .await
    .unwrap();
    let progress = enrollments::progress(&mut conn, dan).await.unwrap();
    assert_eq!(
        (
            progress.quizzes[0].best.map(|s| s.correct),
            progress.quizzes[0].attempts_left
        ),
        (Some(2), 2)
    );

    // Those that were over stand where they stood.
    let claimed = enrollments::progress(&mut conn, bea).await.unwrap();
    assert_eq!(
        (claimed.status, claimed.quizzes.len()),
        (Status::Claimed, 2)
    );
    assert_eq!(
        enrollments::progress(&mut conn, cid).await.unwrap().status,
        Status::Failed
    );

    // A course with nothing published moves no one; no course is named.
    let unpublished = courses::create(&mut conn, &content("Soon")).await.unwrap();
    assert_eq!(
        enrollments::advance(&mut conn, unpublished.course)
            .await
            .unwrap(),
        []
    );
    assert!(matches!(
        enrollments::advance(&mut conn, CourseId(99)).await,
        Err(Error::NoCourse(CourseId(99)))
    ));
}

#[sqlx::test]
async fn the_lessons_a_learner_has_seen_are_listed_in_the_order_of_the_syllabus(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let lesson = |key: &str| Item::Lesson(Lesson::new(key, key, format!("videos/{key}.mp4")));
    let mut first_version = content("First");
    first_version.syllabus.push(lesson("more"));
    first_version.syllabus.push(lesson("last"));
    let course = published(&mut conn, &first_version).await;
    let id = enrollments::enroll(&mut conn, course, "ana")
        .await
        .unwrap()
        .id;
    let seen = async |conn: &mut PoolConnection<Postgres>| {
        enrollments::progress(conn, id).await.unwrap().seen
    };
    assert_eq!(seen(&mut conn).await, Vec::<String>::new());

    // Seen in any order, and again: listed once, as the syllabus orders them.
    for key in ["last", "welcome", "last"] {
        enrollments::see(&mut conn, id, key).await.unwrap();
    }
    assert_eq!(seen(&mut conn).await, ["welcome", "last"]);

    // Only a lesson of its version is seen: not a quiz, nor what it lacks.
    for key in ["first", "nope"] {
        assert!(matches!(
            enrollments::see(&mut conn, id, key).await,
            Err(Error::NoLesson(lesson)) if lesson == key
        ));
    }
    assert!(matches!(
        enrollments::see(&mut conn, EnrollmentId(9), "welcome").await,
        Err(Error::NoEnrollment(EnrollmentId(9)))
    ));

    // Moved to a version without `last`, what it still has stays seen; a
    // lesson seen there is added.
    let mut second = content("Second");
    second.syllabus.insert(0, lesson("intro"));
    publish_next(&mut conn, course, &second).await;
    enrollments::advance(&mut conn, course).await.unwrap();
    assert_eq!(seen(&mut conn).await, ["welcome"]);
    assert!(matches!(
        enrollments::see(&mut conn, id, "last").await,
        Err(Error::NoLesson(_))
    ));
    enrollments::see(&mut conn, id, "intro").await.unwrap();
    assert_eq!(seen(&mut conn).await, ["intro", "welcome"]);
}

#[sqlx::test]
async fn no_one_is_enrolled_in_a_course_with_nothing_published(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let draft = courses::create(&mut conn, &content("Soon")).await.unwrap();
    assert_eq!(
        refused(enrollments::enroll(&mut conn, draft.course, "ana").await),
        ("course".into(), InvalidCode::NotPublished)
    );
    assert_eq!(
        refused(enrollments::enroll(&mut conn, draft.course, " ").await),
        ("learner".into(), InvalidCode::Empty)
    );
    assert!(matches!(
        enrollments::enroll(&mut conn, CourseId(999), "ana").await,
        Err(Error::NoCourse(CourseId(999)))
    ));
}

#[sqlx::test]
async fn an_attempt_needs_the_honor_code_and_an_attempt_left(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = published(&mut conn, &content("Course")).await;
    let id = enrollments::enroll(&mut conn, course, "ana")
        .await
        .unwrap()
        .id;
    assert_eq!(
        refused(enrollments::start(&mut conn, id, "first", false, &mut first).await),
        ("honor_code".into(), InvalidCode::HonorCode)
    );
    assert!(matches!(
        enrollments::start(&mut conn, id, "third", true, &mut first).await,
        Err(Error::NoQuiz(_))
    ));

    // An attempt left half-answered stays open, with the same questions.
    let mut last = |bound: usize| bound - 1;
    let open = enrollments::start(&mut conn, id, "first", true, &mut last)
        .await
        .unwrap();
    assert_eq!((open.number, open.is_submitted()), (1, false));
    assert_eq!(
        refused(enrollments::start(&mut conn, id, "first", true, &mut first).await),
        ("quiz".into(), InvalidCode::AttemptOpen)
    );
    let progress = enrollments::progress(&mut conn, id).await.unwrap();
    assert_eq!(progress.quizzes[0].open, Some(open.id));
    assert_eq!(progress.quizzes[0].attempts_left, 3);
    assert_eq!(
        enrollments::attempt(&mut conn, open.id)
            .await
            .unwrap()
            .questions,
        open.questions
    );
    let answers: Vec<Answer> = open
        .questions
        .iter()
        .map(|q| Answer::new(q.key.clone(), ["no"]))
        .collect();
    let submitted = enrollments::submit(&mut conn, open.id, &answers)
        .await
        .unwrap();
    assert!(submitted.is_submitted());
    assert_eq!(
        refused(enrollments::submit(&mut conn, open.id, &answers).await),
        ("attempt".into(), InvalidCode::Submitted)
    );

    // The third attempt is taken; a fourth is refused.
    take(&mut conn, id, "first", 0).await;
    let third = take(&mut conn, id, "first", 2).await;
    assert_eq!(third.number, 3);
    assert_eq!(
        refused(enrollments::start(&mut conn, id, "first", true, &mut first).await),
        ("quiz".into(), InvalidCode::AttemptsSpent)
    );
    let progress = enrollments::progress(&mut conn, id).await.unwrap();
    let quiz = &progress.quizzes[0];
    assert_eq!((quiz.attempts, quiz.attempts_left, quiz.open), (3, 0, None));
    // The best of 0, 0 and 2 of 2.
    assert_eq!(quiz.best.map(|s| (s.correct, s.asked)), Some((2, 2)));
    assert_eq!(enrollments::attempts(&mut conn, id).await.unwrap().len(), 3);
}

#[sqlx::test]
async fn an_answer_is_to_what_the_attempt_asked(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = published(&mut conn, &content("Course")).await;
    let id = enrollments::enroll(&mut conn, course, "ana")
        .await
        .unwrap()
        .id;
    // Draws q1 and q2; q3 was not asked.
    let attempt = enrollments::start(&mut conn, id, "first", true, &mut first)
        .await
        .unwrap();
    assert_eq!(
        refused(enrollments::submit(&mut conn, attempt.id, &[Answer::new("q3", ["yes"])]).await),
        ("answers[0].question".into(), InvalidCode::NotAsked)
    );
    assert_eq!(
        refused(
            enrollments::submit(&mut conn, attempt.id, &[Answer::new("q1", ["yes", "no"])]).await
        ),
        ("answers[0].choices".into(), InvalidCode::SingleChoice)
    );
    // Still open, answered once and graded: q2 left unanswered is wrong.
    let submitted = enrollments::submit(&mut conn, attempt.id, &[Answer::new("q1", ["yes"])])
        .await
        .unwrap();
    let outcome = submitted.outcome.unwrap();
    assert_eq!((outcome.score.correct, outcome.score.asked), (1, 2));
    assert_eq!(
        outcome
            .answers
            .iter()
            .map(|m| (m.question.as_str(), m.right))
            .collect::<Vec<_>>(),
        [("q1", true), ("q2", false)]
    );
}

#[sqlx::test]
async fn a_learner_with_attempts_left_is_never_given_a_correct_choice(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = published(&mut conn, &content("Course")).await;
    let id = enrollments::enroll(&mut conn, course, "ana")
        .await
        .unwrap()
        .id;
    let attempt = take(&mut conn, id, "first", 1).await;
    let progress = enrollments::progress(&mut conn, id).await.unwrap();
    assert_eq!(progress.quizzes[0].attempts_left, 2);
    for json in [
        serde_json::to_value(&attempt).unwrap(),
        serde_json::to_value(enrollments::attempts(&mut conn, id).await.unwrap()).unwrap(),
        serde_json::to_value(&progress).unwrap(),
        serde_json::to_value(enrollments::version(&mut conn, id).await.unwrap()).unwrap(),
    ] {
        let text = json.to_string();
        assert!(
            !text.contains("correct\":true") && !text.contains("\"correct\":["),
            "{text}"
        );
        // A choice is shown by its key and text, never whether it is right.
        for question in json["questions"].as_array().into_iter().flatten() {
            for choice in question["choices"].as_array().unwrap() {
                assert_eq!(
                    choice.as_object().unwrap().keys().collect::<Vec<_>>(),
                    ["key", "text"]
                );
            }
        }
    }
    // The version, as the learner reads it: its quizzes hold no question.
    let coursework = enrollments::version(&mut conn, id).await.unwrap();
    let quizzes: Vec<_> = serde_json::to_value(&coursework).unwrap()["syllabus"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|step| step["kind"] == "quiz")
        .map(|quiz| {
            quiz.as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(
        quizzes,
        vec![vec!["description", "draws", "key", "kind", "title"]; 2]
    );
    assert!(coursework.lesson("welcome").is_some());
    // Which question was wrong, by its key.
    assert_eq!(
        attempt
            .outcome
            .unwrap()
            .answers
            .iter()
            .map(|m| m.right)
            .collect::<Vec<_>>(),
        [true, false]
    );
}

#[sqlx::test]
async fn the_certificate_is_claimed_at_the_grade_and_the_grade_freezes(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = published(&mut conn, &content("Course")).await;
    let id = enrollments::enroll(&mut conn, course, "ana")
        .await
        .unwrap()
        .id;
    // 100 and 50: 75, short of 80.
    take(&mut conn, id, "first", 2).await;
    take(&mut conn, id, "second", 1).await;
    let progress = enrollments::progress(&mut conn, id).await.unwrap();
    assert_eq!(
        (progress.grade.shown(), progress.status),
        (75.0, Status::InProgress)
    );
    assert_eq!(
        refused(enrollments::claim(&mut conn, id).await),
        ("enrollment".into(), InvalidCode::BelowPassing)
    );
    // 100 and 100: claimable, and claimed.
    take(&mut conn, id, "second", 2).await;
    assert_eq!(
        enrollments::progress(&mut conn, id).await.unwrap().status,
        Status::Claimable
    );
    // An attempt open as the certificate is claimed is never submitted.
    let open = enrollments::start(&mut conn, id, "first", true, &mut first)
        .await
        .unwrap();
    let claimed = enrollments::claim(&mut conn, id).await.unwrap();
    assert_eq!(claimed.status, Status::Claimed);
    assert_eq!(claimed.grade.shown(), 100.0);
    assert!(claimed.enrollment.claimed_at.is_some());
    assert_eq!(claimed.enrollment.grade.map(|g| g.shown()), Some(100.0));

    assert_eq!(
        refused(enrollments::claim(&mut conn, id).await),
        ("enrollment".into(), InvalidCode::Claimed)
    );
    assert_eq!(
        refused(enrollments::start(&mut conn, id, "second", true, &mut first).await),
        ("enrollment".into(), InvalidCode::Claimed)
    );
    assert_eq!(
        refused(enrollments::submit(&mut conn, open.id, &[]).await),
        ("enrollment".into(), InvalidCode::Claimed)
    );
    let after = enrollments::progress(&mut conn, id).await.unwrap();
    assert_eq!(
        (after.grade, after.status),
        (claimed.grade, Status::Claimed)
    );
}

#[sqlx::test]
async fn an_enrollment_fails_exactly_when_the_grade_is_out_of_reach(pool: PgPool) {
    let mut conn = installed(&pool).await;
    // Two quizzes of one attempt each, certifying at 75.
    let content = content("Course").settings(Settings::default().attempts(1).passing_grade(75));
    let course = published(&mut conn, &content).await;
    let id = enrollments::enroll(&mut conn, course, "ana")
        .await
        .unwrap()
        .id;
    // 50 on the first: at most (50 + 100) / 2 = 75, still reachable.
    take(&mut conn, id, "first", 1).await;
    assert_eq!(
        enrollments::progress(&mut conn, id).await.unwrap().status,
        Status::InProgress
    );
    // 0 on the first of another: at most 50, failed.
    let other = enrollments::enroll(&mut conn, course, "bea")
        .await
        .unwrap()
        .id;
    take(&mut conn, other, "first", 0).await;
    let progress = enrollments::progress(&mut conn, other).await.unwrap();
    assert_eq!(
        (progress.status, progress.grade.shown()),
        (Status::Failed, 0.0)
    );
    assert_eq!(
        refused(enrollments::start(&mut conn, other, "second", true, &mut first).await),
        ("enrollment".into(), InvalidCode::Failed)
    );
    assert_eq!(
        refused(enrollments::claim(&mut conn, other).await),
        ("enrollment".into(), InvalidCode::BelowPassing)
    );
    // Its lessons stay open.
    let version = enrollments::version(&mut conn, other).await.unwrap();
    assert!(version.lesson("welcome").is_some());
}

#[sqlx::test]
async fn what_is_not_there_is_named(pool: PgPool) {
    let mut conn = installed(&pool).await;
    assert!(matches!(
        enrollments::progress(&mut conn, EnrollmentId(9)).await,
        Err(Error::NoEnrollment(EnrollmentId(9)))
    ));
    assert!(matches!(
        enrollments::attempt(&mut conn, magic_certifications::AttemptId(9)).await,
        Err(Error::NoAttempt(_))
    ));
    assert!(matches!(
        enrollments::submit(&mut conn, magic_certifications::AttemptId(9), &[]).await,
        Err(Error::NoAttempt(_))
    ));
}

/// What stands of the quizzes of `id`: each one's key, its best as right of
/// asked, the attempts submitted, those left and whether one is open.
async fn standing(
    conn: &mut PoolConnection<Postgres>,
    id: EnrollmentId,
) -> (Status, f64, Vec<(String, Option<(u16, u16)>, u8, u8, bool)>) {
    let progress = enrollments::progress(conn, id).await.unwrap();
    (
        progress.status,
        progress.grade.shown(),
        progress
            .quizzes
            .iter()
            .map(|q| {
                (
                    q.quiz.clone(),
                    q.best.map(|s| (s.correct, s.asked)),
                    q.attempts,
                    q.attempts_left,
                    q.open.is_some(),
                )
            })
            .collect(),
    )
}

#[sqlx::test]
async fn an_enrollment_moved_stands_by_the_rules_of_the_version_it_takes(pool: PgPool) {
    let mut conn = installed(&pool).await;
    // Version 1: two quizzes of three attempts each, certifying at 75.
    let settings = Settings::default().attempts(3).passing_grade(75);
    let course = published(&mut conn, &content("First").settings(settings)).await;
    // Another course, which nothing here moves.
    let other = published(&mut conn, &content("Other")).await;
    let bob = enrollments::enroll(&mut conn, other, "bob")
        .await
        .unwrap()
        .id;
    publish_next(&mut conn, other, &content("Other, again")).await;

    let enroll = async |conn: &mut PoolConnection<Postgres>, learner: &str| {
        enrollments::enroll(conn, course, learner).await.unwrap().id
    };
    // Fay: 100 on the first, 0 on the second.
    let fay = enroll(&mut conn, "fay").await;
    take(&mut conn, fay, "first", 2).await;
    take(&mut conn, fay, "second", 0).await;
    // Gil: 50 twice on the first, and his third attempt left open.
    let gil = enroll(&mut conn, "gil").await;
    take(&mut conn, gil, "first", 1).await;
    take(&mut conn, gil, "first", 1).await;
    let gils = enrollments::start(&mut conn, gil, "first", true, &mut first)
        .await
        .unwrap();
    // Hal: 0 twice on the first, one attempt left.
    let hal = enroll(&mut conn, "hal").await;
    take(&mut conn, hal, "first", 0).await;
    take(&mut conn, hal, "first", 0).await;
    assert_eq!(standing(&mut conn, hal).await.0, Status::InProgress);

    // Version 2: the first quiz alone, of two attempts.
    let mut second = content("Second").settings(settings.attempts(2));
    second.syllabus.pop();
    publish_next(&mut conn, course, &second).await;
    let moved = enrollments::advance(&mut conn, course).await.unwrap();
    assert_eq!(
        moved.iter().map(|e| (e.id, e.version)).collect::<Vec<_>>(),
        [(fay, 2), (gil, 2), (hal, 2)]
    );

    // Fay now certifies: the quiz she missed is gone.
    assert_eq!(
        standing(&mut conn, fay).await,
        (
            Status::Claimable,
            100.0,
            vec![("first".into(), Some((2, 2)), 1, 1, false)]
        )
    );
    // Gil spent the two attempts version 2 allows, but the one he left open
    // is still his to submit: he has not failed, and starts no other.
    assert_eq!(
        standing(&mut conn, gil).await,
        (
            Status::InProgress,
            50.0,
            vec![("first".into(), Some((1, 2)), 2, 1, true)]
        )
    );
    assert_eq!(
        refused(enrollments::start(&mut conn, gil, "first", true, &mut first).await),
        ("quiz".into(), InvalidCode::AttemptOpen)
    );
    enrollments::submit(
        &mut conn,
        gils.id,
        &[Answer::new("q1", ["yes"]), Answer::new("q2", ["yes"])],
    )
    .await
    .unwrap();
    assert_eq!(
        standing(&mut conn, gil).await,
        (
            Status::Claimable,
            100.0,
            vec![("first".into(), Some((2, 2)), 3, 0, false)]
        )
    );
    // He claims in the version he was moved to.
    let claimed = enrollments::claim(&mut conn, gil).await.unwrap();
    assert_eq!(
        (claimed.status, claimed.enrollment.version),
        (Status::Claimed, 2)
    );
    let certificate = magic_certifications::certificates::claim(
        &mut conn,
        gil,
        "Gil",
        time::macros::date!(2026 - 12 - 21),
        &mut first,
    )
    .await
    .unwrap();
    assert_eq!(certificate.enrollment, gil);
    // Hal has no attempt left by version 2, and has failed.
    assert_eq!(
        standing(&mut conn, hal).await,
        (
            Status::Failed,
            0.0,
            vec![("first".into(), Some((0, 2)), 2, 0, false)]
        )
    );
    // The lessons stay open to both, and are seen.
    for over in [gil, hal] {
        enrollments::see(&mut conn, over, "welcome").await.unwrap();
        let progress = enrollments::progress(&mut conn, over).await.unwrap();
        assert_eq!(progress.seen, ["welcome"]);
    }

    // Fay takes the first again, in version 2.
    take(&mut conn, fay, "first", 1).await;

    // Version 3: the second quiz is back under its key, and a third is new.
    let mut third = content("Third").settings(settings.attempts(2));
    let Item::Quiz(mut quiz) = third.syllabus[2].clone() else {
        unreachable!()
    };
    quiz.key = "third".into();
    third.syllabus.push(Item::Quiz(quiz));
    publish_next(&mut conn, course, &third).await;
    let moved = enrollments::advance(&mut conn, course).await.unwrap();
    // Neither the one who claimed nor the one who failed is moved again.
    assert_eq!(
        moved.iter().map(|e| (e.id, e.version)).collect::<Vec<_>>(),
        [(fay, 3)]
    );
    for over in [gil, hal] {
        let enrollment = enrollments::enrollment(&mut conn, over).await.unwrap();
        assert_eq!(enrollment.version, 2);
    }
    // Fay no longer certifies. A key names a quiz for good: the second is
    // hers again with the attempt she spent on it in version 1, and the
    // third was never taken. Her attempts were started in two versions.
    assert_eq!(
        standing(&mut conn, fay).await,
        (
            Status::InProgress,
            33.3,
            vec![
                ("first".into(), Some((2, 2)), 2, 0, false),
                ("second".into(), Some((0, 2)), 1, 1, false),
                ("third".into(), None, 0, 2, false),
            ]
        )
    );
    assert_eq!(
        enrollments::attempts(&mut conn, fay)
            .await
            .unwrap()
            .iter()
            .map(|a| (a.quiz.as_str(), a.version))
            .collect::<Vec<_>>(),
        [("first", 1), ("second", 1), ("first", 2)]
    );

    // The other course's learner is where he was.
    let enrollment = enrollments::enrollment(&mut conn, bob).await.unwrap();
    assert_eq!(enrollment.version, 1);
    assert!(matches!(
        enrollments::advance(&mut conn, CourseId(999)).await,
        Err(Error::NoCourse(_))
    ));
}

#[sqlx::test]
async fn whoever_enrolls_while_a_version_is_published_starts_in_it(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = published(&mut conn, &content("First")).await;
    let ana = enrollments::enroll(&mut conn, course, "ana")
        .await
        .unwrap()
        .id;
    let draft = courses::open_draft(&mut conn, course).await.unwrap();

    // The application publishes and moves its learners in one transaction.
    let mut tx = pool.begin().await.unwrap();
    courses::publish(&mut tx, course, draft.number, None)
        .await
        .unwrap();
    let moved = enrollments::advance(&mut tx, course).await.unwrap();
    assert_eq!(moved.iter().map(|e| e.id).collect::<Vec<_>>(), [ana]);

    // Someone enrolls meanwhile: they wait for it.
    let waiting = tokio::spawn({
        let pool = pool.clone();
        async move {
            let mut conn = pool.acquire().await.unwrap();
            enrollments::enroll(&mut conn, course, "bea").await.unwrap()
        }
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!waiting.is_finished());
    tx.commit().await.unwrap();
    assert_eq!(waiting.await.unwrap().version, 2);
}

#[sqlx::test]
async fn whoever_is_being_enrolled_when_a_version_is_published_is_moved_to_it(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = published(&mut conn, &content("First")).await;
    let draft = courses::open_draft(&mut conn, course).await.unwrap();

    // Version 1 is held by someone else, so an enrollment in it waits
    // half-way: it read the newest version, and has not been written.
    let mut holder = pool.begin().await.unwrap();
    sqlx::query(
        "SELECT 1 FROM magic_certifications.versions \
          WHERE course_id = $1 AND number = 1 FOR UPDATE",
    )
    .bind(course.0)
    .execute(&mut *holder)
    .await
    .unwrap();
    let enrolling = tokio::spawn({
        let pool = pool.clone();
        async move {
            let mut conn = pool.acquire().await.unwrap();
            enrollments::enroll(&mut conn, course, "bea").await.unwrap()
        }
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!enrolling.is_finished());

    // The application publishes version 2 and moves its learners meanwhile:
    // it waits for the enrollment under way, and moves it.
    let publishing = tokio::spawn({
        let pool = pool.clone();
        async move {
            let mut tx = pool.begin().await.unwrap();
            courses::publish(&mut tx, course, draft.number, None)
                .await
                .unwrap();
            let moved = enrollments::advance(&mut tx, course).await.unwrap();
            tx.commit().await.unwrap();
            moved
        }
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!publishing.is_finished());
    holder.rollback().await.unwrap();

    let bea = enrolling.await.unwrap();
    assert_eq!(bea.version, 1);
    let moved = publishing.await.unwrap();
    assert_eq!(
        moved.iter().map(|e| (e.id, e.version)).collect::<Vec<_>>(),
        [(bea.id, 2)]
    );
}

#[sqlx::test]
async fn answers_are_saved_on_an_open_attempt_and_grade_nothing(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = published(&mut conn, &content("Course")).await;
    let id = enrollments::enroll(&mut conn, course, "ana")
        .await
        .unwrap()
        .id;
    let open = enrollments::start(&mut conn, id, "first", true, &mut first)
        .await
        .unwrap();
    assert_eq!(open.saved, []);

    // Saved, they are read back with the attempt, which stays open.
    let chosen = [Answer::new("q1", ["no"])];
    let saved = enrollments::save(&mut conn, open.id, &chosen)
        .await
        .unwrap();
    assert_eq!(saved.saved, chosen);
    assert!(!saved.is_submitted());
    assert_eq!(saved.questions, open.questions);
    assert_eq!(
        enrollments::attempt(&mut conn, open.id).await.unwrap(),
        saved
    );
    assert_eq!(enrollments::attempts(&mut conn, id).await.unwrap(), [saved]);
    // They grade nothing.
    let progress = enrollments::progress(&mut conn, id).await.unwrap();
    assert_eq!(progress.quizzes[0].best, None);
    assert_eq!(progress.quizzes[0].open, Some(open.id));

    // Saved again, they replace those saved before; none empties them.
    let both = [Answer::new("q2", ["yes"]), Answer::new("q1", ["yes"])];
    assert_eq!(
        enrollments::save(&mut conn, open.id, &both)
            .await
            .unwrap()
            .saved,
        both
    );
    // An answer the attempt would not take is not saved, as it is not
    // submitted: the attempt says so itself, with no database.
    let not_asked = [Answer::new("q3", ["yes"])];
    assert_eq!(
        refused(enrollments::save(&mut conn, open.id, &not_asked).await),
        ("answers[0].question".into(), InvalidCode::NotAsked)
    );
    let held = enrollments::attempt(&mut conn, open.id).await.unwrap();
    assert_eq!(held.saved, both);
    assert_eq!(held.check(&both), Ok(()));
    assert_eq!(
        held.check(&not_asked).unwrap_err().code(),
        InvalidCode::NotAsked
    );
    assert_eq!(
        held.check(&[Answer::new("q1", ["yes", "no"])])
            .unwrap_err()
            .part(),
        "answers[0].choices"
    );

    // Submitted, it is graded by what is submitted, not by what was saved,
    // and keeps nothing saved.
    let graded = enrollments::submit(&mut conn, open.id, &[Answer::new("q1", ["yes"])])
        .await
        .unwrap();
    assert_eq!(graded.saved, []);
    assert_eq!(graded.outcome.as_ref().unwrap().score.correct, 1);
    assert_eq!(
        refused(enrollments::save(&mut conn, open.id, &both).await),
        ("attempt".into(), InvalidCode::Submitted)
    );
    assert!(matches!(
        enrollments::save(&mut conn, magic_certifications::AttemptId(999), &[]).await,
        Err(Error::NoAttempt(_))
    ));
}

#[sqlx::test]
async fn answers_saved_while_an_attempt_is_submitted_wait_and_are_refused(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = published(&mut conn, &content("Course")).await;
    let id = enrollments::enroll(&mut conn, course, "ana")
        .await
        .unwrap()
        .id;
    let open = enrollments::start(&mut conn, id, "first", true, &mut first)
        .await
        .unwrap();

    // The attempt is submitted in a transaction not committed yet.
    let mut submitting = pool.begin().await.unwrap();
    enrollments::submit(&mut submitting, open.id, &[Answer::new("q1", ["yes"])])
        .await
        .unwrap();
    let saving = tokio::spawn({
        let pool = pool.clone();
        async move {
            let mut conn = pool.acquire().await.unwrap();
            enrollments::save(&mut conn, open.id, &[Answer::new("q1", ["no"])]).await
        }
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!saving.is_finished());
    submitting.commit().await.unwrap();

    // The save that waited finds it submitted, and changes nothing.
    assert_eq!(
        refused(saving.await.unwrap()),
        ("attempt".into(), InvalidCode::Submitted)
    );
    let graded = enrollments::attempt(&mut conn, open.id).await.unwrap();
    assert_eq!(graded.outcome.unwrap().score.correct, 1);
}

#[sqlx::test]
async fn the_progress_counts_the_lessons_seen_and_the_quizzes_taken(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let mut sectioned = content("Course");
    sectioned.syllabus.insert(
        0,
        Item::Section(magic_certifications::Section::new("start", "Start")),
    );
    let course = published(&mut conn, &sectioned).await;
    let id = enrollments::enroll(&mut conn, course, "ana")
        .await
        .unwrap()
        .id;
    let stands = |progress: &magic_certifications::Progress| {
        (progress.done, progress.steps, progress.percent())
    };
    // A lesson and two quizzes: the section is no step.
    let progress = enrollments::progress(&mut conn, id).await.unwrap();
    assert_eq!(stands(&progress), (0, 3, 0));
    enrollments::see(&mut conn, id, "welcome").await.unwrap();
    enrollments::see(&mut conn, id, "welcome").await.unwrap();
    let progress = enrollments::progress(&mut conn, id).await.unwrap();
    assert_eq!(stands(&progress), (1, 3, 33));
    // A quiz is done once an attempt of it is submitted, not while one is
    // open, and once however many are.
    let open = enrollments::start(&mut conn, id, "first", true, &mut first)
        .await
        .unwrap();
    let progress = enrollments::progress(&mut conn, id).await.unwrap();
    assert_eq!(stands(&progress), (1, 3, 33));
    enrollments::submit(&mut conn, open.id, &[]).await.unwrap();
    take(&mut conn, id, "first", 2).await;
    let progress = enrollments::progress(&mut conn, id).await.unwrap();
    assert_eq!(stands(&progress), (2, 3, 66));
    take(&mut conn, id, "second", 0).await;
    let progress = enrollments::progress(&mut conn, id).await.unwrap();
    assert_eq!(stands(&progress), (3, 3, 100));

    // Moved to a version that adds a lesson, it has one more step to do.
    let mut longer = sectioned.clone();
    longer
        .syllabus
        .push(Item::Lesson(Lesson::new("more", "More", "videos/more.mp4")));
    publish_next(&mut conn, course, &longer).await;
    enrollments::advance(&mut conn, course).await.unwrap();
    let progress = enrollments::progress(&mut conn, id).await.unwrap();
    assert_eq!(stands(&progress), (3, 4, 75));
}

#[sqlx::test]
async fn who_a_publication_would_move_is_read_before_it_and_locks_no_one(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let one_attempt = content("First").settings(Settings::default().attempts(1));
    let course = published(&mut conn, &one_attempt).await;
    let enroll = |learner: &'static str| {
        let pool = pool.clone();
        async move {
            let mut conn = pool.acquire().await.unwrap();
            enrollments::enroll(&mut conn, course, learner)
                .await
                .unwrap()
                .id
        }
    };
    // In progress: not started, and half-way. Over: claimed, and failed.
    let ana = enroll("ana").await;
    let bea = enroll("bea").await;
    take(&mut conn, bea, "first", 2).await;
    let cid = enroll("cid").await;
    take(&mut conn, cid, "first", 2).await;
    take(&mut conn, cid, "second", 2).await;
    enrollments::claim(&mut conn, cid).await.unwrap();
    let dan = enroll("dan").await;
    take(&mut conn, dan, "first", 0).await;
    let ids = |enrollments: &[magic_certifications::Enrollment]| {
        enrollments.iter().map(|e| e.id).collect::<Vec<_>>()
    };

    // Before there is a draft, no one is behind the version they take.
    assert_eq!(
        enrollments::would_advance(&mut conn, course, 1)
            .await
            .unwrap(),
        []
    );
    let draft = courses::open_draft(&mut conn, course).await.unwrap();
    let would = enrollments::would_advance(&mut conn, course, draft.number)
        .await
        .unwrap();
    assert_eq!(ids(&would), [ana, bea]);
    // They are answered as they are: no one was moved.
    assert!(would.iter().all(|e| e.version == 1));
    assert!(matches!(
        enrollments::would_advance(&mut conn, course, 9).await,
        Err(Error::NoVersion { number: 9, .. })
    ));
    assert!(matches!(
        enrollments::would_advance(&mut conn, CourseId(999), 1).await,
        Err(Error::NoVersion { .. })
    ));

    // It is read while the course is being published and a learner is
    // answering, without waiting for either; and neither waits for it.
    let mut publishing = pool.begin().await.unwrap();
    courses::publish(&mut publishing, course, draft.number, None)
        .await
        .unwrap();
    let mut answering = pool.begin().await.unwrap();
    enrollments::start(&mut answering, bea, "second", true, &mut first)
        .await
        .unwrap();
    let read = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        enrollments::would_advance(&mut conn, course, draft.number),
    )
    .await
    .expect("it waits for no lock")
    .unwrap();
    assert_eq!(ids(&read), [ana, bea]);
    answering.commit().await.unwrap();
    // The publication moves, in its transaction, those it said it would.
    let moved = enrollments::advance(&mut publishing, course).await.unwrap();
    publishing.commit().await.unwrap();
    assert_eq!(ids(&moved), ids(&read));
    assert_eq!(
        enrollments::would_advance(&mut conn, course, draft.number)
            .await
            .unwrap(),
        []
    );
}

#[sqlx::test]
async fn a_preview_draws_and_grades_as_an_attempt_does(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let content = content("Preview");
    let course = published(&mut conn, &content).await;
    let enrolled = enrollments::enroll(&mut conn, course, "ana").await.unwrap();
    let Item::Quiz(quiz) = &content.syllabus[1] else {
        unreachable!()
    };
    // The same numbers, twice: once for the attempt, once for the preview.
    let numbers = |seed: usize| {
        let mut n = seed;
        move |bound: usize| {
            n = n.wrapping_mul(31).wrapping_add(7);
            n % bound.max(1)
        }
    };
    let mut orders = Vec::new();
    // Every question right, then the first alone, then none answered.
    for (seed, right) in [(0, 2), (1, 1), (5, 0)] {
        let attempt = enrollments::start(&mut conn, enrolled.id, "first", true, &mut numbers(seed))
            .await
            .unwrap();
        let drawn = quiz.draw(&mut numbers(seed));
        assert_eq!(drawn, attempt.questions);
        let keys: Vec<&str> = drawn.iter().map(|q| q.key.as_str()).collect();
        orders.push(keys.join(" "));

        // What is no answer to it is refused alike, and grades nothing.
        let not_asked = ["q1", "q2", "q3"]
            .into_iter()
            .find(|key| !keys.contains(key))
            .unwrap();
        let wrong = [Answer::new(not_asked, ["yes"])];
        let previewed = quiz.grade(&keys, &wrong).unwrap_err();
        assert_eq!(
            refused(enrollments::submit(&mut conn, attempt.id, &wrong).await),
            (previewed.part().to_owned(), previewed.code())
        );

        let answers: Vec<Answer> = keys
            .iter()
            .take(right)
            .map(|key| Answer::new(*key, ["yes"]))
            .collect();
        let previewed = quiz.grade(&keys, &answers).unwrap();
        let submitted = enrollments::submit(&mut conn, attempt.id, &answers)
            .await
            .unwrap();
        assert_eq!(usize::from(previewed.score.correct), right);
        assert_eq!(Some(previewed), submitted.outcome);
    }
    // The numbers did draw differently, or the comparison held nothing.
    orders.dedup();
    assert!(orders.len() > 1, "{orders:?}");

    // A key given twice is asked once, as no attempt asks a question twice.
    let twice = quiz.grade(&["q1", "q1"], &[]).unwrap();
    assert_eq!((twice.score.asked, twice.answers.len()), (1, 1));
}
