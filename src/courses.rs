//! Courses and their versions, read and written in the application's
//! database: each function takes a connection — or a transaction, which
//! derefs to one — so that the application writes its own rows beside the
//! crate's in one transaction when it wants to.
//!
//! A course is created with a draft, version 1; a draft is saved as often
//! as an editor likes and published once, after which it never changes. A
//! later version is opened as a draft copied from the newest published,
//! one draft at a time, with the features its lessons cover
//! ([`coverage`]). A draft may be discarded instead of published, the
//! course's first one included: the next draft opened then takes its
//! number, and a course left with no version opens version 1 again with
//! its content ([`open_first`]).
//!
//! [`coverage`]: crate::coverage

use crate::check::{Invalid, InvalidCode};
use crate::model::{Content, Course, CourseId, Item, Version, VersionSummary};
use crate::Error;
use sqlx::types::Json;
use sqlx::{Connection, PgConnection};
use time::OffsetDateTime;

/// A row of `magic_certifications.versions`.
pub(crate) type VersionRow = (
    i64,
    i32,
    Json<Content>,
    OffsetDateTime,
    Option<OffsetDateTime>,
    i32,
);

const VERSION: &str = "SELECT course_id, number, content, created_at, published_at, revision \
                       FROM magic_certifications.versions";

pub(crate) fn version_of(
    (course, number, Json(content), created_at, published_at, revision): VersionRow,
) -> Version {
    Version {
        course: CourseId(course),
        number,
        created_at,
        published_at,
        revision,
        content,
    }
}

/// Creates a course whose first version, a draft, is `content`.
///
/// # Errors
///
/// [`Error::Refused`] when `content` does not [check](Content::check);
/// [`Error::Database`].
pub async fn create(conn: &mut PgConnection, content: &Content) -> Result<Version, Error> {
    content.check()?;
    let mut tx = conn.begin().await?;
    let (id,): (i64,) =
        sqlx::query_as("INSERT INTO magic_certifications.courses DEFAULT VALUES RETURNING id")
            .fetch_one(&mut *tx)
            .await?;
    let row: VersionRow = sqlx::query_as(
        "INSERT INTO magic_certifications.versions (course_id, number, content) \
         VALUES ($1, 1, $2) \
         RETURNING course_id, number, content, created_at, published_at, revision",
    )
    .bind(id)
    .bind(Json(content))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(version_of(row))
}

const COURSE: &str = "SELECT c.id, \
            (SELECT v.content ->> 'title' FROM magic_certifications.versions v \
              WHERE v.course_id = c.id ORDER BY v.number DESC LIMIT 1), \
            (SELECT max(v.number) FROM magic_certifications.versions v \
              WHERE v.course_id = c.id AND v.published_at IS NOT NULL), \
            (SELECT v.number FROM magic_certifications.versions v \
              WHERE v.course_id = c.id AND v.published_at IS NULL), \
            c.created_at \
       FROM magic_certifications.courses c";

type CourseRow = (
    i64,
    Option<String>,
    Option<i32>,
    Option<i32>,
    OffsetDateTime,
);

fn course_of((id, title, published, draft, created_at): CourseRow) -> Course {
    Course {
        id: CourseId(id),
        title: title.unwrap_or_default(),
        published,
        draft,
        created_at,
    }
}

/// Every course, the oldest first.
///
/// # Errors
///
/// [`Error::Database`].
pub async fn courses(conn: &mut PgConnection) -> Result<Vec<Course>, Error> {
    let rows: Vec<CourseRow> = sqlx::query_as(&format!("{COURSE} ORDER BY c.id"))
        .fetch_all(&mut *conn)
        .await?;
    Ok(rows.into_iter().map(course_of).collect())
}

/// The course `id`.
///
/// # Errors
///
/// [`Error::NoCourse`]; [`Error::Database`].
pub async fn course(conn: &mut PgConnection, id: CourseId) -> Result<Course, Error> {
    let row: Option<CourseRow> = sqlx::query_as(&format!("{COURSE} WHERE c.id = $1"))
        .bind(id.0)
        .fetch_optional(&mut *conn)
        .await?;
    row.map(course_of).ok_or(Error::NoCourse(id))
}

