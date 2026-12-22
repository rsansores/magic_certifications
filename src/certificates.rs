//! Certificates, read and written in the application's database, over a
//! connection or its transaction, like [`enrollments`].
//!
//! An enrollment whose final grade certifies claims its certificate once:
//! [`claim`] freezes the grade and issues a [`Certificate`] with a number
//! never issued before, to the holder's name as they confirm it, valid for
//! the version's months from the day the application says it is. Claimed
//! again, it answers the same certificate. The holder agrees to be listed
//! in the public registry ([`registry`]) and withdraws at any time
//! ([`list`]); the application corrects the name ([`rename`]) and revokes it
//! with a reason ([`revoke`]), after which it never changes. Who may do
//! which is the application's to say: the crate asks no one.
//!
//! [`enrollments`]: crate::enrollments
//! [`registry`]: crate::registry

use crate::certificate::{
    expiry, fold, Certificate, CertificateId, CertificateNumber, CertificatePage, Search,
};
use crate::check::{text, Invalid, InvalidCode};
use crate::enrollments;
use crate::grading::Grade;
use crate::learning::{EnrollmentId, Random};
use crate::limits::{LONGEST_HOLDER, LONGEST_REASON};
use crate::model::CourseId;
use crate::Error;
use sqlx::{Connection, PgConnection, Postgres, QueryBuilder, Row};
use time::{Date, OffsetDateTime};

/// How many numbers [`claim`] draws before it gives up: with numbers of
/// 2⁴⁰, a second already means the random numbers repeat themselves.
const DRAWS: u32 = 8;

type CertificateRow = (
    i64,
    String,
    i64,
    String,
    i64,
    i32,
    String,
    String,
    f64,
    Date,
    Date,
    Option<OffsetDateTime>,
    Option<OffsetDateTime>,
    Option<String>,
);

const CERTIFICATE: &str = "SELECT c.id, c.number, c.enrollment_id, e.learner, e.course_id, \
                           e.number, c.title, c.holder, e.grade, c.issued_on, c.expires_on, \
                           c.listed_at, c.revoked_at, c.revocation \
                           FROM magic_certifications.certificates c \
                           JOIN magic_certifications.enrollments e ON e.id = c.enrollment_id";

fn certificate_of(
    (
        id,
        number,
        enrollment,
        learner,
        course,
        version,
        title,
        holder,
        grade,
        issued_on,
        expires_on,
        listed_at,
        revoked_at,
        revocation,
    ): CertificateRow,
) -> Certificate {
    Certificate {
        id: CertificateId(id),
        number: CertificateNumber::stored(number),
        enrollment: EnrollmentId(enrollment),
        learner,
        holder,
        course: CourseId(course),
        version,
        title,
        grade: Grade::new(grade),
        issued_on,
        expires_on,
        listed_at,
        revoked_at,
        revocation,
    }
}

/// Claims the certificate of the enrollment `id` and issues it, on
/// `today`, to `holder`, the name its learner confirms: a number drawn by
/// `random` and never issued before, valid for the version's months
/// ([`expiry`]), not listed in the public registry until
/// its holder agrees. The grade is frozen, as [`enrollments::claim`]
/// freezes it, and an enrollment claimed there is issued its certificate
/// here. One enrollment has one certificate: claimed again, it answers the
/// one it was issued, whatever `holder` and `today` say.
///
/// # Errors
///
/// [`Error::Refused`] at `holder` when it is blank, longer than
/// [`LONGEST_HOLDER`] characters or holds U+0000; at `enrollment` with
/// [`InvalidCode::BelowPassing`] when its grade does not certify; at
/// `today` with [`InvalidCode::OutOfRange`] when the expiry would be past
/// the last day a date holds; [`Error::NumbersSpent`] when every number
/// `random` drew was issued already; [`Error::NoEnrollment`];
/// [`Error::Database`].
pub async fn claim(
    conn: &mut PgConnection,
    id: EnrollmentId,
    holder: &str,
    today: Date,
    random: &mut dyn Random,
) -> Result<Certificate, Error> {
    let mut tx = conn.begin().await?;
    // The enrollment, locked first: two claims at once issue one certificate.
    let (_, version) = enrollments::claimed_in(&mut tx, id).await?;
    if let Some(issued) = issued(&mut tx, id).await? {
        tx.commit().await?;
        return Ok(issued);
    }
    text("holder", holder, LONGEST_HOLDER, true)?;
    let holder = holder.trim();
    let expires_on = expiry(today, version.content.settings.valid_for_months).ok_or_else(|| {
        Invalid::new(
            "today",
            InvalidCode::OutOfRange,
            "is so late that the certificate would expire past the last day a date holds",
        )
    })?;
    for _ in 0..DRAWS {
        let number = CertificateNumber::draw(random);
        let inserted: Option<i64> = sqlx::query_scalar(
            "INSERT INTO magic_certifications.certificates \
             (number, enrollment_id, holder, search, title, issued_on, expires_on) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) \
             ON CONFLICT (number) DO NOTHING RETURNING id",
        )
        .bind(number.as_str())
        .bind(id.0)
        .bind(holder)
        .bind(fold(holder))
        .bind(&version.content.title)
        .bind(today)
        .bind(expires_on)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(inserted) = inserted {
            let issued = read(&mut tx, CertificateId(inserted)).await?;
            tx.commit().await?;
            return Ok(issued);
        }
    }
    Err(Error::NumbersSpent(DRAWS))
}

