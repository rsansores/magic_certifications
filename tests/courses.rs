//! Courses and their versions in a database of their own: the schema
//! installed, a draft saved and published, and a published version that
//! never changes, whatever writes to it.

use magic_certifications::limits::LONGEST_ADDRESS;
use magic_certifications::{
    address, courses, coverage, schema, Address, Choice, Content, CourseId, Coursework, Error,
    Feature, InvalidCode, Item, Lesson, Question, Quiz, Videos,
};
use sqlx::PgPool;
use time::OffsetDateTime;

/// A version of a lesson and a quiz drawing 1 of 2 questions.
fn content(title: &str) -> Content {
    let question = |key: &str| {
        Question::new(
            key,
            format!("{key}?"),
            [
                Choice::new("yes", "Yes", true),
                Choice::new("no", "No", false),
            ],
        )
    };
    Content::new(title)
        .item(Item::Lesson(Lesson::new(
            "welcome",
            "Welcome",
            "videos/welcome.mp4",
        )))
        .item(Item::Quiz(
            Quiz::new("basics", "The basics", 1)
                .question(question("q1"))
                .question(question("q2")),
        ))
}

async fn installed(pool: &PgPool) -> sqlx::pool::PoolConnection<sqlx::Postgres> {
    schema::install(pool).await.unwrap();
    pool.acquire().await.unwrap()
}

fn refused(result: Result<impl std::fmt::Debug, Error>) -> (String, InvalidCode) {
    match result {
        Err(Error::Refused(invalid)) => (invalid.part().to_owned(), invalid.code()),
        other => panic!("not refused: {other:?}"),
    }
}

#[sqlx::test]
async fn the_schema_installs_every_table_commented(pool: PgPool) {
    let mut conn = installed(&pool).await;
    // Twice is once.
    schema::install(&pool).await.unwrap();
    schema::verify(&mut conn).await.unwrap();

    let tables: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT c.relname::text, obj_description(c.oid, 'pg_class') \
           FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
          WHERE n.nspname = 'magic_certifications' AND c.relkind = 'r' ORDER BY 1",
    )
    .fetch_all(&mut *conn)
    .await
    .unwrap();
    let names: Vec<_> = tables.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "attempts",
            "certificates",
            "courses",
            "enrollments",
            "lesson_features",
            "lessons_seen",
            "version",
            "versions"
        ]
    );
    for (table, comment) in &tables {
        assert!(
            comment.as_deref().is_some_and(|c| !c.is_empty()),
            "{table} has no comment"
        );
    }

    let columns: Vec<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT c.relname::text, a.attname::text, col_description(c.oid, a.attnum) \
           FROM pg_attribute a JOIN pg_class c ON c.oid = a.attrelid \
           JOIN pg_namespace n ON n.oid = c.relnamespace \
          WHERE n.nspname = 'magic_certifications' AND c.relkind = 'r' \
            AND a.attnum > 0 AND NOT a.attisdropped",
    )
    .fetch_all(&mut *conn)
    .await
    .unwrap();
    assert!(columns.len() >= 9);
    for (table, column, comment) in &columns {
        assert!(
            comment.as_deref().is_some_and(|c| !c.is_empty()),
            "{table}.{column} has no comment"
        );
    }

    let version: i32 =
        sqlx::query_scalar("SELECT version FROM magic_certifications.version WHERE id = 1")
            .fetch_one(&mut *conn)
            .await
            .unwrap();
    assert_eq!(version, schema::SCHEMA_VERSION);
}

#[sqlx::test]
async fn a_database_without_the_schema_or_with_another_is_refused(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    assert!(matches!(
        schema::verify(&mut conn).await,
        Err(Error::Schema(_))
    ));

    sqlx::query("CREATE SCHEMA magic_certifications")
        .execute(&mut *conn)
        .await
        .unwrap();
    assert!(matches!(
        schema::install(&pool).await,
        Err(Error::Schema(_))
    ));
    assert!(matches!(
        schema::verify(&mut conn).await,
        Err(Error::Schema(_))
    ));
}

