//! The features of the application a course's lessons cover, in a database
//! of their own: linked on a draft or a published version, copied to the
//! next draft, read back with their fingerprints, confirmed, and the coverage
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
    courses::publish(&mut conn, course, 1, None).await.unwrap();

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
async fn a_published_version_s_lessons_are_linked_like_a_draft_s(pool: PgPool) {
    let (mut conn, course) = draft(&pool).await;
    coverage::link(&mut conn, course, 1, "orders", &list(&[("a", "a1")]))
        .await
        .unwrap();
    courses::publish(&mut conn, course, 1, None).await.unwrap();

    let linked = coverage::link(
        &mut conn,
        course,
        1,
        "orders",
        &list(&[("a", "a2"), ("b", "b1")]),
    )
    .await
    .unwrap();
    assert_eq!(links(&linked), [("a", "a2"), ("b", "b1")]);
    coverage::link(&mut conn, course, 1, "billing", &list(&[("c", "c1")]))
        .await
        .unwrap();
    let unlinked = coverage::link(&mut conn, course, 1, "orders", &[])
        .await
        .unwrap();
    assert!(unlinked.features.is_empty());
    let lessons = coverage::lessons(&mut conn, course, 1).await.unwrap();
    assert!(lessons[0].features.is_empty());
    assert_eq!(links(&lessons[1]), [("c", "c1")]);

    // The version itself never changes.
    let version = courses::version(&mut conn, course, 1).await.unwrap();
    assert!(version.published_at.is_some());
    assert_eq!(version.content, content());
    assert!(matches!(
        coverage::link(&mut conn, course, 1, "nothing", &[]).await,
        Err(Error::NoLesson(k)) if k == "nothing"
    ));
    assert!(matches!(
        coverage::link(&mut conn, course, 2, "orders", &[]).await,
        Err(Error::NoVersion { number: 2, .. })
    ));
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
    courses::publish(&mut conn, course, 1, None).await.unwrap();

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

#[sqlx::test]
async fn every_version_s_lessons_are_read_at_once(pool: PgPool) {
    let (mut conn, course) = draft(&pool).await;
    coverage::link(&mut conn, course, 1, "orders", &list(&[("a", "a1")]))
        .await
        .unwrap();
    courses::publish(&mut conn, course, 1, None).await.unwrap();
    let next = courses::open_draft(&mut conn, course).await.unwrap();
    let mut fewer = next.content.clone();
    fewer.syllabus.retain(|item| item.key() != "orders");
    courses::save(&mut conn, course, 2, &fewer).await.unwrap();
    coverage::link(
        &mut conn,
        course,
        2,
        "billing",
        &list(&[("c", "c1"), ("b", "b1")]),
    )
    .await
    .unwrap();
    // Another course's links are not this one's.
    let other = courses::create(&mut conn, &content()).await.unwrap().course;
    coverage::link(&mut conn, other, 1, "orders", &list(&[("z", "z1")]))
        .await
        .unwrap();

    let all = coverage::lessons_of_course(&mut conn, course)
        .await
        .unwrap();
    let numbers: Vec<_> = all.iter().map(|v| v.number).collect();
    assert_eq!(numbers, [2, 1]);
    for version in &all {
        assert_eq!(
            version.lessons,
            coverage::lessons(&mut conn, course, version.number)
                .await
                .unwrap()
        );
    }
    let read: Vec<_> = all
        .iter()
        .map(|v| {
            (
                v.number,
                v.lessons
                    .iter()
                    .map(|l| (l.lesson.as_str(), links(l)))
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (2, vec![("billing", vec![("b", "b1"), ("c", "c1")])]),
            (1, vec![("orders", vec![("a", "a1")]), ("billing", vec![])]),
        ]
    );
}

#[sqlx::test]
async fn a_course_with_no_version_has_no_lessons_and_none_is_no_course(pool: PgPool) {
    let (mut conn, course) = draft(&pool).await;
    coverage::link(&mut conn, course, 1, "orders", &list(&[("a", "a1")]))
        .await
        .unwrap();
    courses::discard(&mut conn, course, 1).await.unwrap();
    assert_eq!(
        coverage::lessons_of_course(&mut conn, course)
            .await
            .unwrap()
            .len(),
        0
    );

    let none = CourseId(course.0 + 1000);
    assert!(matches!(
        coverage::lessons_of_course(&mut conn, none).await,
        Err(Error::NoCourse(id)) if id == none
    ));
}

#[sqlx::test]
async fn a_lesson_is_linked_unlinked_and_confirmed_one_feature_at_a_time(pool: PgPool) {
    let (mut conn, id) = draft(&pool).await;
    coverage::link(
        &mut conn,
        id,
        1,
        "orders",
        &list(&[("create", "c1"), ("edit", "e1")]),
    )
    .await
    .unwrap();

    // One more, the others as they were.
    let cancel = Feature::new("cancel", "CANCEL", "x1");
    let linked = coverage::link_feature(&mut conn, id, 1, "orders", &cancel)
        .await
        .unwrap();
    assert_eq!(
        links(&linked),
        [("cancel", "x1"), ("create", "c1"), ("edit", "e1")]
    );
    assert_eq!(
        coverage::lessons(&mut conn, id, 1).await.unwrap()[0],
        linked
    );
    // Linked again, it keeps its fingerprint of now.
    let linked = coverage::link_feature(
        &mut conn,
        id,
        1,
        "orders",
        &Feature::new("cancel", "CANCEL", "x2"),
    )
    .await
    .unwrap();
    assert_eq!(
        links(&linked),
        [("cancel", "x2"), ("create", "c1"), ("edit", "e1")]
    );

    // The application's list moves on: two of them changed.
    let now = list(&[("cancel", "x2"), ("create", "c2"), ("edit", "e2")]);
    let stale = coverage::coverage(&mut conn, id, 1, &now).await.unwrap();
    assert_eq!(stale.stale[0].changed.len(), 2);
    // One is confirmed: the other is still changed.
    let confirmed = coverage::confirm_feature(&mut conn, id, 1, "orders", &now[1])
        .await
        .unwrap();
    assert_eq!(
        links(&confirmed),
        [("cancel", "x2"), ("create", "c2"), ("edit", "e1")]
    );
    let stale = coverage::coverage(&mut conn, id, 1, &now).await.unwrap();
    assert_eq!(
        stale.stale[0]
            .changed
            .iter()
            .map(|f| f.key.as_str())
            .collect::<Vec<_>>(),
        ["edit"]
    );
    // Confirming what the lesson does not cover links nothing.
    let other = Feature::new("refund", "REFUND", "r1");
    let same = coverage::confirm_feature(&mut conn, id, 1, "orders", &other)
        .await
        .unwrap();
    assert_eq!(same, confirmed);

    // One is unlinked, the others as they were; again, nothing changes.
    let unlinked = coverage::unlink_feature(&mut conn, id, 1, "orders", "edit")
        .await
        .unwrap();
    assert_eq!(links(&unlinked), [("cancel", "x2"), ("create", "c2")]);
    assert_eq!(
        coverage::unlink_feature(&mut conn, id, 1, "orders", "edit")
            .await
            .unwrap(),
        unlinked
    );
    // The other lesson was never touched.
    assert_eq!(
        links(&coverage::lessons(&mut conn, id, 1).await.unwrap()[1]),
        []
    );

    // A published version's lesson, as a draft's.
    courses::publish(&mut conn, id, 1, None).await.unwrap();
    coverage::link_feature(&mut conn, id, 1, "billing", &other)
        .await
        .unwrap();
    coverage::confirm_feature(
        &mut conn,
        id,
        1,
        "billing",
        &Feature::new("refund", "REFUND", "r2"),
    )
    .await
    .unwrap();
    let billing = coverage::unlink_feature(&mut conn, id, 1, "billing", "none")
        .await
        .unwrap();
    assert_eq!(links(&billing), [("refund", "r2")]);

    // What is not there, and what cannot be linked, is named.
    assert_eq!(
        refused(
            coverage::link_feature(&mut conn, id, 1, "orders", &Feature::new("k", "T", " ")).await
        ),
        ("feature.fingerprint".into(), InvalidCode::Empty)
    );
    assert_eq!(
        refused(
            coverage::confirm_feature(&mut conn, id, 1, "orders", &Feature::new("", "T", "f"))
                .await
        ),
        ("feature.key".into(), InvalidCode::Empty)
    );
    assert!(matches!(
        coverage::link_feature(&mut conn, id, 1, "basics", &other).await,
        Err(Error::NoLesson(lesson)) if lesson == "basics"
    ));
    assert!(matches!(
        coverage::unlink_feature(&mut conn, id, 1, "nowhere", "refund").await,
        Err(Error::NoLesson(_))
    ));
    assert!(matches!(
        coverage::confirm_feature(&mut conn, id, 2, "orders", &other).await,
        Err(Error::NoVersion { number: 2, .. })
    ));
}

#[sqlx::test]
async fn a_link_keeps_its_feature_s_title_and_says_how_it_is_now(pool: PgPool) {
    use magic_certifications::Situation;
    let (mut conn, id) = draft(&pool).await;
    let then = [
        Feature::new("cancel", "Cancel an order", "x1"),
        Feature::new("create", "Create an order", "c1"),
        Feature::new("edit", "Edit an order", "e1"),
    ];
    let linked = coverage::link(&mut conn, id, 1, "orders", &then)
        .await
        .unwrap();
    let titles = |lesson: &LessonFeatures| {
        lesson
            .features
            .iter()
            .map(|l| l.title.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        titles(&linked),
        ["Cancel an order", "Create an order", "Edit an order"]
    );

    // The application renames one, changes another, and drops the third.
    let now = [
        Feature::new("cancel", "Call an order off", "x1"),
        Feature::new("create", "Create an order", "c2"),
    ];
    let situations = |lesson: &LessonFeatures| {
        lesson
            .situations(&now)
            .into_iter()
            .map(|l| (l.feature, l.title, l.situation))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        situations(&linked),
        [
            (
                "cancel".into(),
                "Call an order off".into(),
                Situation::Unchanged
            ),
            (
                "create".into(),
                "Create an order".into(),
                Situation::Changed
            ),
            // Gone from the list, it is still called what its link kept.
            ("edit".into(), "Edit an order".into(), Situation::Gone),
        ]
    );
    // The next draft's links keep their titles too.
    courses::publish(&mut conn, id, 1, None).await.unwrap();
    courses::open_draft(&mut conn, id).await.unwrap();
    let copied = coverage::lessons(&mut conn, id, 2).await.unwrap();
    assert_eq!(situations(&copied[0]), situations(&linked));
    let every = coverage::lessons_of_course(&mut conn, id).await.unwrap();
    assert_eq!(titles(&every[0].lessons[0]), titles(&linked));

    // Confirmed whole, the lesson keeps the titles of now and lets go of
    // the one that left; confirmed feature by feature, that one's alone.
    let one = coverage::confirm_feature(&mut conn, id, 2, "orders", &now[0])
        .await
        .unwrap();
    assert_eq!(
        titles(&one),
        ["Call an order off", "Create an order", "Edit an order"]
    );
    let whole = coverage::confirm(&mut conn, id, 1, "orders", &now)
        .await
        .unwrap();
    assert_eq!(titles(&whole), ["Call an order off", "Create an order"]);
    assert!(whole
        .situations(&now)
        .iter()
        .all(|l| l.situation == Situation::Unchanged));
}

/// How many features the lesson `orders` is linked to.
async fn covered(conn: &mut sqlx::PgConnection) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM magic_certifications.lesson_features WHERE lesson = 'orders'",
    )
    .fetch_one(conn)
    .await
    .unwrap()
}

#[sqlx::test]
async fn a_lesson_already_covering_the_most_features_is_linked_to_no_other(pool: PgPool) {
    use magic_certifications::limits::MOST_FEATURES;

    let (mut conn, course) = draft(&pool).await;
    sqlx::query(
        "INSERT INTO magic_certifications.lesson_features \
                (course_id, number, lesson, feature, fingerprint, title) \
         SELECT $1, 1, 'orders', 'f' || n, 'a1', 'F' FROM generate_series(1, $2) n",
    )
    .bind(course.0)
    .bind(i32::try_from(MOST_FEATURES).unwrap())
    .execute(&mut *conn)
    .await
    .unwrap();
    // One more is refused, and what was written for it is not kept.
    let more = Feature::new("one-more", "One more", "a1");
    assert_eq!(
        refused(coverage::link_feature(&mut conn, course, 1, "orders", &more).await),
        ("features".to_owned(), InvalidCode::TooMany)
    );
    assert_eq!(
        usize::try_from(covered(&mut conn).await).unwrap(),
        MOST_FEATURES
    );

    // One it covers already is linked again, to its fingerprint of now.
    let known = Feature::new("f1", "F", "a2");
    let linked = coverage::link_feature(&mut conn, course, 1, "orders", &known)
        .await
        .unwrap();
    assert_eq!(linked.features.len(), MOST_FEATURES);
    assert_eq!(
        usize::try_from(covered(&mut conn).await).unwrap(),
        MOST_FEATURES
    );
}