/// The versions of the course `id`, the newest first; none when its only
/// draft was discarded.
///
/// # Errors
///
/// [`Error::NoCourse`]; [`Error::Database`].
pub async fn versions(conn: &mut PgConnection, id: CourseId) -> Result<Vec<VersionSummary>, Error> {
    let rows: Vec<(i32, Option<String>, OffsetDateTime, Option<OffsetDateTime>)> = sqlx::query_as(
        "SELECT number, content ->> 'title', created_at, published_at \
               FROM magic_certifications.versions WHERE course_id = $1 ORDER BY number DESC",
    )
    .bind(id.0)
    .fetch_all(&mut *conn)
    .await?;
    if rows.is_empty() {
        // A course whose only draft was discarded has none.
        course(conn, id).await?;
    }
    Ok(rows
        .into_iter()
        .map(|(number, title, created_at, published_at)| VersionSummary {
            number,
            title: title.unwrap_or_default(),
            created_at,
            published_at,
        })
        .collect())
}

/// Version `number` of the course `id`.
///
/// # Errors
///
/// [`Error::NoVersion`] when the course has no such version, or there is no
/// such course; [`Error::Database`].
pub async fn version(conn: &mut PgConnection, id: CourseId, number: i32) -> Result<Version, Error> {
    let row: Option<VersionRow> =
        sqlx::query_as(&format!("{VERSION} WHERE course_id = $1 AND number = $2"))
            .bind(id.0)
            .bind(number)
            .fetch_optional(&mut *conn)
            .await?;
    row.map(version_of)
        .ok_or(Error::NoVersion { course: id, number })
}

/// The newest version of the course `id` that is published: the one a
/// person who starts the course now starts. None before the first is.
///
/// # Errors
///
/// [`Error::NoCourse`]; [`Error::Database`].
pub async fn newest_published(
    conn: &mut PgConnection,
    id: CourseId,
) -> Result<Option<Version>, Error> {
    let row: Option<VersionRow> = sqlx::query_as(&format!(
        "{VERSION} WHERE course_id = $1 AND published_at IS NOT NULL \
         ORDER BY number DESC LIMIT 1"
    ))
    .bind(id.0)
    .fetch_optional(&mut *conn)
    .await?;
    match row {
        Some(row) => Ok(Some(version_of(row))),
        None => course(conn, id).await.map(|_| None),
    }
}

/// Locks the course `id` until the transaction ends: its writes are one at
/// a time.
pub(crate) async fn lock(conn: &mut PgConnection, id: CourseId) -> Result<(), Error> {
    sqlx::query("SELECT 1 FROM magic_certifications.courses WHERE id = $1 FOR UPDATE")
        .bind(id.0)
        .fetch_optional(&mut *conn)
        .await?
        .map(|_| ())
        .ok_or(Error::NoCourse(id))
}

/// Holds the course `id` as it is until the transaction ends, with every
/// other that holds it so: no write of it ([`lock`]) happens meanwhile, and
/// one under way is waited for.
pub(crate) async fn share(conn: &mut PgConnection, id: CourseId) -> Result<(), Error> {
    sqlx::query("SELECT 1 FROM magic_certifications.courses WHERE id = $1 FOR SHARE")
        .bind(id.0)
        .fetch_optional(&mut *conn)
        .await?
        .map(|_| ())
        .ok_or(Error::NoCourse(id))
}

/// Counts a write of a draft of the course `id`, which the caller holds
/// locked, and answers the revision the draft written takes. The count is
/// the course's and only grows, so a draft discarded and opened again
/// under its number never takes a revision it had.
async fn revise(conn: &mut PgConnection, id: CourseId) -> Result<i32, Error> {
    Ok(sqlx::query_scalar(
        "UPDATE magic_certifications.courses SET revision = revision + 1 \
          WHERE id = $1 RETURNING revision",
    )
    .bind(id.0)
    .fetch_one(&mut *conn)
    .await?)
}

/// Refuses `read`, the revision an editor read, when it is no longer
/// `version`'s: it was written since.
fn fresh(version: &Version, read: Option<i32>) -> Result<(), Error> {
    if read.is_some_and(|read| read != version.revision) {
        return Err(Invalid::new(
            "revision",
            InvalidCode::Stale,
            format!(
                "is no longer the draft's, which was saved since: it is at revision {}",
                version.revision
            ),
        )
        .into());
    }
    Ok(())
}

