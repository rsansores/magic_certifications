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
        refused(courses::publish(&mut conn, id, 1, None).await),
        ("syllabus".into(), InvalidCode::NoQuiz)
    );

    let saved = courses::save(&mut conn, id, 1, &content("Using the app"))
        .await
        .unwrap();
    assert_eq!(saved.content, content("Using the app"));
    assert_eq!(courses::version(&mut conn, id, 1).await.unwrap(), saved);

    let published = courses::publish(&mut conn, id, 1, None).await.unwrap();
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
        refused(courses::publish(&mut conn, id, 1, None).await),
        ("syllabus[0].video".into(), InvalidCode::NoVideo)
    );
    let Item::Lesson(lesson) = &mut draft.syllabus[0] else {
        unreachable!()
    };
    lesson.video = "videos/welcome.mp4".into();
    courses::save(&mut conn, id, 1, &draft).await.unwrap();
    assert_eq!(
        refused(courses::publish(&mut conn, id, 1, None).await),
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
    assert!(courses::publish(&mut conn, id, 1, None)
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
    let published = courses::publish(&mut conn, id, 1, None).await.unwrap();

    let at_version = ("version".to_owned(), InvalidCode::Published);
    assert_eq!(
        refused(courses::save(&mut conn, id, 1, &content("B")).await),
        at_version
    );
    assert_eq!(
        refused(courses::publish(&mut conn, id, 1, None).await),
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
    let published = courses::publish(&mut conn, id, 1, None).await.unwrap();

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
    courses::publish(&mut conn, id, 1, None).await.unwrap();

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
    courses::publish(&mut conn, id, 2, None).await.unwrap();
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

    courses::publish(&mut conn, id, 1, None).await.unwrap();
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
    courses::publish(&mut conn, id, 1, None).await.unwrap();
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
        courses::publish(&mut conn, none, 1, None).await,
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
    courses::publish(&mut tx, id, 1, None).await.unwrap();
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

#[sqlx::test]
async fn a_course_counts_the_writes_of_its_drafts_and_a_version_keeps_its_own(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let draft = courses::create(&mut conn, &content("First")).await.unwrap();
    let (id, number) = (draft.course, draft.number);
    assert_eq!(draft.revision, 1);
    let saved = courses::save(&mut conn, id, number, &content("Second"))
        .await
        .unwrap();
    assert_eq!(saved.revision, 2);
    // What is refused is not written, and counts for nothing.
    courses::save(&mut conn, id, number, &content(" "))
        .await
        .unwrap_err();
    let (edited, ()) = courses::edit(&mut conn, id, number, Some(2), |content| {
        content.title = "Third".into();
        Ok::<_, Error>(())
    })
    .await
    .unwrap();
    assert_eq!(
        (edited.revision, edited.content.title.as_str()),
        (3, "Third")
    );
    // Published, it keeps the revision it was published at; the next draft
    // takes the next, the count being the course's.
    let published = courses::publish(&mut conn, id, number, None).await.unwrap();
    assert_eq!(published.revision, 3);
    assert_eq!(
        courses::version(&mut conn, id, number).await.unwrap(),
        published
    );
    assert_eq!(
        courses::open_draft(&mut conn, id).await.unwrap().revision,
        4
    );
}

#[sqlx::test]
async fn a_draft_is_edited_part_by_part_in_one_step(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let draft = courses::create(&mut conn, &content("Course"))
        .await
        .unwrap();
    let (id, number) = (draft.course, draft.number);
    coverage::link(
        &mut conn,
        id,
        number,
        "welcome",
        &[Feature::new("orders", "Orders", "a1")],
    )
    .await
    .unwrap();

    // Several parts at once, and what the edit answers with them.
    let (edited, at) = courses::edit(&mut conn, id, number, None, |content| {
        content.add(Item::Lesson(Lesson::new("next", "Next", "")))?;
        content.move_item("next", 0, None)?;
        let mut reworded = Question::new(
            "q1",
            "Reworded?",
            [
                Choice::new("yes", "Yes", true),
                Choice::new("no", "No", false),
            ],
        );
        reworded.multiple = true;
        content.set_question("basics", reworded)?;
        Ok::<_, Error>(content.part_of("basics"))
    })
    .await
    .unwrap();
    assert_eq!(at.as_deref(), Some("syllabus[2]"));
    assert_eq!(edited.revision, 2);
    let keys: Vec<&str> = edited.content.syllabus.iter().map(Item::key).collect();
    assert_eq!(keys, ["next", "welcome", "basics"]);
    assert_eq!(
        courses::version(&mut conn, id, number).await.unwrap(),
        edited
    );

    // An edit a part refuses writes nothing, whatever it did before.
    let refusal = courses::edit(&mut conn, id, number, None, |content| {
        content.remove("next")?;
        content.add(Item::Lesson(Lesson::new("welcome", "Again", "")))?;
        Ok::<_, Error>(())
    })
    .await;
    assert_eq!(
        refused(refusal),
        ("syllabus[2].key".into(), InvalidCode::DuplicateKey)
    );
    // So does what the edit leaves, when it wrote to the content itself.
    let refusal = courses::edit(&mut conn, id, number, None, |content| {
        content.title = String::new();
        Ok::<_, Error>(())
    })
    .await;
    assert_eq!(refused(refusal), ("title".into(), InvalidCode::Empty));
    assert_eq!(
        courses::version(&mut conn, id, number).await.unwrap(),
        edited
    );

    // The edit fails with the application's own error, and nothing is
    // written; the crate's refusals reach it as that error too.
    #[derive(Debug)]
    enum Mine {
        NotAllowed,
        Engine(Error),
    }
    impl From<Error> for Mine {
        fn from(error: Error) -> Self {
            Mine::Engine(error)
        }
    }
    let mine = courses::edit(&mut conn, id, number, None, |content| {
        content.title = "Never".into();
        Err::<(), _>(Mine::NotAllowed)
    })
    .await;
    assert!(matches!(mine, Err(Mine::NotAllowed)));
    let mine = courses::edit(&mut conn, id, 9, None, |_| Ok::<_, Mine>(())).await;
    assert!(matches!(
        mine,
        Err(Mine::Engine(Error::NoVersion { number: 9, .. }))
    ));
    assert_eq!(
        courses::version(&mut conn, id, number).await.unwrap(),
        edited
    );

    // A lesson an edit removes is unlinked, as a save unlinks it.
    courses::edit(&mut conn, id, number, None, |content| {
        content.remove("next")?;
        content.remove("welcome").map(|_| ())
    })
    .await
    .unwrap();
    let links: i64 =
        sqlx::query_scalar("SELECT count(*) FROM magic_certifications.lesson_features")
            .fetch_one(&mut *conn)
            .await
            .unwrap();
    assert_eq!(links, 0);

    // A published version is edited no more.
    courses::publish(&mut conn, id, number, None).await.unwrap();
    let refusal = courses::edit(&mut conn, id, number, None, |_| Ok::<_, Error>(())).await;
    assert_eq!(refused(refusal), ("version".into(), InvalidCode::Published));
}

#[sqlx::test]
async fn an_edit_decided_on_a_draft_saved_since_is_refused(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let draft = courses::create(&mut conn, &content("Course"))
        .await
        .unwrap();
    let (id, number) = (draft.course, draft.number);
    let read = draft.revision;
    courses::save(&mut conn, id, number, &content("Saved since"))
        .await
        .unwrap();

    let mut ran = false;
    let stale = courses::edit(&mut conn, id, number, Some(read), |content| {
        ran = true;
        content.title = "Written over".into();
        Ok::<_, Error>(())
    })
    .await;
    assert_eq!(refused(stale), ("revision".into(), InvalidCode::Stale));
    assert!(!ran);
    let held = courses::version(&mut conn, id, number).await.unwrap();
    assert_eq!(
        (held.revision, held.content.title.as_str()),
        (2, "Saved since")
    );

    // Read again, it is written; and without a revision, whatever it is.
    courses::edit(&mut conn, id, number, Some(held.revision), |content| {
        content.title = "Read again".into();
        Ok::<_, Error>(())
    })
    .await
    .unwrap();
    let (written, ()) = courses::edit(&mut conn, id, number, None, |content| {
        content.summary = "As it is".into();
        Ok::<_, Error>(())
    })
    .await
    .unwrap();
    assert_eq!(written.revision, 4);
    assert_eq!(written.content.title, "Read again");
}

#[sqlx::test]
async fn of_two_editors_of_one_reading_one_writes_and_the_other_is_told(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let draft = courses::create(&mut conn, &content("Course"))
        .await
        .unwrap();
    let (id, number, read) = (draft.course, draft.number, draft.revision);

    // The first edits in a transaction of the application's, not committed
    // yet: the course is locked.
    let mut first = pool.begin().await.unwrap();
    courses::edit(&mut first, id, number, Some(read), |content| {
        content.add(Item::Lesson(Lesson::new("first", "The first's", "")))
    })
    .await
    .unwrap();

    // The second, who read the same draft, waits for it; and so does one
    // that names its part by key and sends no revision.
    let editing = |revision: Option<i32>, key: &'static str| {
        let pool = pool.clone();
        tokio::spawn(async move {
            let mut conn = pool.acquire().await.unwrap();
            courses::edit(&mut conn, id, number, revision, |content| {
                content.add(Item::Lesson(Lesson::new(key, "Another's", "")))
            })
            .await
        })
    };
    let second = editing(Some(read), "second");
    let third = editing(None, "third");
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!second.is_finished());
    assert!(!third.is_finished());
    first.commit().await.unwrap();

    // The second is told its reading is stale, and wrote nothing; the third
    // is written on top of the first's.
    assert_eq!(
        refused(second.await.unwrap()),
        ("revision".into(), InvalidCode::Stale)
    );
    third.await.unwrap().unwrap();
    let held = courses::version(&mut conn, id, number).await.unwrap();
    let keys: Vec<&str> = held.content.syllabus.iter().map(Item::key).collect();
    assert_eq!(keys, ["welcome", "basics", "first", "third"]);
    assert_eq!(held.revision, 3);
}

#[sqlx::test]
async fn a_draft_written_since_it_was_read_is_not_published(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let draft = courses::create(&mut conn, &content("Course"))
        .await
        .unwrap();
    let (id, number, read) = (draft.course, draft.number, draft.revision);
    courses::save(&mut conn, id, number, &content("Saved since"))
        .await
        .unwrap();

    let stale = courses::publish(&mut conn, id, number, Some(read)).await;
    assert_eq!(refused(stale), ("revision".into(), InvalidCode::Stale));
    let held = courses::version(&mut conn, id, number).await.unwrap();
    assert!(!held.is_published());

    // Read again, it is published as it was read, at the revision it had.
    let published = courses::publish(&mut conn, id, number, Some(held.revision))
        .await
        .unwrap();
    assert!(published.is_published());
    assert_eq!(
        (published.revision, published.content.title.as_str()),
        (held.revision, "Saved since")
    );

    // And without a revision, whatever it is.
    let next = courses::open_draft(&mut conn, id).await.unwrap();
    courses::save(&mut conn, id, next.number, &content("Whatever"))
        .await
        .unwrap();
    let published = courses::publish(&mut conn, id, next.number, None)
        .await
        .unwrap();
    assert_eq!(published.content.title, "Whatever");
}

#[sqlx::test]
async fn an_edit_landing_before_a_publication_of_an_older_reading_refuses_it(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let draft = courses::create(&mut conn, &content("Course"))
        .await
        .unwrap();
    let (id, number, read) = (draft.course, draft.number, draft.revision);

    // An editor's edit is under way, in a transaction not committed yet:
    // the course is locked.
    let mut editing = pool.begin().await.unwrap();
    courses::edit(&mut editing, id, number, Some(read), |content| {
        content.add(Item::Lesson(Lesson::new("late", "Not read", "late.mp4")))
    })
    .await
    .unwrap();

    // Another publishes what they read before it: they wait for the edit.
    let publishing = {
        let pool = pool.clone();
        tokio::spawn(async move {
            let mut conn = pool.acquire().await.unwrap();
            courses::publish(&mut conn, id, number, Some(read)).await
        })
    };
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!publishing.is_finished());
    editing.commit().await.unwrap();

    // What they read is no longer the draft: nothing is published.
    assert_eq!(
        refused(publishing.await.unwrap()),
        ("revision".into(), InvalidCode::Stale)
    );
    let held = courses::version(&mut conn, id, number).await.unwrap();
    assert!(!held.is_published());
    assert_eq!(held.revision, read + 1);
    assert!(held
        .content
        .syllabus
        .iter()
        .any(|item| item.key() == "late"));
}