#[sqlx::test]
async fn a_later_build_s_schema_is_refused(pool: PgPool) {
    let mut conn = installed(&pool).await;
    sqlx::query("UPDATE magic_certifications.version SET version = version + 1")
        .execute(&mut *conn)
        .await
        .unwrap();
    assert!(matches!(
        schema::install(&pool).await,
        Err(Error::Schema(_))
    ));
    assert!(matches!(
        schema::verify(&mut conn).await,
        Err(Error::Schema(_))
    ));
}

#[sqlx::test]
async fn a_course_is_created_with_a_draft_saved_until_it_is_published(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let draft = courses::create(&mut conn, &Content::new("Soon"))
        .await
        .unwrap();
    assert_eq!((draft.number, draft.is_published()), (1, false));
    let id = draft.course;

    let course = courses::course(&mut conn, id).await.unwrap();
    assert_eq!(
        (course.title.as_str(), course.published, course.draft),
        ("Soon", None, Some(1))
    );
    assert_eq!(
        courses::newest_published(&mut conn, id).await.unwrap(),
        None
    );

    // A draft with no quiz is saved, and not published.
    assert_eq!(
        refused(courses::publish(&mut conn, id, 1).await),
        ("syllabus".into(), InvalidCode::NoQuiz)
    );

    let saved = courses::save(&mut conn, id, 1, &content("Using the app"))
        .await
        .unwrap();
    assert_eq!(saved.content, content("Using the app"));
    assert_eq!(courses::version(&mut conn, id, 1).await.unwrap(), saved);

    let published = courses::publish(&mut conn, id, 1).await.unwrap();
    assert!(published
        .published_at
        .is_some_and(|at| at <= OffsetDateTime::now_utc()));
    assert_eq!(published.content, saved.content);
    assert_eq!(
        courses::newest_published(&mut conn, id).await.unwrap(),
        Some(published.clone())
    );
    let course = courses::course(&mut conn, id).await.unwrap();
    assert_eq!(
        (course.title.as_str(), course.published, course.draft),
        ("Using the app", Some(1), None)
    );
}

#[sqlx::test]
async fn what_does_not_check_is_never_written(pool: PgPool) {
    let mut conn = installed(&pool).await;
    assert_eq!(
        refused(courses::create(&mut conn, &Content::new(" ")).await),
        ("title".into(), InvalidCode::Empty)
    );
    assert!(courses::courses(&mut conn).await.unwrap().is_empty());

    let id = courses::create(&mut conn, &content("A"))
        .await
        .unwrap()
        .course;
    let mut bad = content("B");
    let Item::Quiz(quiz) = &mut bad.syllabus[1] else {
        unreachable!()
    };
    quiz.draws = 0;
    assert_eq!(
        refused(courses::save(&mut conn, id, 1, &bad).await),
        ("syllabus[1].draws".into(), InvalidCode::Draws)
    );
    assert_eq!(
        courses::version(&mut conn, id, 1).await.unwrap().content,
        content("A")
    );
}

#[sqlx::test]
async fn a_draft_saves_what_is_not_publishable_yet_and_publishes_it_once_it_is(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let mut draft = content("A");
    let Item::Lesson(lesson) = &mut draft.syllabus[0] else {
        unreachable!()
    };
    lesson.video = String::new();
    let Item::Quiz(quiz) = &mut draft.syllabus[1] else {
        unreachable!()
    };
    quiz.draws = u16::try_from(quiz.questions.len()).unwrap() + 1;
    let id = courses::create(&mut conn, &draft).await.unwrap().course;

    assert_eq!(
        refused(courses::publish(&mut conn, id, 1).await),
        ("syllabus[0].video".into(), InvalidCode::NoVideo)
    );
    let Item::Lesson(lesson) = &mut draft.syllabus[0] else {
        unreachable!()
    };
    lesson.video = "videos/welcome.mp4".into();
    courses::save(&mut conn, id, 1, &draft).await.unwrap();
    assert_eq!(
        refused(courses::publish(&mut conn, id, 1).await),
        ("syllabus[1].draws".into(), InvalidCode::Draws)
    );
    assert!(courses::version(&mut conn, id, 1)
        .await
        .unwrap()
        .published_at
        .is_none());

    courses::save(&mut conn, id, 1, &content("A"))
        .await
        .unwrap();
    assert!(courses::publish(&mut conn, id, 1)
        .await
        .unwrap()
        .published_at
        .is_some());
}