/// Version `number` of the course `id`, which is a draft, the course
/// locked until the transaction ends.
pub(crate) async fn draft(
    conn: &mut PgConnection,
    id: CourseId,
    number: i32,
) -> Result<Version, Error> {
    lock(conn, id).await.map_err(|e| match e {
        Error::NoCourse(_) => Error::NoVersion { course: id, number },
        e => e,
    })?;
    let version = version(conn, id, number).await?;
    if version.is_published() {
        return Err(Invalid::published().into());
    }
    Ok(version)
}

/// Opens a draft of the course `id`: its next version, a copy of the
/// newest published, its lessons linked to the features they covered
/// there. A course with no version (its only draft [discarded](discard))
/// has none to copy: [`open_first`] opens its version 1 again.
///
/// # Errors
///
/// [`Error::Refused`] with [`InvalidCode::DraftOpen`] at `course` when the
/// course has a draft already, or with [`InvalidCode::NotPublished`] at
/// `course` when it has no version; [`Error::NoCourse`];
/// [`Error::Database`].
pub async fn open_draft(conn: &mut PgConnection, id: CourseId) -> Result<Version, Error> {
    let mut tx = conn.begin().await?;
    lock(&mut tx, id).await?;
    // A draft is always the newest version.
    let newest: Option<(i32, Json<Content>, bool)> = sqlx::query_as(
        "SELECT number, content, published_at IS NULL FROM magic_certifications.versions \
          WHERE course_id = $1 ORDER BY number DESC LIMIT 1",
    )
    .bind(id.0)
    .fetch_optional(&mut *tx)
    .await?;
    let (number, content) = match newest {
        Some((_, _, true)) => {
            return Err(Invalid::new(
                "course",
                InvalidCode::DraftOpen,
                "has a draft already: edit it, or publish it, first",
            )
            .into());
        }
        Some((number, Json(content), false)) => (number + 1, content),
        None => {
            return Err(Invalid::new(
                "course",
                InvalidCode::NotPublished,
                "has no version to copy: open its first with its content",
            )
            .into());
        }
    };
    let revision = revise(&mut tx, id).await?;
    let row: VersionRow = sqlx::query_as(
        "INSERT INTO magic_certifications.versions (course_id, number, content, revision) \
         VALUES ($1, $2, $3, $4) \
         RETURNING course_id, number, content, created_at, published_at, revision",
    )
    .bind(id.0)
    .bind(number)
    .bind(Json(&content))
    .bind(revision)
    .fetch_one(&mut *tx)
    .await?;
    // The features its lessons cover, as the version it copies has them.
    sqlx::query(
        "INSERT INTO magic_certifications.lesson_features \
                (course_id, number, lesson, feature, fingerprint, title) \
         SELECT course_id, $2, lesson, feature, fingerprint, title \
           FROM magic_certifications.lesson_features WHERE course_id = $1 AND number = $2 - 1",
    )
    .bind(id.0)
    .bind(number)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(version_of(row))
}

/// Opens version 1 of the course `id`, a draft, as `content`, when the
/// course has no version: its only draft was [discarded](discard). It is
/// linked to no feature.
///
/// # Errors
///
/// [`Error::Refused`] when `content` does not [check](Content::check), or
/// at `course` when the course has a version already: with
/// [`InvalidCode::DraftOpen`] when it has a draft, which is edited, and with
/// [`InvalidCode::Published`] when it has none, a draft of the newest
/// published being opened with [`open_draft`]; [`Error::NoCourse`];
/// [`Error::Database`].
pub async fn open_first(
    conn: &mut PgConnection,
    id: CourseId,
    content: &Content,
) -> Result<Version, Error> {
    content.check()?;
    let mut tx = conn.begin().await?;
    lock(&mut tx, id).await?;
    let revision = revise(&mut tx, id).await?;
    let row: Option<VersionRow> = sqlx::query_as(
        "INSERT INTO magic_certifications.versions (course_id, number, content, revision) \
         SELECT $1, 1, $2, $3 WHERE NOT EXISTS \
                (SELECT 1 FROM magic_certifications.versions WHERE course_id = $1) \
         RETURNING course_id, number, content, created_at, published_at, revision",
    )
    .bind(id.0)
    .bind(Json(content))
    .bind(revision)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row else {
        // A draft is always the newest version.
        let draft: bool = sqlx::query_scalar(
            "SELECT published_at IS NULL FROM magic_certifications.versions \
              WHERE course_id = $1 ORDER BY number DESC LIMIT 1",
        )
        .bind(id.0)
        .fetch_one(&mut *tx)
        .await?;
        let refusal = if draft {
            Invalid::new(
                "course",
                InvalidCode::DraftOpen,
                "has a draft already: edit it, or publish it, first",
            )
        } else {
            Invalid::new(
                "course",
                InvalidCode::Published,
                "has its version 1 published already: open a draft of the newest",
            )
        };
        return Err(refusal.into());
    };
    tx.commit().await?;
    Ok(version_of(row))
}

