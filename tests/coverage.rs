//! The features of the application a course's lessons cover, in a database
//! of their own: linked on a draft, copied to the next, read back with
//! their fingerprints, confirmed on a published version, and the coverage
//! of a version as the application's list of now has it.

use magic_certifications::{
    courses, coverage, schema, Choice, Content, CourseId, Error, Feature, InvalidCode, Item,
    Lesson, LessonFeatures, Link, Question, Quiz,
};
use sqlx::PgPool;

/// A version of two lessons and a quiz drawing 1 of 1 question.
fn content() -> Content {
    Content::new("Using the app")
        .item(Item::Lesson(Lesson::new("orders", "Orders", "orders.mp4")))
        .item(Item::Lesson(Lesson::new(
            "billing",
            "Billing",
            "billing.mp4",
        )))
        .item(Item::Quiz(Quiz::new("basics", "The basics", 1).question(
            Question::new(
                "q",
                "Q?",
                [
                    Choice::new("yes", "Yes", true),
                    Choice::new("no", "No", false),
                ],
            ),
        )))
}

/// The application's list: `(key, fingerprint)`, each titled by its key.
fn list(features: &[(&str, &str)]) -> Vec<Feature> {
    features
        .iter()
        .map(|(key, fingerprint)| Feature::new(*key, key.to_uppercase(), *fingerprint))
        .collect()
}

fn links(lesson: &LessonFeatures) -> Vec<(&str, &str)> {
    lesson
        .features
        .iter()
        .map(
            |Link {
                 feature,
                 fingerprint,
                 ..
             }| (feature.as_str(), fingerprint.as_str()),
        )
        .collect()
}

fn refused(result: Result<impl std::fmt::Debug, Error>) -> (String, InvalidCode) {
    match result {
        Err(Error::Refused(invalid)) => (invalid.part().to_owned(), invalid.code()),
        other => panic!("not refused: {other:?}"),
    }
}

async fn draft(pool: &PgPool) -> (sqlx::pool::PoolConnection<sqlx::Postgres>, CourseId) {
    schema::install(pool).await.unwrap();
    let mut conn = pool.acquire().await.unwrap();
    let version = courses::create(&mut conn, &content()).await.unwrap();
    (conn, version.course)
}

#[sqlx::test]
async fn a_lesson_links_to_features_and_reads_them_back(pool: PgPool) {
    let (mut conn, course) = draft(&pool).await;
    let linked = coverage::link(
        &mut conn,
        course,
        1,
        "orders",
        &list(&[("orders/create", "c1"), ("orders/cancel", "x1")]),
    )
    .await
    .unwrap();
    assert_eq!(linked.lesson, "orders");
    assert_eq!(linked.title, "Orders");
    assert_eq!(
        links(&linked),
        [("orders/cancel", "x1"), ("orders/create", "c1")]
    );

    let lessons = coverage::lessons(&mut conn, course, 1).await.unwrap();
    let read: Vec<_> = lessons
        .iter()
        .map(|l| (l.lesson.as_str(), links(l)))
        .collect();
    assert_eq!(
        read,
        [
            (
                "orders",
                vec![("orders/cancel", "x1"), ("orders/create", "c1")]
            ),
            ("billing", vec![]),
        ]
    );

    // Linked again, its features are the new ones; none unlinks it.
    let relinked = coverage::link(
        &mut conn,
        course,
        1,
        "orders",
        &list(&[("orders/create", "c2")]),
    )
    .await
    .unwrap();
    assert_eq!(links(&relinked), [("orders/create", "c2")]);
    let unlinked = coverage::link(&mut conn, course, 1, "orders", &[])
        .await
        .unwrap();
    assert!(unlinked.features.is_empty());
}