#[sqlx::test]
async fn a_published_version_refuses_every_write_of_the_crate(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let id = courses::create(&mut conn, &content("A"))
        .await
        .unwrap()
        .course;
    let published = courses::publish(&mut conn, id, 1).await.unwrap();

    let at_version = ("version".to_owned(), InvalidCode::Published);
    assert_eq!(
        refused(courses::save(&mut conn, id, 1, &content("B")).await),
        at_version
    );
    assert_eq!(
        refused(courses::publish(&mut conn, id, 1).await),
        at_version
    );
    assert_eq!(courses::version(&mut conn, id, 1).await.unwrap(), published);
}

#[sqlx::test]
async fn a_published_version_refuses_every_write_of_the_database(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let id = courses::create(&mut conn, &content("A"))
        .await
        .unwrap()
        .course;
    let published = courses::publish(&mut conn, id, 1).await.unwrap();

    for statement in [
        "UPDATE magic_certifications.versions SET content = '{\"title\": \"B\"}' WHERE course_id = $1",
        "UPDATE magic_certifications.versions SET published_at = NULL WHERE course_id = $1",
        "UPDATE magic_certifications.versions SET published_at = now() WHERE course_id = $1",
        "UPDATE magic_certifications.versions SET number = 7 WHERE course_id = $1",
        "DELETE FROM magic_certifications.versions WHERE course_id = $1",
    ] {
        let error = sqlx::query(statement)
            .bind(id.0)
            .execute(&mut *conn)
            .await
            .unwrap_err();
        assert_eq!(
            error.as_database_error().and_then(|e| e.code()).as_deref(),
            Some("MCP01"),
            "{statement}"
        );
        // The crate reads the database's refusal as its own.
        assert_eq!(
            refused(Err::<(), _>(Error::from(error))),
            ("version".into(), InvalidCode::Published)
        );
    }
    // Nor are the versions truncated, alone — which the enrollments'
    // foreign key refuses first — or with what refers to them.
    assert!(sqlx::query("TRUNCATE magic_certifications.versions")
        .execute(&mut *conn)
        .await
        .is_err());
    for statement in [
        "TRUNCATE magic_certifications.versions CASCADE",
        "TRUNCATE magic_certifications.courses CASCADE",
    ] {
        let error = sqlx::query(statement)
            .execute(&mut *conn)
            .await
            .unwrap_err();
        assert_eq!(
            error.as_database_error().and_then(|e| e.code()).as_deref(),
            Some("MCP01"),
            "{statement}"
        );
    }
    // Nor is its course deleted from under it.
    assert!(
        sqlx::query("DELETE FROM magic_certifications.courses WHERE id = $1")
            .bind(id.0)
            .execute(&mut *conn)
            .await
            .is_err()
    );
    assert_eq!(courses::version(&mut conn, id, 1).await.unwrap(), published);
}

#[sqlx::test]
async fn a_draft_is_changed_by_the_database_as_by_the_crate(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let id = courses::create(&mut conn, &content("A"))
        .await
        .unwrap()
        .course;
    sqlx::query("UPDATE magic_certifications.versions SET content = '{\"title\": \"B\"}' WHERE course_id = $1")
        .bind(id.0)
        .execute(&mut *conn)
        .await
        .unwrap();
    assert_eq!(
        courses::version(&mut conn, id, 1).await.unwrap().content,
        Content::new("B")
    );
}