/// Saves `content` as version `number` of the course `id`, a draft,
/// whatever it held: its revision is one more. A lesson it no longer has
/// is unlinked from the features it covered. An editor that must not write
/// over what another saved meanwhile sends the revision it read to
/// [`edit`].
///
/// # Errors
///
/// [`Error::Refused`] when `content` does not [check](Content::check), or
/// with [`InvalidCode::Published`] at `version` when the version is
/// published; [`Error::NoVersion`]; [`Error::Database`].
pub async fn save(
    conn: &mut PgConnection,
    id: CourseId,
    number: i32,
    content: &Content,
) -> Result<Version, Error> {
    let mut tx = conn.begin().await?;
    draft(&mut tx, id, number).await?;
    let saved = write(&mut tx, id, number, content).await?;
    tx.commit().await?;
    Ok(saved)
}

/// Edits version `number` of the course `id`, a draft, in one step:
/// `change` is handed its content as it is now, the course locked, and
/// what it leaves is saved — checked as [`save`] checks it, the revision
/// one more — with what `change` answers. It is where a part of a draft is
/// edited ([`Content::add`], [`Content::set`], [`Content::move_item`],
/// [`Content::set_question`]…) without the rest being sent, and where an
/// edit is decided against the draft as it is, not as it was read.
///
/// `revision` is the [`Version::revision`] the editor read, when what it
/// sends was decided on that reading: a draft saved since is refused, and
/// nothing is written. None edits the draft as it is, which is right for
/// an edit that names its part by key and holds whatever the rest became.
///
/// `change` fails with the application's own error, which only has to
/// hold the crate's (`From<Error>`): when it does, nothing is written.
///
/// ```no_run
/// use magic_certifications::{courses, CourseId, Error, Item, Lesson};
///
/// # async fn run(pool: sqlx::PgPool, course: CourseId, revision: i32) -> Result<(), Error> {
/// let mut conn = pool.acquire().await?;
/// let (draft, title) = courses::edit(&mut conn, course, 2, Some(revision), |content| {
///     content.add(Item::Lesson(Lesson::new("orders", "Orders", "")))?;
///     content.move_item("orders", 0, None)?;
///     Ok::<_, Error>(content.title.clone())
/// })
/// .await?;
/// assert_eq!(draft.revision, revision + 1);
/// # let _ = title;
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// What `change` fails with; and, as the application's error,
/// [`Error::Refused`] with [`InvalidCode::Stale`] at `revision` when the
/// draft was saved since that revision, with [`InvalidCode::Published`] at
/// `version` when the version is published, or when what `change` left
/// does not [check](Content::check); [`Error::NoVersion`];
/// [`Error::Database`].
pub async fn edit<T, E, F>(
    conn: &mut PgConnection,
    id: CourseId,
    number: i32,
    revision: Option<i32>,
    change: F,
) -> Result<(Version, T), E>
where
    E: From<Error>,
    F: FnOnce(&mut Content) -> Result<T, E>,
{
    let mut tx = conn.begin().await.map_err(Error::from)?;
    let mut version = draft(&mut tx, id, number).await?;
    fresh(&version, revision)?;
    let answer = change(&mut version.content)?;
    let saved = write(&mut tx, id, number, &version.content).await?;
    tx.commit().await.map_err(Error::from)?;
    Ok((saved, answer))
}

