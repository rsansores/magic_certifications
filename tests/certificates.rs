//! Certificates in a database of their own: issued once to an enrollment
//! that certified, numbered uniquely, valid for the course's months,
//! listed by their holder's agreement, revoked for a reason, and read by
//! the public registry.

use magic_certifications::{
    certificates, courses, enrollments, registry, schema, Answer, CertificateNumber, Choice,
    Content, CourseId, EnrollmentId, Error, InvalidCode, Item, Question, Quiz, Search, Settings,
    Validity,
};
use sqlx::pool::PoolConnection;
use sqlx::{PgPool, Postgres};
use time::macros::date;
use time::Date;

const TODAY: Date = date!(2026 - 12 - 15);

/// One quiz of one question, its first choice right, valid 12 months.
async fn course(conn: &mut PoolConnection<Postgres>) -> CourseId {
    let draft = courses::create(conn, &content()).await.unwrap();
    courses::publish(conn, draft.course, draft.number, None)
        .await
        .unwrap();
    draft.course
}

fn content() -> Content {
    Content::new("Using the app")
        .settings(Settings::default().valid_for_months(12))
        .item(Item::Quiz(Quiz::new("basics", "The basics", 1).question(
            Question::new(
                "keeps",
                "What does the app keep?",
                [
                    Choice::new("yes", "Your records", true),
                    Choice::new("no", "Nothing", false),
                ],
            ),
        )))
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

/// An enrollment of `learner` that answered `answer` to the one question.
async fn enrolled(
    conn: &mut PoolConnection<Postgres>,
    course: CourseId,
    learner: &str,
    answer: &str,
) -> EnrollmentId {
    let enrollment = enrollments::enroll(conn, course, learner).await.unwrap();
    let attempt = enrollments::start(conn, enrollment.id, "basics", true, &mut |_| 0)
        .await
        .unwrap();
    enrollments::submit(conn, attempt.id, &[Answer::new("keeps", [answer])])
        .await
        .unwrap();
    enrollment.id
}

fn refused(result: Result<impl std::fmt::Debug, Error>) -> (String, InvalidCode) {
    match result {
        Err(Error::Refused(invalid)) => (invalid.part().to_owned(), invalid.code()),
        other => panic!("not refused: {other:?}"),
    }
}

/// The certificate of a new enrollment of `learner` that certified, issued
/// to `holder` today, its number made of `digit`.
async fn issue(
    conn: &mut PoolConnection<Postgres>,
    course: CourseId,
    learner: &str,
    holder: &str,
    digit: usize,
) -> magic_certifications::Certificate {
    let id = enrolled(conn, course, learner, "yes").await;
    certificates::claim(conn, id, holder, TODAY, &mut always(digit))
        .await
        .unwrap()
}

/// Draws the number made of `digit` every time.
fn always(digit: usize) -> impl FnMut(usize) -> usize {
    move |_| digit
}

#[sqlx::test]
async fn the_schema_installs_the_certificates_every_column_commented(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let missing: Vec<(String, String)> = sqlx::query_as(
        "SELECT c.relname::text, a.attname::text \
           FROM pg_attribute a JOIN pg_class c ON c.oid = a.attrelid \
           JOIN pg_namespace n ON n.oid = c.relnamespace \
          WHERE n.nspname = 'magic_certifications' AND c.relkind = 'r' \
            AND c.relname = 'certificates' \
            AND a.attnum > 0 AND NOT a.attisdropped \
            AND coalesce(col_description(c.oid, a.attnum), '') = ''",
    )
    .fetch_all(&mut *conn)
    .await
    .unwrap();
    assert_eq!(missing, []);
}

#[sqlx::test]
async fn claiming_issues_one_certificate_and_claiming_again_answers_it(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = course(&mut conn).await;
    let id = enrolled(&mut conn, course, "ana", "yes").await;

    let issued = certificates::claim(&mut conn, id, "  Ana Pérez ", TODAY, &mut always(3))
        .await
        .unwrap();
    assert_eq!(issued.number.as_str(), "333-333-33W");
    assert_eq!(issued.holder, "Ana Pérez");
    assert_eq!(issued.learner, "ana");
    assert_eq!((issued.course, issued.version), (course, 1));
    assert_eq!(issued.title, "Using the app");
    assert_eq!(issued.grade.shown(), 100.0);
    assert_eq!(
        (issued.issued_on, issued.expires_on),
        (TODAY, date!(2027 - 12 - 15))
    );
    assert_eq!((issued.listed_at, issued.revoked_at), (None, None));
    let enrollment = enrollments::enrollment(&mut conn, id).await.unwrap();
    assert!(enrollment.claimed_at.is_some());

    let again = certificates::claim(
        &mut conn,
        id,
        "Someone else",
        date!(2027 - 01 - 01),
        &mut always(4),
    )
    .await
    .unwrap();
    assert_eq!(again, issued);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM magic_certifications.certificates")
        .fetch_one(&mut *conn)
        .await
        .unwrap();
    assert_eq!(count, 1);
    assert_eq!(
        certificates::issued(&mut conn, id).await.unwrap(),
        Some(issued.clone())
    );
    assert_eq!(
        certificates::certificate(&mut conn, issued.id)
            .await
            .unwrap(),
        issued
    );
    assert_eq!(
        certificates::numbered(&mut conn, &issued.number)
            .await
            .unwrap(),
        issued
    );
    assert_eq!(
        certificates::of_learner(&mut conn, "ana").await.unwrap(),
        [issued]
    );
}

#[sqlx::test]
async fn an_enrollment_claimed_without_a_certificate_is_issued_one(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = course(&mut conn).await;
    let id = enrolled(&mut conn, course, "ana", "yes").await;
    enrollments::claim(&mut conn, id).await.unwrap();
    let issued = certificates::claim(&mut conn, id, "Ana", TODAY, &mut always(0))
        .await
        .unwrap();
    assert_eq!(issued.enrollment, id);
}

#[sqlx::test]
async fn a_claim_is_refused_below_the_grade_or_without_a_name(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = course(&mut conn).await;
    let failed = enrolled(&mut conn, course, "ben", "no").await;
    assert_eq!(
        refused(certificates::claim(&mut conn, failed, "Ben", TODAY, &mut always(0)).await),
        ("enrollment".into(), InvalidCode::BelowPassing)
    );
    let id = enrolled(&mut conn, course, "ana", "yes").await;
    assert_eq!(
        refused(certificates::claim(&mut conn, id, " ", TODAY, &mut always(0)).await),
        ("holder".into(), InvalidCode::Empty)
    );
    let long = "a".repeat(256);
    assert_eq!(
        refused(certificates::claim(&mut conn, id, &long, TODAY, &mut always(0)).await),
        ("holder".into(), InvalidCode::TooLong)
    );
    // Refused, nothing was claimed: the grade still moves.
    let enrollment = enrollments::enrollment(&mut conn, id).await.unwrap();
    assert_eq!(enrollment.claimed_at, None);
    assert!(matches!(
        certificates::claim(&mut conn, EnrollmentId(999), "Ana", TODAY, &mut always(0)).await,
        Err(Error::NoEnrollment(EnrollmentId(999)))
    ));
}

#[sqlx::test]
async fn a_number_is_never_issued_twice_a_revoked_one_included(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = course(&mut conn).await;
    let first = enrolled(&mut conn, course, "ana", "yes").await;
    let first = certificates::claim(&mut conn, first, "Ana", TODAY, &mut always(0))
        .await
        .unwrap();
    certificates::revoke(&mut conn, first.id, "Issued by mistake")
        .await
        .unwrap();

    // The first draw is the revoked one's number: the second is issued.
    let mut draws = 0;
    let mut repeats = |_: usize| {
        draws += 1;
        usize::from(draws > 8)
    };
    let second = enrolled(&mut conn, course, "ben", "yes").await;
    let second = certificates::claim(&mut conn, second, "Ben", TODAY, &mut repeats)
        .await
        .unwrap();
    assert_eq!(second.number.as_str(), "111-111-11M");
    assert_ne!(second.number, first.number);

    // Every draw issued already: refused, nothing issued.
    let third = enrolled(&mut conn, course, "cy", "yes").await;
    assert!(matches!(
        certificates::claim(&mut conn, third, "Cy", TODAY, &mut always(0)).await,
        Err(Error::NumbersSpent(8))
    ));
    assert_eq!(certificates::issued(&mut conn, third).await.unwrap(), None);

    // The unique key holds whoever writes.
    let duplicate =
        sqlx::query("UPDATE magic_certifications.certificates SET number = $1 WHERE id = $2")
            .bind(first.number.as_str())
            .bind(second.id.0)
            .execute(&mut *conn)
            .await
            .unwrap_err();
    assert_eq!(
        duplicate.as_database_error().unwrap().code().as_deref(),
        Some("23505")
    );
}

#[sqlx::test]
async fn a_certificate_reads_as_expired_from_the_day_after_it_expires(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = course(&mut conn).await;
    let id = enrolled(&mut conn, course, "ana", "yes").await;
    let issued = certificates::claim(&mut conn, id, "Ana", date!(2028 - 02 - 29), &mut always(0))
        .await
        .unwrap();
    assert_eq!(issued.expires_on, date!(2029 - 02 - 28));
    assert_eq!(issued.validity(date!(2029 - 02 - 28)), Validity::Valid);
    assert_eq!(issued.validity(date!(2029 - 03 - 01)), Validity::Expired);
    for (day, validity) in [
        (date!(2028 - 02 - 29), Validity::Valid),
        (date!(2029 - 02 - 28), Validity::Valid),
        (date!(2029 - 03 - 01), Validity::Expired),
    ] {
        let verified = registry::verify(&mut conn, issued.number.as_str(), day)
            .await
            .unwrap();
        assert_eq!(verified.validity, validity, "{day}");
    }
}

#[sqlx::test]
async fn a_certificate_is_listed_only_while_its_holder_agrees(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = course(&mut conn).await;
    let id = enrolled(&mut conn, course, "ana", "yes").await;
    let issued = certificates::claim(&mut conn, id, "Ana", TODAY, &mut always(0))
        .await
        .unwrap();
    let everyone = Search::new("");
    assert_eq!(
        registry::listed(&mut conn, &everyone, TODAY)
            .await
            .unwrap()
            .total,
        0
    );

    let listed = certificates::list(&mut conn, issued.id, true)
        .await
        .unwrap();
    let agreed = listed.listed_at.unwrap();
    assert!(listed.is_listed());
    let page = registry::listed(&mut conn, &everyone, TODAY).await.unwrap();
    assert_eq!(page.total, 1);
    assert_eq!(page.listings[0].number, issued.number);
    assert_eq!(page.listings[0].holder, "Ana");
    assert_eq!(
        certificates::list(&mut conn, issued.id, true)
            .await
            .unwrap()
            .listed_at,
        Some(agreed)
    );

    let withdrawn = certificates::list(&mut conn, issued.id, false)
        .await
        .unwrap();
    assert_eq!(withdrawn.listed_at, None);
    assert_eq!(
        registry::listed(&mut conn, &everyone, TODAY)
            .await
            .unwrap()
            .total,
        0
    );
    // Expired, it leaves the list though its holder agrees.
    certificates::list(&mut conn, issued.id, true)
        .await
        .unwrap();
    assert_eq!(
        registry::listed(&mut conn, &everyone, issued.expires_on)
            .await
            .unwrap()
            .total,
        1
    );
    let after = issued.expires_on.next_day().unwrap();
    assert_eq!(
        registry::listed(&mut conn, &everyone, after)
            .await
            .unwrap()
            .total,
        0
    );
}

#[sqlx::test]
async fn a_number_verifies_valid_expired_or_revoked_naming_only_a_listed_holder(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = course(&mut conn).await;
    let listed = issue(&mut conn, course, "ana", "Ana", 1).await;
    let unlisted = issue(&mut conn, course, "ben", "Ben", 2).await;
    let revoked = issue(&mut conn, course, "cy", "Cy", 3).await;
    certificates::list(&mut conn, listed.id, true)
        .await
        .unwrap();
    certificates::list(&mut conn, revoked.id, true)
        .await
        .unwrap();
    let revoked = certificates::revoke(&mut conn, revoked.id, " Cheated ")
        .await
        .unwrap();
    assert_eq!(revoked.revocation.as_deref(), Some("Cheated"));
    assert!(!revoked.is_listed());

    let verified = registry::verify(&mut conn, listed.number.as_str(), TODAY)
        .await
        .unwrap();
    assert_eq!(
        (verified.validity, verified.holder.as_deref()),
        (Validity::Valid, Some("Ana"))
    );
    assert_eq!(verified.title, "Using the app");
    assert_eq!(
        (verified.issued_on, verified.expires_on),
        (listed.issued_on, listed.expires_on)
    );
    let verified = registry::verify(&mut conn, unlisted.number.as_str(), TODAY)
        .await
        .unwrap();
    assert_eq!(
        (verified.validity, verified.holder),
        (Validity::Valid, None)
    );
    let expired = listed.expires_on.next_day().unwrap();
    // Typed as a person types it.
    let typed = listed.number.as_str().to_lowercase().replace('-', " ");
    let verified = registry::verify(&mut conn, &typed, expired).await.unwrap();
    assert_eq!(
        (verified.validity, verified.holder.as_deref()),
        (Validity::Expired, Some("Ana"))
    );
    let verified = registry::verify(&mut conn, revoked.number.as_str(), TODAY)
        .await
        .unwrap();
    assert_eq!(
        (verified.validity, verified.holder),
        (Validity::Revoked, None)
    );
    assert_eq!(
        registry::listed(&mut conn, &Search::new(""), TODAY)
            .await
            .unwrap()
            .total,
        1
    );

    let never = CertificateNumber::draw(&mut always(9));
    assert!(matches!(
        registry::verify(&mut conn, never.as_str(), TODAY).await,
        Err(Error::NoNumber(n)) if n == never
    ));
    assert_eq!(
        refused(registry::verify(&mut conn, "999-999-990", TODAY).await),
        ("number".into(), InvalidCode::Number)
    );

    // A revoked certificate never changes again.
    for result in [
        certificates::list(&mut conn, revoked.id, true).await,
        certificates::rename(&mut conn, revoked.id, "Cy Young").await,
        certificates::revoke(&mut conn, revoked.id, "Again").await,
    ] {
        assert_eq!(
            refused(result),
            ("certificate".into(), InvalidCode::Revoked)
        );
    }
    let renamed = certificates::rename(&mut conn, unlisted.id, " Benjamín ")
        .await
        .unwrap();
    assert_eq!(renamed.holder, "Benjamín");
    assert_eq!(
        refused(certificates::revoke(&mut conn, unlisted.id, "").await),
        ("reason".into(), InvalidCode::Empty)
    );
}

#[sqlx::test]
async fn the_registry_is_paged_bounded_and_searched_ignoring_case_and_accents(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = course(&mut conn).await;
    let names = [
        "José Pérez",
        "Ana Álvarez",
        "PEREZ Ruiz",
        "Zoë Núñez",
        "Beto Paz",
    ];
    let mut numbers = Vec::new();
    for (i, name) in names.iter().enumerate() {
        let issued = issue(&mut conn, course, &format!("learner{i}"), name, i + 1).await;
        certificates::list(&mut conn, issued.id, true)
            .await
            .unwrap();
        numbers.push(issued.number);
    }
    let holders = |listed: &magic_certifications::Listed| {
        listed
            .listings
            .iter()
            .map(|l| l.holder.clone())
            .collect::<Vec<_>>()
    };

    let all = registry::listed(&mut conn, &Search::new(""), TODAY)
        .await
        .unwrap();
    assert_eq!(all.total, 5);
    assert_eq!(
        holders(&all),
        [
            "Ana Álvarez",
            "Beto Paz",
            "José Pérez",
            "PEREZ Ruiz",
            "Zoë Núñez"
        ]
    );
    let page = registry::listed(&mut conn, &Search::new("").page(2, 2), TODAY)
        .await
        .unwrap();
    assert_eq!(
        (page.total, holders(&page)),
        (5, vec!["José Pérez".into(), "PEREZ Ruiz".into()])
    );
    let past = registry::listed(&mut conn, &Search::new("").page(10, 2), TODAY)
        .await
        .unwrap();
    assert_eq!((past.total, past.listings.len()), (5, 0));

    let found = registry::listed(&mut conn, &Search::new("  pérez "), TODAY)
        .await
        .unwrap();
    assert_eq!(holders(&found), ["José Pérez", "PEREZ Ruiz"]);
    let found = registry::listed(&mut conn, &Search::new("ZOE nunez"), TODAY)
        .await
        .unwrap();
    assert_eq!(holders(&found), ["Zoë Núñez"]);
    let found = registry::listed(&mut conn, &Search::new("ruiz  PÉREZ"), TODAY)
        .await
        .unwrap();
    assert_eq!(holders(&found), ["PEREZ Ruiz"]);
    let found = registry::listed(&mut conn, &Search::new("pérez ana"), TODAY)
        .await
        .unwrap();
    assert_eq!(found.total, 0);
    let found = registry::listed(&mut conn, &Search::new("%"), TODAY)
        .await
        .unwrap();
    assert_eq!(found.total, 0);
    let typed = numbers[4].as_str().to_lowercase();
    let found = registry::listed(&mut conn, &Search::new(typed), TODAY)
        .await
        .unwrap();
    assert_eq!(holders(&found), ["Beto Paz"]);

    for limit in [0, 101] {
        assert_eq!(
            refused(registry::listed(&mut conn, &Search::new("").page(0, limit), TODAY).await),
            ("limit".into(), InvalidCode::OutOfRange)
        );
    }
    assert_eq!(
        refused(registry::listed(&mut conn, &Search::new("a".repeat(256)), TODAY).await),
        ("text".into(), InvalidCode::TooLong)
    );
    let page = registry::listed(&mut conn, &Search::new("").page(0, 100), TODAY)
        .await
        .unwrap();
    assert_eq!(page.listings.len(), 5);
}

#[sqlx::test]
async fn a_database_of_the_second_version_takes_the_third_step_alone(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    for step in 1..=2 {
        sqlx::raw_sql(&schema::migration(step).unwrap())
            .execute(&mut *conn)
            .await
            .unwrap();
    }
    // What the second version kept, as its build wrote it: an enrollment
    // that answered its one question right and claimed its certificate.
    let course = kept(&mut conn, &content()).await;
    let id = kept_enrollment(&mut conn, course, 1, "ana").await;
    sqlx::query(
        "INSERT INTO magic_certifications.attempts \
                (enrollment_id, quiz, number, questions, honor_code_accepted_at, \
                 submitted_at, answers, correct) \
         VALUES ($1, 'basics', 1, '[\"keeps\"]', now(), now(), \
                 '[{\"question\": \"keeps\", \"choices\": [\"yes\"]}]', 1)",
    )
    .bind(id.0)
    .execute(&mut *conn)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE magic_certifications.enrollments SET claimed_at = now(), grade = 100 \
          WHERE id = $1",
    )
    .bind(id.0)
    .execute(&mut *conn)
    .await
    .unwrap();
    assert!(matches!(
        schema::verify(&mut conn).await,
        Err(Error::Schema(_))
    ));
    schema::install(&pool).await.unwrap();
    schema::verify(&mut conn).await.unwrap();
    let issued = certificates::claim(&mut conn, id, "Ana", TODAY, &mut always(0))
        .await
        .unwrap();
    assert_eq!(issued.enrollment, id);
}