#[sqlx::test]
async fn what_cannot_be_linked_is_refused_and_named(pool: PgPool) {
    let (mut conn, course) = draft(&pool).await;
    let twice = list(&[("a", "1"), ("a", "2")]);
    assert_eq!(
        refused(coverage::link(&mut conn, course, 1, "orders", &twice).await),
        ("features[1].key".to_owned(), InvalidCode::DuplicateKey)
    );
    assert_eq!(
        refused(coverage::link(&mut conn, course, 1, "orders", &list(&[("a", " ")])).await),
        ("features[0].fingerprint".to_owned(), InvalidCode::Empty)
    );
    assert!(matches!(
        coverage::link(&mut conn, course, 1, "basics", &[]).await,
        Err(Error::NoLesson(key)) if key == "basics"
    ));
    assert!(matches!(
        coverage::link(&mut conn, course, 2, "orders", &[]).await,
        Err(Error::NoVersion { number: 2, .. })
    ));
    assert!(matches!(
        coverage::link(&mut conn, CourseId(99), 1, "orders", &[]).await,
        Err(Error::NoVersion { number: 1, .. })
    ));
    assert!(matches!(
        coverage::lessons(&mut conn, course, 2).await,
        Err(Error::NoVersion { number: 2, .. })
    ));
    assert!(matches!(
        coverage::confirm(&mut conn, course, 1, "nowhere", &[]).await,
        Err(Error::NoLesson(key)) if key == "nowhere"
    ));
    // Nothing of what was refused was written.
    let lessons = coverage::lessons(&mut conn, course, 1).await.unwrap();
    assert!(lessons.iter().all(|l| l.features.is_empty()));
}

#[sqlx::test]
async fn a_version_s_coverage_is_what_its_lessons_cover_of_the_list(pool: PgPool) {
    let (mut conn, course) = draft(&pool).await;
    let now = list(&[("a", "a1"), ("b", "b1"), ("c", "c1")]);
    coverage::link(&mut conn, course, 1, "orders", &now[..2])
        .await
        .unwrap();
    coverage::link(&mut conn, course, 1, "billing", &now[1..2])
        .await
        .unwrap();

    let answer = coverage::coverage(&mut conn, course, 1, &now)
        .await
        .unwrap();
    let covered: Vec<_> = answer
        .covered
        .iter()
        .map(|c| (c.key.as_str(), c.lessons.clone()))
        .collect();
    assert_eq!(
        covered,
        [
            ("a", vec!["orders".to_owned()]),
            ("b", vec!["orders".to_owned(), "billing".to_owned()]),
        ]
    );
    assert_eq!(answer.uncovered, now[2..]);
    assert_eq!(answer.share, Some(66.7));
    assert!(answer.stale.is_empty());

    // A list with nothing in it has no share.
    let empty = coverage::coverage(&mut conn, course, 1, &[]).await.unwrap();
    assert_eq!(empty.share, None);
    // The application's list is checked like a lesson's.
    assert_eq!(
        refused(coverage::coverage(&mut conn, course, 1, &list(&[("a", "")])).await),
        ("features[0].fingerprint".to_owned(), InvalidCode::Empty)
    );
}

#[sqlx::test]
async fn a_lesson_is_stale_until_its_video_is_confirmed(pool: PgPool) {
    let (mut conn, course) = draft(&pool).await;
    coverage::link(
        &mut conn,
        course,
        1,
        "orders",
        &list(&[("a", "a1"), ("b", "b1"), ("gone", "g1")]),
    )
    .await
    .unwrap();
    courses::publish(&mut conn, course, 1).await.unwrap();

    // The application changed `a` and no longer lists `gone`.
    let now = list(&[("a", "a2"), ("b", "b1")]);
    let answer = coverage::coverage(&mut conn, course, 1, &now)
        .await
        .unwrap();
    assert_eq!(answer.stale.len(), 1);
    assert_eq!(answer.stale[0].lesson, "orders");
    assert_eq!(answer.stale[0].changed, [Feature::new("a", "A", "a2")]);
    assert_eq!(answer.stale[0].gone, ["gone"]);

    // Confirmed on the published version: the fingerprints of now, and
    // what left the list let go.
    let confirmed = coverage::confirm(&mut conn, course, 1, "orders", &now)
        .await
        .unwrap();
    assert_eq!(links(&confirmed), [("a", "a2"), ("b", "b1")]);
    let answer = coverage::coverage(&mut conn, course, 1, &now)
        .await
        .unwrap();
    assert!(answer.stale.is_empty());
    assert_eq!(answer.share, Some(100.0));
}