#[sqlx::test]
async fn a_draft_opened_again_under_its_number_takes_no_revision_it_had(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let first = courses::create(&mut conn, &content("Course"))
        .await
        .unwrap();
    let id = first.course;

    // A course's only draft, discarded and opened again as version 1.
    courses::discard(&mut conn, id, 1).await.unwrap();
    let again = courses::open_first(&mut conn, id, &content("Again"))
        .await
        .unwrap();
    assert!(again.revision > first.revision);
    let stale = courses::edit(&mut conn, id, 1, Some(first.revision), |content| {
        content.title = "Decided on the discarded one".into();
        Ok::<_, Error>(())
    })
    .await;
    assert_eq!(refused(stale), ("revision".into(), InvalidCode::Stale));
    courses::publish(&mut conn, id, 1, Some(again.revision))
        .await
        .unwrap();

    // The next draft, written, discarded, and opened and written as often:
    // the same number, and never a revision the discarded one had.
    let mut had = Vec::new();
    let opened = courses::open_draft(&mut conn, id).await.unwrap();
    had.push(opened.revision);
    for title in ["One", "Two"] {
        let saved = courses::save(&mut conn, id, opened.number, &content(title))
            .await
            .unwrap();
        had.push(saved.revision);
    }
    courses::discard(&mut conn, id, opened.number)
        .await
        .unwrap();
    let reopened = courses::open_draft(&mut conn, id).await.unwrap();
    assert_eq!(reopened.number, opened.number);
    let mut now = vec![reopened.revision];
    for title in ["One", "Two"] {
        let saved = courses::save(&mut conn, id, reopened.number, &content(title))
            .await
            .unwrap();
        now.push(saved.revision);
    }
    assert!(
        now.iter().all(|revision| !had.contains(revision)),
        "{had:?} {now:?}"
    );
    for revision in had {
        let stale = courses::publish(&mut conn, id, reopened.number, Some(revision)).await;
        assert_eq!(refused(stale), ("revision".into(), InvalidCode::Stale));
    }
}