/// Writes `content` as version `number` of the course `id`, a draft the
/// caller holds locked ([`draft`]), its revision one more.
async fn write(
    tx: &mut PgConnection,
    id: CourseId,
    number: i32,
    content: &Content,
) -> Result<Version, Error> {
    content.check()?;
    let revision = revise(&mut *tx, id).await?;
    let row: VersionRow = sqlx::query_as(
        "UPDATE magic_certifications.versions SET content = $3, revision = $4 \
          WHERE course_id = $1 AND number = $2 \
         RETURNING course_id, number, content, created_at, published_at, revision",
    )
    .bind(id.0)
    .bind(number)
    .bind(Json(content))
    .bind(revision)
    .fetch_one(&mut *tx)
    .await?;
    // A lesson the draft no longer has covers nothing.
    let lessons: Vec<&str> = content
        .syllabus
        .iter()
        .filter_map(|item| match item {
            Item::Lesson(lesson) => Some(lesson.key.as_str()),
            Item::Quiz(_) | Item::Section(_) => None,
        })
        .collect();
    sqlx::query(
        "DELETE FROM magic_certifications.lesson_features \
          WHERE course_id = $1 AND number = $2 AND lesson <> ALL ($3::text[])",
    )
    .bind(id.0)
    .bind(number)
    .bind(&lessons)
    .execute(&mut *tx)
    .await?;
    Ok(version_of(row))
}

/// Discards version `number` of the course `id`, a draft, and the features
/// its lessons were linked to, as if it had never been opened: the next
/// draft opened is the same number again, copied from the newest published
/// when there is one. Answers the version as it was. A course's only
/// version, never published, is discarded too: the course is left with no
/// version, its title empty, until [`open_first`] opens version 1 again
/// with its content. The draft opened next under the number takes a
/// revision the discarded one never had, so an edit or a publication
/// decided on the discarded one is refused as stale. Since the number is used
/// again, rows the application keys by version number beside the crate's
/// (and the videos it stored for the draft's lessons) are its own to remove
/// with it.
///
/// # Errors
///
/// [`Error::Refused`] with [`InvalidCode::Published`] at `version` when the
/// version is published; [`Error::NoVersion`]; [`Error::Database`].
pub async fn discard(conn: &mut PgConnection, id: CourseId, number: i32) -> Result<Version, Error> {
    let mut tx = conn.begin().await?;
    let draft = draft(&mut tx, id, number).await?;
    sqlx::query(
        "DELETE FROM magic_certifications.lesson_features WHERE course_id = $1 AND number = $2",
    )
    .bind(id.0)
    .bind(number)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM magic_certifications.versions WHERE course_id = $1 AND number = $2")
        .bind(id.0)
        .bind(number)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(draft)
}

/// Publishes version `number` of the course `id`: from now on it never
/// changes, and a person who starts the course starts it.
///
/// `revision` is the [`Version::revision`] of the draft its publisher
/// read, when what is published must be what they read: a draft written
/// since is refused rather than published as someone else left it, which
/// nothing could undo. With `None` the draft is published as it is.
///
/// # Errors
///
/// [`Error::Refused`] with [`InvalidCode::Stale`] at `revision` when the
/// draft was written since that revision, when its content is not
/// [publishable](Content::check_publishable), or with
/// [`InvalidCode::Published`] at `version` when it is published already;
/// [`Error::NoVersion`]; [`Error::Database`].
pub async fn publish(
    conn: &mut PgConnection,
    id: CourseId,
    number: i32,
    revision: Option<i32>,
) -> Result<Version, Error> {
    let mut tx = conn.begin().await?;
    let draft = draft(&mut tx, id, number).await?;
    fresh(&draft, revision)?;
    draft.content.check_publishable()?;
    let row: VersionRow = sqlx::query_as(
        "UPDATE magic_certifications.versions SET published_at = now() \
          WHERE course_id = $1 AND number = $2 \
         RETURNING course_id, number, content, created_at, published_at, revision",
    )
    .bind(id.0)
    .bind(number)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(version_of(row))
}