#[sqlx::test]
async fn a_published_version_s_links_only_move_by_confirmation(pool: PgPool) {
    let (mut conn, course) = draft(&pool).await;
    coverage::link(&mut conn, course, 1, "orders", &list(&[("a", "a1")]))
        .await
        .unwrap();
    courses::publish(&mut conn, course, 1).await.unwrap();

    assert_eq!(
        refused(coverage::link(&mut conn, course, 1, "orders", &list(&[("b", "b1")])).await),
        ("version".to_owned(), InvalidCode::Published)
    );
    // Written by hand, the database refuses it too.
    let added = sqlx::query(
        "INSERT INTO magic_certifications.lesson_features VALUES ($1, 1, 'billing', 'b', 'b1')",
    )
    .bind(course.0)
    .execute(&mut *conn)
    .await
    .unwrap_err();
    assert_eq!(added.as_database_error().unwrap().code().unwrap(), "MCP01");
    let moved = sqlx::query(
        "UPDATE magic_certifications.lesson_features SET lesson = 'billing' WHERE course_id = $1",
    )
    .bind(course.0)
    .execute(&mut *conn)
    .await
    .unwrap_err();
    assert_eq!(moved.as_database_error().unwrap().code().unwrap(), "MCP01");
    sqlx::query(
        "UPDATE magic_certifications.lesson_features SET fingerprint = 'a2' WHERE course_id = $1",
    )
    .bind(course.0)
    .execute(&mut *conn)
    .await
    .unwrap();
    let lessons = coverage::lessons(&mut conn, course, 1).await.unwrap();
    assert_eq!(links(&lessons[0]), [("a", "a2")]);
    // Nor is the table truncated from under it.
    let truncated = sqlx::query("TRUNCATE magic_certifications.lesson_features")
        .execute(&mut *conn)
        .await
        .unwrap_err();
    assert_eq!(
        truncated.as_database_error().unwrap().code().unwrap(),
        "MCP01"
    );
}

#[sqlx::test]
async fn the_next_draft_copies_the_links_and_a_save_lets_a_removed_lesson_s_go(pool: PgPool) {
    let (mut conn, course) = draft(&pool).await;
    coverage::link(&mut conn, course, 1, "orders", &list(&[("a", "a1")]))
        .await
        .unwrap();
    coverage::link(&mut conn, course, 1, "billing", &list(&[("b", "b1")]))
        .await
        .unwrap();
    courses::publish(&mut conn, course, 1).await.unwrap();

    let next = courses::open_draft(&mut conn, course).await.unwrap();
    assert_eq!(next.number, 2);
    let copied = coverage::lessons(&mut conn, course, 2).await.unwrap();
    assert_eq!(links(&copied[0]), [("a", "a1")]);
    assert_eq!(links(&copied[1]), [("b", "b1")]);

    // The draft is linked anew, and its first version keeps its own.
    coverage::link(&mut conn, course, 2, "orders", &list(&[("c", "c1")]))
        .await
        .unwrap();
    let first = coverage::lessons(&mut conn, course, 1).await.unwrap();
    assert_eq!(links(&first[0]), [("a", "a1")]);

    // Saved without `billing`, the draft no longer links it.
    let mut fewer = next.content.clone();
    fewer.syllabus.retain(|item| item.key() != "billing");
    courses::save(&mut conn, course, 2, &fewer).await.unwrap();
    let rows: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM magic_certifications.lesson_features \
          WHERE course_id = $1 AND number = 2 AND lesson = 'billing'",
    )
    .bind(course.0)
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    assert_eq!(rows, 0);
    let saved = coverage::lessons(&mut conn, course, 2).await.unwrap();
    let read: Vec<_> = saved
        .iter()
        .map(|l| (l.lesson.as_str(), links(l)))
        .collect();
    assert_eq!(read, [("orders", vec![("c", "c1")])]);
}