#[sqlx::test]
async fn a_certificate_is_never_deleted_nor_changed_once_revoked_whoever_writes(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = course(&mut conn).await;
    let kept = issue(&mut conn, course, "ana", "Ana", 1).await;
    let revoked = issue(&mut conn, course, "ben", "Ben", 2).await;
    certificates::revoke(&mut conn, revoked.id, "Cheated")
        .await
        .unwrap();
    let code = |result: Result<sqlx::postgres::PgQueryResult, sqlx::Error>| {
        result
            .unwrap_err()
            .as_database_error()
            .unwrap()
            .code()
            .map(|c| c.into_owned())
    };

    for statement in [
        "DELETE FROM magic_certifications.certificates WHERE id = $1",
        "UPDATE magic_certifications.certificates SET listed_at = now() WHERE id = $1",
    ] {
        let refused = sqlx::query(statement)
            .bind(revoked.id.0)
            .execute(&mut *conn)
            .await;
        assert_eq!(code(refused).as_deref(), Some("MCP02"), "{statement}");
    }
    let deleted = sqlx::query("DELETE FROM magic_certifications.certificates WHERE id = $1")
        .bind(kept.id.0)
        .execute(&mut *conn)
        .await;
    assert_eq!(code(deleted).as_deref(), Some("MCP02"));
    let truncated = sqlx::query("TRUNCATE magic_certifications.certificates CASCADE")
        .execute(&mut *conn)
        .await;
    assert_eq!(code(truncated).as_deref(), Some("MCP02"));

    // A number of the right form whose check character is wrong, written by
    // anything else, is read as it is.
    sqlx::query(
        "UPDATE magic_certifications.certificates SET number = '000-000-001' WHERE id = $1",
    )
    .bind(kept.id.0)
    .execute(&mut *conn)
    .await
    .unwrap();
    let read = certificates::certificate(&mut conn, kept.id).await.unwrap();
    assert_eq!(read.number.as_str(), "000-000-001");
}