#[sqlx::test]
async fn the_next_version_is_a_draft_copied_from_the_newest_published(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let id = courses::create(&mut conn, &content("First"))
        .await
        .unwrap()
        .course;

    // Version 1 is still a draft.
    assert_eq!(
        refused(courses::open_draft(&mut conn, id).await),
        ("course".into(), InvalidCode::DraftOpen)
    );
    courses::publish(&mut conn, id, 1).await.unwrap();

    let second = courses::open_draft(&mut conn, id).await.unwrap();
    assert_eq!((second.number, second.is_published()), (2, false));
    assert_eq!(second.content, content("First"));
    assert_eq!(
        refused(courses::open_draft(&mut conn, id).await),
        ("course".into(), InvalidCode::DraftOpen)
    );

    courses::save(&mut conn, id, 2, &content("Second"))
        .await
        .unwrap();
    // Whoever starts now starts the first, until the second is published.
    assert_eq!(
        courses::newest_published(&mut conn, id)
            .await
            .unwrap()
            .unwrap()
            .number,
        1
    );
    let course = courses::course(&mut conn, id).await.unwrap();
    assert_eq!(
        (course.title.as_str(), course.published, course.draft),
        ("Second", Some(1), Some(2))
    );
    courses::publish(&mut conn, id, 2).await.unwrap();
    assert_eq!(
        courses::newest_published(&mut conn, id)
            .await
            .unwrap()
            .unwrap()
            .number,
        2
    );
    // The first is as it was published.
    assert_eq!(
        courses::version(&mut conn, id, 1).await.unwrap().content,
        content("First")
    );

    let versions = courses::versions(&mut conn, id).await.unwrap();
    let listed: Vec<_> = versions
        .iter()
        .map(|v| (v.number, v.title.as_str(), v.published_at.is_some()))
        .collect();
    assert_eq!(listed, [(2, "Second", true), (1, "First", true)]);
}

#[sqlx::test]
async fn a_draft_is_discarded_with_its_links_and_the_next_is_opened_again(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let id = courses::create(&mut conn, &content("First"))
        .await
        .unwrap()
        .course;

    courses::publish(&mut conn, id, 1).await.unwrap();
    assert_eq!(
        refused(courses::discard(&mut conn, id, 1).await),
        ("version".into(), InvalidCode::Published)
    );

    // The draft links its lesson to one feature; the published version,
    // linked while the draft is open, to another, which the draft keeps out.
    courses::open_draft(&mut conn, id).await.unwrap();
    courses::save(&mut conn, id, 2, &content("Second"))
        .await
        .unwrap();
    coverage::link(
        &mut conn,
        id,
        2,
        "welcome",
        &[Feature::new("orders/create", "Create an order", "f1")],
    )
    .await
    .unwrap();
    coverage::link(
        &mut conn,
        id,
        1,
        "welcome",
        &[Feature::new("orders/cancel", "Cancel an order", "c1")],
    )
    .await
    .unwrap();

    let discarded = courses::discard(&mut conn, id, 2).await.unwrap();
    assert_eq!(
        (discarded.number, discarded.content),
        (2, content("Second"))
    );
    let listed: Vec<_> = courses::versions(&mut conn, id)
        .await
        .unwrap()
        .iter()
        .map(|v| v.number)
        .collect();
    assert_eq!(listed, [1]);
    let course = courses::course(&mut conn, id).await.unwrap();
    assert_eq!(
        (course.title.as_str(), course.published, course.draft),
        ("First", Some(1), None)
    );
    let links: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM magic_certifications.lesson_features WHERE course_id = $1 AND number = 2",
    )
    .bind(id.0)
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    assert_eq!(links, 0);
    assert_eq!(linked(&mut conn, id, 1).await, ["orders/cancel"]);
    assert!(matches!(
        courses::discard(&mut conn, id, 2).await,
        Err(Error::NoVersion { number: 2, .. })
    ));

    // The next draft is number 2 again, copied from the first, links and all.
    let again = courses::open_draft(&mut conn, id).await.unwrap();
    assert_eq!((again.number, again.content), (2, content("First")));
    assert_eq!(linked(&mut conn, id, 2).await, ["orders/cancel"]);
}