#[sqlx::test]
async fn a_database_of_the_sixth_version_takes_the_seventh_step_alone(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    for step in 1..=6 {
        sqlx::raw_sql(&schema::migration(step).unwrap())
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    // What the sixth version kept, written as it wrote it: a course whose
    // version 1 is published, a lesson linked, an enrollment with an attempt
    // open, and another that claimed its certificate.
    sqlx::query(
        "WITH course AS ( \
           INSERT INTO magic_certifications.courses DEFAULT VALUES RETURNING id), \
         version AS ( \
           INSERT INTO magic_certifications.versions (course_id, number, content, published_at) \
           SELECT id, 1, $1, now() FROM course RETURNING course_id), \
         enrollment AS ( \
           INSERT INTO magic_certifications.enrollments \
                  (course_id, number, learner, grade, claimed_at) \
           SELECT course_id, 1, 'luis', 100, now() FROM version RETURNING id) \
         INSERT INTO magic_certifications.certificates \
                (number, enrollment_id, holder, search, title, issued_on, expires_on) \
         SELECT '7KQ-2M9-XA0', id, 'Luis Pérez', 'luis perez', 'Claimed', \
                DATE '2026-01-15', DATE '2029-01-15' FROM enrollment",
    )
    .bind(sqlx::types::Json(content("Claimed")))
    .execute(&mut *conn)
    .await
    .unwrap();
    sqlx::query(
        "WITH course AS ( \
           INSERT INTO magic_certifications.courses DEFAULT VALUES RETURNING id), \
         version AS ( \
           INSERT INTO magic_certifications.versions (course_id, number, content, published_at) \
           SELECT id, 1, $1, now() FROM course RETURNING course_id), \
         link AS ( \
           INSERT INTO magic_certifications.lesson_features \
                  (course_id, number, lesson, feature, fingerprint) \
           SELECT course_id, 1, 'welcome', 'orders', 'a1' FROM version), \
         enrollment AS ( \
           INSERT INTO magic_certifications.enrollments (course_id, number, learner) \
           SELECT course_id, 1, 'ana' FROM version RETURNING id) \
         INSERT INTO magic_certifications.attempts \
                (enrollment_id, quiz, version, number, questions, honor_code_accepted_at) \
         SELECT id, 'basics', 1, 1, '[\"q2\"]', now() FROM enrollment",
    )
    .bind(sqlx::types::Json(content("Kept")))
    .execute(&mut *conn)
    .await
    .unwrap();

    // And a course whose only version is a draft left open.
    let open: i64 = sqlx::query_scalar(
        "WITH course AS ( \
           INSERT INTO magic_certifications.courses DEFAULT VALUES RETURNING id) \
         INSERT INTO magic_certifications.versions (course_id, number, content) \
         SELECT id, 1, $1 FROM course RETURNING course_id",
    )
    .bind(sqlx::types::Json(content("Open")))
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    let open = CourseId(open);

    sqlx::raw_sql(&schema::migration(7).unwrap())
        .execute(&mut *conn)
        .await
        .unwrap();
    schema::verify(&mut conn).await.unwrap();

    // The draft there was is at revision 1, as its course's count: an
    // editor who read it then writes it, and the count goes on from there —
    // through a discard and a reopening too.
    let draft = courses::version(&mut conn, open, 1).await.unwrap();
    assert_eq!(draft.revision, 1);
    let (edited, ()) = courses::edit(&mut conn, open, 1, Some(1), |content| {
        content.title = "Open, edited".into();
        Ok::<_, Error>(())
    })
    .await
    .unwrap();
    assert_eq!(edited.revision, 2);
    let stale = courses::publish(&mut conn, open, 1, Some(1)).await;
    assert_eq!(refused(stale), ("revision".into(), InvalidCode::Stale));
    courses::discard(&mut conn, open, 1).await.unwrap();
    let again = courses::open_first(&mut conn, open, &content("Open again"))
        .await
        .unwrap();
    assert_eq!(again.revision, 3);

    // The certificate there was is found by the staff's search, read off
    // the index the step built over it.
    let found = magic_certifications::certificates::search(
        &mut conn,
        &magic_certifications::Search::new("perez luis"),
    )
    .await
    .unwrap();
    assert_eq!(found.total, 1);
    assert_eq!(found.certificates[0].holder, "Luis Pérez");
    assert_eq!(found.certificates[0].number.to_string(), "7KQ-2M9-XA0");

    // The published version was written once, and is still as it was.
    let id = courses::courses(&mut conn)
        .await
        .unwrap()
        .into_iter()
        .find(|course| course.title == "Kept")
        .unwrap()
        .id;
    let version = courses::version(&mut conn, id, 1).await.unwrap();
    assert!(version.is_published());
    assert_eq!((version.revision, version.content), (1, content("Kept")));
    // The draft opened from it takes the next of its course's count.
    let next = courses::open_draft(&mut conn, id).await.unwrap();
    assert_eq!(next.revision, 2);
    courses::discard(&mut conn, id, next.number).await.unwrap();
    // Its link kept no title, until its video is confirmed.
    let now = [Feature::new("orders", "Orders", "a1")];
    let lessons = coverage::lessons(&mut conn, id, 1).await.unwrap();
    assert_eq!(lessons[0].features[0].title, "");
    let confirmed = coverage::confirm(&mut conn, id, 1, "welcome", &now)
        .await
        .unwrap();
    assert_eq!(confirmed.features[0].title, "Orders");
    // Its open attempt has nothing saved, and takes what is saved now.
    let enrollment = magic_certifications::enrollments::of_learner(&mut conn, "ana")
        .await
        .unwrap()[0]
        .id;
    let open = magic_certifications::enrollments::attempts(&mut conn, enrollment)
        .await
        .unwrap()
        .remove(0);
    assert_eq!(open.saved, []);
    let answers = [magic_certifications::Answer::new("q2", ["yes"])];
    let saved = magic_certifications::enrollments::save(&mut conn, open.id, &answers)
        .await
        .unwrap();
    assert_eq!(saved.saved, answers);
}