#[sqlx::test]
async fn the_staff_search_every_certificate_valid_or_not_listed_or_not(pool: PgPool) {
    let mut conn = installed(&pool).await;
    let course = course(&mut conn).await;
    // Listed and valid; not listed; revoked; and one expired by today.
    let listed = issue(&mut conn, course, "l1", "José Pérez", 1).await;
    let listed = certificates::list(&mut conn, listed.id, true)
        .await
        .unwrap();
    let unlisted = issue(&mut conn, course, "l2", "PEREZ Ruiz", 2).await;
    let revoked = issue(&mut conn, course, "l3", "Ana Álvarez", 3).await;
    let revoked = certificates::revoke(&mut conn, revoked.id, "Issued by mistake")
        .await
        .unwrap();
    let old = enrolled(&mut conn, course, "l4", "yes").await;
    let expired = certificates::claim(
        &mut conn,
        old,
        "Zoë Núñez",
        TODAY.replace_year(TODAY.year() - 5).unwrap(),
        &mut always(4),
    )
    .await
    .unwrap();
    assert_eq!(expired.validity(TODAY), Validity::Expired);
    let holders = |page: &magic_certifications::CertificatePage| {
        page.certificates
            .iter()
            .map(|c| c.holder.clone())
            .collect::<Vec<_>>()
    };

    // The registry lists one of them; the staff find every one, whole, in
    // the order of their names.
    let public = registry::listed(&mut conn, &Search::new(""), TODAY)
        .await
        .unwrap();
    assert_eq!(public.total, 1);
    let all = certificates::search(&mut conn, &Search::new(""))
        .await
        .unwrap();
    assert_eq!(all.total, 4);
    assert_eq!(
        holders(&all),
        ["Ana Álvarez", "José Pérez", "PEREZ Ruiz", "Zoë Núñez"]
    );
    assert_eq!(
        all.certificates,
        [
            revoked.clone(),
            listed.clone(),
            unlisted.clone(),
            expired.clone()
        ]
    );
    assert_eq!(
        all.certificates[0].revocation.as_deref(),
        Some("Issued by mistake")
    );
    assert_eq!(all.certificates[1].learner, "l1");

    // By every word of the name, in any order, whatever its case and
    // accents; by a number, as it is typed.
    let found = |text: &str| Search::new(text);
    let page = certificates::search(&mut conn, &found("perez"))
        .await
        .unwrap();
    assert_eq!(holders(&page), ["José Pérez", "PEREZ Ruiz"]);
    let page = certificates::search(&mut conn, &found("RUIZ pérez"))
        .await
        .unwrap();
    assert_eq!(holders(&page), ["PEREZ Ruiz"]);
    let page = certificates::search(&mut conn, &found("nunez zoe"))
        .await
        .unwrap();
    assert_eq!(holders(&page), ["Zoë Núñez"]);
    let typed = revoked.number.as_str().to_lowercase().replace('-', " ");
    let page = certificates::search(&mut conn, &found(&typed))
        .await
        .unwrap();
    assert_eq!(page.certificates, [revoked]);
    let page = certificates::search(&mut conn, &found("no one"))
        .await
        .unwrap();
    assert_eq!((page.total, page.certificates.len()), (0, 0));
    // A wildcard is a character like any other.
    let page = certificates::search(&mut conn, &found("%")).await.unwrap();
    assert_eq!(page.total, 0);

    // Paged, with the total on every page, and none past the last.
    let page = certificates::search(&mut conn, &Search::new("").page(1, 2))
        .await
        .unwrap();
    assert_eq!(
        (page.total, holders(&page)),
        (4, vec!["José Pérez".to_owned(), "PEREZ Ruiz".to_owned()])
    );
    let page = certificates::search(&mut conn, &Search::new("").page(4, 2))
        .await
        .unwrap();
    assert_eq!((page.total, page.certificates.len()), (4, 0));

    // Bounded as the registry's is.
    assert_eq!(
        refused(certificates::search(&mut conn, &Search::new("").page(0, 0)).await),
        ("limit".into(), InvalidCode::OutOfRange)
    );
    assert_eq!(
        refused(certificates::search(&mut conn, &Search::new("").page(0, 101)).await),
        ("limit".into(), InvalidCode::OutOfRange)
    );
    assert_eq!(
        refused(certificates::search(&mut conn, &Search::new("x".repeat(256))).await),
        ("text".into(), InvalidCode::TooLong)
    );
}