#[sqlx::test]
async fn a_course_s_only_draft_is_discarded_and_version_1_is_opened_again(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let id = courses::create(&mut conn, &content("First"))
        .await
        .unwrap()
        .course;
    coverage::link(
        &mut conn,
        id,
        1,
        "welcome",
        &[Feature::new("orders/create", "Create an order", "f1")],
    )
    .await
    .unwrap();

    let discarded = courses::discard(&mut conn, id, 1).await.unwrap();
    assert_eq!((discarded.number, discarded.content), (1, content("First")));
    assert!(courses::versions(&mut conn, id).await.unwrap().is_empty());
    let course = courses::course(&mut conn, id).await.unwrap();
    assert_eq!(
        (course.title.as_str(), course.published, course.draft),
        ("", None, None)
    );
    assert_eq!(
        courses::newest_published(&mut conn, id).await.unwrap(),
        None
    );
    assert!(matches!(
        courses::discard(&mut conn, id, 1).await,
        Err(Error::NoVersion { number: 1, .. })
    ));

    // Nothing to copy: version 1 is opened again with its content, checked,
    // and linked to nothing.
    assert_eq!(
        refused(courses::open_draft(&mut conn, id).await),
        ("course".into(), InvalidCode::NotPublished)
    );
    assert_eq!(
        refused(courses::open_first(&mut conn, id, &Content::new("")).await),
        ("title".into(), InvalidCode::Empty)
    );
    assert!(courses::versions(&mut conn, id).await.unwrap().is_empty());
    let again = courses::open_first(&mut conn, id, &content("Again"))
        .await
        .unwrap();
    assert_eq!((again.number, again.content), (1, content("Again")));
    let links: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM magic_certifications.lesson_features WHERE course_id = $1",
    )
    .bind(id.0)
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    assert_eq!(links, 0);
    assert_eq!(
        refused(courses::open_draft(&mut conn, id).await),
        ("course".into(), InvalidCode::DraftOpen)
    );
    assert_eq!(
        refused(courses::open_first(&mut conn, id, &content("Third")).await),
        ("course".into(), InvalidCode::DraftOpen)
    );
    courses::publish(&mut conn, id, 1).await.unwrap();
    assert_eq!(
        refused(courses::open_first(&mut conn, id, &content("Third")).await),
        ("course".into(), InvalidCode::Published)
    );
    let course = courses::course(&mut conn, id).await.unwrap();
    assert_eq!(
        (course.title.as_str(), course.published, course.draft),
        ("Again", Some(1), None)
    );
}

/// The features the lesson `welcome` of a version is linked to.
async fn linked(conn: &mut sqlx::PgConnection, id: CourseId, number: i32) -> Vec<String> {
    coverage::lessons(conn, id, number)
        .await
        .unwrap()
        .into_iter()
        .find(|lesson| lesson.lesson == "welcome")
        .unwrap()
        .features
        .into_iter()
        .map(|link| link.feature)
        .collect()
}

#[sqlx::test]
async fn one_draft_at_a_time_even_written_by_hand(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let id = courses::create(&mut conn, &content("A"))
        .await
        .unwrap()
        .course;
    let error = sqlx::query(
        "INSERT INTO magic_certifications.versions (course_id, number, content) \
         VALUES ($1, 2, '{\"title\": \"B\"}')",
    )
    .bind(id.0)
    .execute(&mut *conn)
    .await
    .unwrap_err();
    assert!(error
        .as_database_error()
        .is_some_and(|e| e.is_unique_violation()));
}

#[sqlx::test]
async fn what_is_not_there_is_named(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let none = CourseId(404);
    assert!(matches!(courses::course(&mut conn, none).await, Err(Error::NoCourse(c)) if c == none));
    assert!(matches!(
        courses::versions(&mut conn, none).await,
        Err(Error::NoCourse(_))
    ));
    assert!(matches!(
        courses::newest_published(&mut conn, none).await,
        Err(Error::NoCourse(_))
    ));
    assert!(matches!(
        courses::open_draft(&mut conn, none).await,
        Err(Error::NoCourse(_))
    ));
    for result in [
        courses::version(&mut conn, none, 1).await,
        courses::save(&mut conn, none, 1, &content("A")).await,
        courses::publish(&mut conn, none, 1).await,
    ] {
        assert!(matches!(result, Err(Error::NoVersion { course, number: 1 }) if course == none));
    }

    let id = courses::create(&mut conn, &content("A"))
        .await
        .unwrap()
        .course;
    assert!(matches!(
        courses::version(&mut conn, id, 2).await,
        Err(Error::NoVersion { number: 2, .. })
    ));
    assert!(matches!(
        courses::save(&mut conn, id, 2, &content("B")).await,
        Err(Error::NoVersion { number: 2, .. })
    ));
}