/// The certificate the enrollment `id` was issued, if it was.
///
/// # Errors
///
/// [`Error::Database`].
pub async fn issued(
    conn: &mut PgConnection,
    id: EnrollmentId,
) -> Result<Option<Certificate>, Error> {
    let row: Option<CertificateRow> =
        sqlx::query_as(&format!("{CERTIFICATE} WHERE c.enrollment_id = $1"))
            .bind(id.0)
            .fetch_optional(&mut *conn)
            .await?;
    Ok(row.map(certificate_of))
}

/// The certificate `id`.
///
/// # Errors
///
/// [`Error::NoCertificate`]; [`Error::Database`].
pub async fn certificate(conn: &mut PgConnection, id: CertificateId) -> Result<Certificate, Error> {
    read(conn, id).await
}

async fn read(conn: &mut PgConnection, id: CertificateId) -> Result<Certificate, Error> {
    let row: Option<CertificateRow> = sqlx::query_as(&format!("{CERTIFICATE} WHERE c.id = $1"))
        .bind(id.0)
        .fetch_optional(&mut *conn)
        .await?;
    row.map(certificate_of).ok_or(Error::NoCertificate(id))
}

/// The certificate numbered `number`, whole: what the application reads,
/// not what the public registry shows ([`registry::verify`](crate::registry::verify)).
///
/// # Errors
///
/// [`Error::NoNumber`]; [`Error::Database`].
pub async fn numbered(
    conn: &mut PgConnection,
    number: &CertificateNumber,
) -> Result<Certificate, Error> {
    let row: Option<CertificateRow> = sqlx::query_as(&format!("{CERTIFICATE} WHERE c.number = $1"))
        .bind(number.as_str())
        .fetch_optional(&mut *conn)
        .await?;
    row.map(certificate_of)
        .ok_or_else(|| Error::NoNumber(number.clone()))
}

/// The certificates `learner` holds, the newest first.
///
/// # Errors
///
/// [`Error::Database`].
pub async fn of_learner(conn: &mut PgConnection, learner: &str) -> Result<Vec<Certificate>, Error> {
    let rows: Vec<CertificateRow> = sqlx::query_as(&format!(
        "{CERTIFICATE} WHERE e.learner = $1 ORDER BY c.id DESC"
    ))
    .bind(learner)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(certificate_of).collect())
}

/// A page of every certificate there is, as the application's staff
/// search them — valid, expired or revoked, their holder listed or not,
/// which the public registry ([`registry::listed`](crate::registry::listed))
/// never shows: those whose holder's name holds every word of
/// `search.text`, in any order, ignoring case and accents, or whose number
/// it is; ordered by name, then number; and how many there are in all. An
/// empty text finds every one. Who may read it is the application's to
/// say: each certificate comes whole, with its learner and its grade.
///
/// A page is read in the order of the index `certificates_search`, the
/// rows of the page and those before it, and no more: every certificate
/// is not sorted for each. Counting them is one scan of the certificates,
/// which a search by name is too until it has found its page: a name's
/// words are matched anywhere in it, each a `LIKE` of its own, so the
/// trigram index [`registry::listed`](crate::registry::listed) names
/// serves this search too, where there are many. A number is matched
/// exactly.
///
/// # Errors
///
/// [`Error::Refused`] as [`Search::check`] refuses it; [`Error::Database`].
pub async fn search(conn: &mut PgConnection, search: &Search) -> Result<CertificatePage, Error> {
    search.check()?;
    let (patterns, number) = search.terms();
    // Those found: every word in the folded name, or the number.
    let found = |query: &mut QueryBuilder<'_, Postgres>| {
        query.push(" WHERE (true");
        for pattern in &patterns {
            query.push(" AND c.search LIKE ").push_bind(pattern.clone());
        }
        query.push(") OR c.number = ").push_bind(number.clone());
    };
    // One statement: the total, and the page beside it (none past the last
    // page). The page is cut before its enrollments are joined, in the
    // order of the index, so that it reads no certificate past its last.
    let mut query = QueryBuilder::<Postgres>::new(
        "SELECT total.n, c.id, c.number, c.enrollment_id, e.learner, e.course_id, \
                e.number, c.title, c.holder, e.grade, c.issued_on, c.expires_on, \
                c.listed_at, c.revoked_at, c.revocation \
         FROM (SELECT count(*) AS n FROM magic_certifications.certificates c",
    );
    found(&mut query);
    query.push(
        ") total \
         LEFT JOIN LATERAL (SELECT * FROM magic_certifications.certificates c",
    );
    found(&mut query);
    query
        .push(" ORDER BY c.search, c.number LIMIT ")
        .push_bind(i64::from(search.limit))
        .push(" OFFSET ")
        .push_bind(i64::from(search.offset))
        .push(
            ") c ON true \
         LEFT JOIN magic_certifications.enrollments e ON e.id = c.enrollment_id \
         ORDER BY c.search, c.number",
        );
    let rows = query.build().fetch_all(&mut *conn).await?;
    let total: i64 = rows.first().map_or(Ok(0), |row| row.try_get(0))?;
    let mut certificates = Vec::with_capacity(rows.len());
    for row in &rows {
        // The row of a page with none holds the total alone.
        let Some(id) = row.try_get::<Option<i64>, _>(1)? else {
            continue;
        };
        certificates.push(certificate_of((
            id,
            row.try_get(2)?,
            row.try_get(3)?,
            row.try_get(4)?,
            row.try_get(5)?,
            row.try_get(6)?,
            row.try_get(7)?,
            row.try_get(8)?,
            row.try_get(9)?,
            row.try_get(10)?,
            row.try_get(11)?,
            row.try_get(12)?,
            row.try_get(13)?,
            row.try_get(14)?,
        )));
    }
    Ok(CertificatePage {
        certificates,
        total: u64::try_from(total).unwrap_or_default(),
    })
}

