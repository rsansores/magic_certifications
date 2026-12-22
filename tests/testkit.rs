//! The fixtures an application's tests are given (`testkit`): each made
//! through the crate's own functions, in a database of its own.
#![cfg(feature = "testkit")]

use magic_certifications::{
    certificates, courses, enrollments, schema, testkit, Error, InvalidCode, Status, Validity,
};
use sqlx::PgPool;
use time::macros::date;

#[sqlx::test]
async fn a_course_is_published_taken_and_certified_with_no_write_of_the_test_s(pool: PgPool) {
    schema::install(&pool).await.unwrap();
    let mut conn = pool.acquire().await.unwrap();
    let content = testkit::content("Using the app");
    assert_eq!(content.publish_faults(), []);
    let version = testkit::published(&mut conn, &content).await.unwrap();
    assert!(version.is_published());
    assert_eq!(
        courses::newest_published(&mut conn, version.course)
            .await
            .unwrap(),
        Some(version.clone())
    );

    // An attempt with as many right as asked for, of the questions in the
    // order of the pool.
    let ana = testkit::enrolled(&mut conn, version.course, "ana")
        .await
        .unwrap();
    assert_eq!(ana.version, version.number);
    let attempt = testkit::attempted(&mut conn, ana.id, "basics", 1)
        .await
        .unwrap();
    let asked: Vec<&str> = attempt.questions.iter().map(|q| q.key.as_str()).collect();
    assert_eq!(asked, ["q1", "q2"]);
    let outcome = attempt.outcome.unwrap();
    assert_eq!((outcome.score.correct, outcome.score.asked), (1, 2));
    assert!(outcome.answers[0].right && !outcome.answers[1].right);
    let none = testkit::attempted(&mut conn, ana.id, "basics", 0)
        .await
        .unwrap();
    assert_eq!(none.outcome.unwrap().score.correct, 0);
    assert!(matches!(
        testkit::attempted(&mut conn, ana.id, "nowhere", 1).await,
        Err(Error::NoQuiz(_))
    ));

    // Passed: every quiz right, an attempt left open submitted first.
    let bea = testkit::enrolled(&mut conn, version.course, "bea")
        .await
        .unwrap();
    enrollments::start(&mut conn, bea.id, "basics", true, &mut testkit::first)
        .await
        .unwrap();
    let passed = testkit::passed(&mut conn, bea.id).await.unwrap();
    assert_eq!(passed.status, Status::Claimable);
    assert_eq!(passed.quizzes[0].attempts, 2);
    // With no attempt left, it says so as the crate does.
    let spent = testkit::passed(&mut conn, ana.id).await.unwrap();
    assert_eq!(spent.status, Status::Claimable);
    match testkit::passed(&mut conn, ana.id).await {
        Err(Error::Refused(invalid)) => assert_eq!(invalid.code(), InvalidCode::AttemptsSpent),
        other => panic!("not refused: {other:?}"),
    }

    // Certified: enrolled, passed and claimed, each with a number of its own.
    let today = date!(2026 - 12 - 15);
    let first = testkit::certified(&mut conn, version.course, "cid", "Cid Campeador", today)
        .await
        .unwrap();
    let second = testkit::certified(&mut conn, version.course, "dan", "Dan Díaz", today)
        .await
        .unwrap();
    assert_ne!(first.number, second.number);
    assert_eq!(
        (
            first.holder.as_str(),
            first.learner.as_str(),
            first.validity(today)
        ),
        ("Cid Campeador", "cid", Validity::Valid)
    );
    assert_eq!(
        certificates::of_learner(&mut conn, "dan").await.unwrap(),
        [second]
    );
}