#[sqlx::test]
async fn writes_join_the_application_s_transaction(pool: PgPool) {
    schema::install(&pool).await.unwrap();
    let mut tx = pool.begin().await.unwrap();
    let id = courses::create(&mut tx, &content("A"))
        .await
        .unwrap()
        .course;
    courses::publish(&mut tx, id, 1).await.unwrap();
    tx.rollback().await.unwrap();

    let mut conn = pool.acquire().await.unwrap();
    assert!(courses::courses(&mut conn).await.unwrap().is_empty());
}

#[sqlx::test]
async fn courses_are_listed_oldest_first(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let a = courses::create(&mut conn, &content("A"))
        .await
        .unwrap()
        .course;
    let b = courses::create(&mut conn, &content("B"))
        .await
        .unwrap()
        .course;
    let listed: Vec<_> = courses::courses(&mut conn)
        .await
        .unwrap()
        .into_iter()
        .map(|c| (c.id, c.title))
        .collect();
    assert_eq!(listed, [(a, "A".to_owned()), (b, "B".to_owned())]);
}

struct Storage;

#[async_trait::async_trait]
impl Videos for Storage {
    async fn address(
        &self,
        video: &str,
    ) -> Result<Address, Box<dyn std::error::Error + Send + Sync>> {
        if video.starts_with("missing/") {
            return Err("no such video".into());
        }
        let url = format!("https://cdn.example.com/{video}?signature=x");
        // A video named `long/<n>` is given an address of `n` characters.
        let url = match video.strip_prefix("long/") {
            Some(n) => format!("{url}{}", "x".repeat(n.parse::<usize>()? - url.len())),
            None => url,
        };
        Ok(Address::new(url, OffsetDateTime::UNIX_EPOCH))
    }
}

#[sqlx::test]
async fn a_lesson_s_video_is_read_where_the_storage_says(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let version = courses::create(&mut conn, &content("A")).await.unwrap();
    let at = address(&Storage, &version, "welcome").await.unwrap();
    assert_eq!(
        at.url,
        "https://cdn.example.com/videos/welcome.mp4?signature=x"
    );
    // A learner plays it from what they read, without the questions.
    let coursework = Coursework::from(&version);
    assert_eq!(address(&Storage, &coursework, "welcome").await.unwrap(), at);

    // A quiz has no video, and neither has a key no lesson has.
    for key in ["basics", "nothing"] {
        assert!(
            matches!(address(&Storage, &version, key).await, Err(Error::NoLesson(k)) if k == key)
        );
    }

    // A draft's lesson without its video yet has no address.
    let mut none = content("B");
    let Item::Lesson(lesson) = &mut none.syllabus[0] else {
        unreachable!()
    };
    lesson.video = String::new();
    let draft = courses::save(&mut conn, version.course, 1, &none)
        .await
        .unwrap();
    assert_eq!(
        refused(address(&Storage, &draft, "welcome").await),
        ("lesson".into(), InvalidCode::NoVideo)
    );

    let mut missing = content("B");
    let Item::Lesson(lesson) = &mut missing.syllabus[0] else {
        unreachable!()
    };
    lesson.video = "missing/welcome.mp4".into();
    let version = courses::save(&mut conn, version.course, 1, &missing)
        .await
        .unwrap();
    assert!(matches!(
        address(&Storage, &version, "welcome").await,
        Err(Error::Video(_))
    ));

    // An address is served up to the longest, and no longer.
    for (length, served) in [(LONGEST_ADDRESS, true), (LONGEST_ADDRESS + 1, false)] {
        let Item::Lesson(lesson) = &mut missing.syllabus[0] else {
            unreachable!()
        };
        lesson.video = format!("long/{length}");
        let version = courses::save(&mut conn, version.course, 1, &missing)
            .await
            .unwrap();
        let at = address(&Storage, &version, "welcome").await;
        if served {
            assert_eq!(at.unwrap().url.len(), length);
        } else {
            assert!(matches!(at, Err(Error::Video(_))));
        }
    }
}
