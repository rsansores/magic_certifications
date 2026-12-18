//! The public registry: the two reads that take no identity, for a page
//! anyone opens. It lists the certificates that are valid and whose holder
//! agreed ([`listed`]), and answers for any number whether it is valid,
//! expired or revoked ([`verify`]), naming the holder only when they agreed
//! and it is not revoked. It never shows a grade.
//!
//! An expired certificate leaves the list from the day after it expires
//! and still verifies, as expired; a revoked one is never listed. `today`
//! is the application's, as it is when [`certificates::claim`] issues one.
//!
//! [`certificates::claim`]: crate::certificates::claim

use crate::certificate::{
    fold, validity, CertificateNumber, Listed, Listing, Search, Verification,
};
use crate::check::{text, Invalid, InvalidCode};
use crate::limits::{LONGEST_SEARCH, MOST_LISTED};
use crate::Error;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};

/// A page of the certificates the registry lists on `today` — valid, not
/// revoked, their holder agreed — whose holder's name holds every word of
/// `search.text`, in any order, ignoring case and accents, or whose number
/// it is; ordered by name, then number; and how many there are in all.
///
/// A number is matched exactly; a name's words, anywhere in it, so a search reads
/// every certificate listed once — the total and the page in one
/// statement. A registry large enough for that to matter can add, in its
/// own migration, a trigram index on the folded name:
/// `CREATE INDEX ON magic_certifications.certificates USING gin (search gin_trgm_ops)`
/// (`pg_trgm`).
///
/// # Errors
///
/// [`Error::Refused`] at `search` when its text is longer than
/// [`LONGEST_SEARCH`] characters or holds U+0000, or at `limit` with
/// [`InvalidCode::OutOfRange`] when it is not from 1 to [`MOST_LISTED`];
/// [`Error::Database`].
pub async fn listed(
    conn: &mut PgConnection,
    search: &Search,
    today: Date,
) -> Result<Listed, Error> {
    text("search", &search.text, LONGEST_SEARCH, false)?;
    if !(1..=MOST_LISTED).contains(&search.limit) {
        return Err(Invalid::new(
            "limit",
            InvalidCode::OutOfRange,
            format!("is not from 1 to {MOST_LISTED}"),
        )
        .into());
    }
    let patterns: Vec<String> = fold(&search.text)
        .split_whitespace()
        .map(|word| {
            format!(
                "%{}%",
                word.replace('\\', "\\\\")
                    .replace('%', "\\%")
                    .replace('_', "\\_")
            )
        })
        .collect();
    let number = CertificateNumber::parse(&search.text)
        .ok()
        .map(String::from);
    // One statement, one scan: the total, and the page beside it (none past
    // the last page).
    let rows: Vec<ListedRow> = sqlx::query_as(
        "WITH matches AS ( \
             SELECT number, holder, title, issued_on, expires_on, search \
             FROM magic_certifications.certificates \
             WHERE listed_at IS NOT NULL AND revoked_at IS NULL \
               AND expires_on >= $1 AND (search LIKE ALL($2::text[]) OR number = $3)) \
         SELECT total.n, page.number, page.holder, page.title, page.issued_on, page.expires_on \
         FROM (SELECT count(*) AS n FROM matches) total \
         LEFT JOIN LATERAL (SELECT * FROM matches ORDER BY search, number LIMIT $4 OFFSET $5) page \
           ON true \
         ORDER BY page.search, page.number",
    )
    .bind(today)
    .bind(&patterns)
    .bind(&number)
    .bind(i64::from(search.limit))
    .bind(i64::from(search.offset))
    .fetch_all(&mut *conn)
    .await?;
    let total = rows.first().map_or(0, |row| row.0);
    Ok(Listed {
        listings: rows
            .into_iter()
            .filter_map(|(_, number, holder, title, issued_on, expires_on)| {
                Some(Listing {
                    number: CertificateNumber::stored(number?),
                    holder: holder?,
                    title: title?,
                    issued_on: issued_on?,
                    expires_on: expires_on?,
                })
            })
            .collect(),
        total: u64::try_from(total).unwrap_or_default(),
    })
}

/// How many the registry lists in all, and one of the page, if any:
/// number, holder, title and days.
type ListedRow = (
    i64,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<Date>,
    Option<Date>,
);

/// A certificate's holder, title, days, and when it was listed and revoked.
type VerifiedRow = (
    String,
    String,
    Date,
    Date,
    Option<OffsetDateTime>,
    Option<OffsetDateTime>,
);

/// The certificate numbered `number`, as anyone who holds the number reads
/// it on `today`: valid, expired or revoked, and its holder's name only
/// when they agreed to be listed and it is not revoked. `number` is read as
/// a person types it ([`CertificateNumber::parse`]), with no prefix of the
/// application's.
///
/// # Errors
///
/// [`Error::Refused`] at `number` with [`InvalidCode::Number`] when it is
/// not a number; [`Error::NoNumber`] when none was issued; [`Error::Database`].
pub async fn verify(
    conn: &mut PgConnection,
    number: &str,
    today: Date,
) -> Result<Verification, Error> {
    let number = CertificateNumber::parse(number)?;
    let row: Option<VerifiedRow> = sqlx::query_as(
        "SELECT holder, title, issued_on, expires_on, listed_at, revoked_at \
             FROM magic_certifications.certificates WHERE number = $1",
    )
    .bind(number.as_str())
    .fetch_optional(&mut *conn)
    .await?;
    let Some((holder, title, issued_on, expires_on, listed_at, revoked_at)) = row else {
        return Err(Error::NoNumber(number));
    };
    Ok(Verification {
        number,
        validity: validity(revoked_at.is_some(), expires_on, today),
        title,
        issued_on,
        expires_on,
        holder: (listed_at.is_some() && revoked_at.is_none()).then_some(holder),
    })
}