/// Lists the certificate `id` in the public registry when `listed` — its
/// holder agrees — or takes it off when not. Agreeing again keeps the
/// moment they first did.
///
/// # Errors
///
/// [`Error::Refused`] at `certificate` with [`InvalidCode::Revoked`] when it
/// was revoked; [`Error::NoCertificate`]; [`Error::Database`].
pub async fn list(
    conn: &mut PgConnection,
    id: CertificateId,
    listed: bool,
) -> Result<Certificate, Error> {
    change(
        conn,
        id,
        "UPDATE magic_certifications.certificates \
         SET listed_at = CASE WHEN $2 THEN coalesce(listed_at, now()) END WHERE id = $1",
        |query| query.bind(listed),
    )
    .await
}

/// Corrects the name the certificate `id` is printed with: after the
/// holder confirmed it in [`claim`], the application's to correct.
///
/// # Errors
///
/// [`Error::Refused`] at `holder` when it is blank, longer than
/// [`LONGEST_HOLDER`] characters or holds U+0000, or at `certificate` with
/// [`InvalidCode::Revoked`] when it was revoked; [`Error::NoCertificate`];
/// [`Error::Database`].
pub async fn rename(
    conn: &mut PgConnection,
    id: CertificateId,
    holder: &str,
) -> Result<Certificate, Error> {
    text("holder", holder, LONGEST_HOLDER, true)?;
    let holder = holder.trim();
    change(
        conn,
        id,
        "UPDATE magic_certifications.certificates SET holder = $2, search = $3 WHERE id = $1",
        |query| query.bind(holder).bind(fold(holder)),
    )
    .await
}

/// Revokes the certificate `id`, for `reason`: whatever the day, it reads
/// as revoked, the public registry no longer lists it nor names its holder,
/// its number is never issued again, and it never changes again.
///
/// # Errors
///
/// [`Error::Refused`] at `reason` when it is blank, longer than
/// [`LONGEST_REASON`] characters or holds U+0000, or at `certificate` with
/// [`InvalidCode::Revoked`] when it was revoked already;
/// [`Error::NoCertificate`]; [`Error::Database`].
pub async fn revoke(
    conn: &mut PgConnection,
    id: CertificateId,
    reason: &str,
) -> Result<Certificate, Error> {
    text("reason", reason, LONGEST_REASON, true)?;
    change(
        conn,
        id,
        "UPDATE magic_certifications.certificates \
         SET revoked_at = now(), revocation = $2 WHERE id = $1",
        |query| query.bind(reason.trim()),
    )
    .await
}

type Query<'q> = sqlx::query::Query<'q, sqlx::Postgres, sqlx::postgres::PgArguments>;

/// Runs `update` on the certificate `id`, `$1`, once it is read locked and
/// found not revoked, with the rest of its arguments bound by `bind`.
async fn change<'q>(
    conn: &mut PgConnection,
    id: CertificateId,
    update: &'q str,
    bind: impl FnOnce(Query<'q>) -> Query<'q>,
) -> Result<Certificate, Error> {
    let mut tx = conn.begin().await?;
    let revoked: Option<Option<OffsetDateTime>> = sqlx::query_scalar(
        "SELECT revoked_at FROM magic_certifications.certificates WHERE id = $1 FOR UPDATE",
    )
    .bind(id.0)
    .fetch_optional(&mut *tx)
    .await?;
    match revoked {
        None => return Err(Error::NoCertificate(id)),
        Some(Some(_)) => {
            return Err(Invalid::new(
                "certificate",
                InvalidCode::Revoked,
                "was revoked, and never changes again",
            )
            .into())
        }
        Some(None) => {}
    }
    bind(sqlx::query(update).bind(id.0))
        .execute(&mut *tx)
        .await?;
    let changed = read(&mut tx, id).await?;
    tx.commit().await?;
    Ok(changed)
}
