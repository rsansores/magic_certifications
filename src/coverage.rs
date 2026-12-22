//! The features of the application each lesson covers, read and written in
//! the application's database over a connection or its transaction, like
//! [`courses`]; and how much of the application they cover.
//!
//! The application lists its features ([`Feature`]): a key, a title and a
//! fingerprint, from wherever it keeps them — its specification, its
//! screens, its manual. A lesson of any version, a draft or a published
//! one, is linked to the features its video shows ([`link`]), each kept
//! with its fingerprint of that moment; the next draft opened copies the
//! links. [`coverage`] answers, for a
//! version and the application's list of now, the features covered, those
//! not, the share, and the stale lessons: those covering a feature that
//! changed since, or that the list no longer holds.
//!
//! What a lesson covers is a fact about its video, not a part of the
//! course: a published version never changes, and its links do. So does
//! the confirmation ([`confirm`]): someone watched the
//! video again and it still shows what the application does, so each
//! feature it covers keeps its fingerprint of now, and one the list no
//! longer holds is let go. A feature the application leaves out of its
//! list leaves the share and the features not covered, so the application
//! passes only those a course is meant to teach.
//!
//! [`courses`]: crate::courses

use crate::check::{Invalid, InvalidCode};
use crate::courses::{self, lock, version_of};
use crate::feature::{check_list, Coverage, Feature, LessonFeatures, Link, VersionLessons};
use crate::limits::MOST_FEATURES;
use crate::model::{CourseId, Version};
use crate::Error;
use sqlx::{Connection, PgConnection};
use std::collections::HashMap;

/// The lessons of version `number` of the course `id`, in the order of
/// its syllabus, each with the features it covers, ordered by key.
///
/// # Errors
///
/// [`Error::NoVersion`]; [`Error::Database`].
pub async fn lessons(
    conn: &mut PgConnection,
    id: CourseId,
    number: i32,
) -> Result<Vec<LessonFeatures>, Error> {
    let version = courses::version(conn, id, number).await?;
    lessons_of(conn, &version).await
}

async fn lessons_of(
    conn: &mut PgConnection,
    version: &Version,
) -> Result<Vec<LessonFeatures>, Error> {
    let rows: Vec<LinkRow> = sqlx::query_as(
        "SELECT lesson, feature, fingerprint, title FROM magic_certifications.lesson_features \
          WHERE course_id = $1 AND number = $2 ORDER BY lesson, feature",
    )
    .bind(version.course.0)
    .bind(version.number)
    .fetch_all(&mut *conn)
    .await?;
    Ok(syllabus_lessons(version, rows))
}

/// A link: its lesson, its feature, and the fingerprint and the title it
/// keeps of it.
type LinkRow = (String, String, String, String);

/// The lessons of `version` in the order of its syllabus, each with the
/// links `rows` hold for its key.
fn syllabus_lessons(version: &Version, rows: Vec<LinkRow>) -> Vec<LessonFeatures> {
    let mut by_lesson: HashMap<String, Vec<Link>> = HashMap::new();
    for (lesson, feature, fingerprint, title) in rows {
        by_lesson.entry(lesson).or_default().push(Link {
            feature,
            fingerprint,
            title,
        });
    }
    version
        .content
        .syllabus
        .iter()
        .filter_map(|item| match item {
            crate::Item::Lesson(lesson) => Some(LessonFeatures {
                lesson: lesson.key.clone(),
                title: lesson.title.clone(),
                features: by_lesson.remove(&lesson.key).unwrap_or_default(),
            }),
            crate::Item::Quiz(_) | crate::Item::Section(_) => None,
        })
        .collect()
}

/// The lessons of every version of the course `id`, the newest version
/// first as [`courses::versions`] lists them, each lesson in the order of
/// its version's syllabus with the features it covers, ordered by key —
/// what [`lessons`] answers of each version, in one statement whatever the
/// number of versions, so every version is read as of the same moment. No
/// versions, and so no lessons, for a course whose only draft was
/// discarded.
///
/// # Errors
///
/// [`Error::NoCourse`]; [`Error::Database`].
pub async fn lessons_of_course(
    conn: &mut PgConnection,
    id: CourseId,
) -> Result<Vec<VersionLessons>, Error> {
    type Row = (
        i64,
        i32,
        sqlx::types::Json<crate::Content>,
        time::OffsetDateTime,
        Option<time::OffsetDateTime>,
        i32,
        sqlx::types::Json<Vec<LinkRow>>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT v.course_id, v.number, v.content, v.created_at, v.published_at, v.revision, \
                COALESCE((SELECT jsonb_agg(jsonb_build_array(f.lesson, f.feature, f.fingerprint, \
                                                             f.title) \
                                           ORDER BY f.lesson, f.feature) \
                            FROM magic_certifications.lesson_features f \
                           WHERE f.course_id = v.course_id AND f.number = v.number), '[]') \
           FROM magic_certifications.versions v \
          WHERE v.course_id = $1 ORDER BY v.number DESC",
    )
    .bind(id.0)
    .fetch_all(&mut *conn)
    .await?;
    if rows.is_empty() {
        // A course whose only draft was discarded has none.
        courses::course(conn, id).await?;
    }
    Ok(rows
        .into_iter()
        .map(
            |(course, number, content, created_at, published_at, revision, links)| {
                let version =
                    version_of((course, number, content, created_at, published_at, revision));
                VersionLessons {
                    number,
                    lessons: syllabus_lessons(&version, links.0),
                }
            },
        )
        .collect())
}

/// The lesson `lesson` of `version`, with the features it covers.
async fn lesson_of(
    conn: &mut PgConnection,
    version: &Version,
    lesson: &str,
) -> Result<LessonFeatures, Error> {
    let title = version
        .lesson(lesson)
        .ok_or_else(|| Error::NoLesson(lesson.to_owned()))?
        .title
        .clone();
    let features = sqlx::query_as(
        "SELECT feature, fingerprint, title FROM magic_certifications.lesson_features \
          WHERE course_id = $1 AND number = $2 AND lesson = $3 ORDER BY feature",
    )
    .bind(version.course.0)
    .bind(version.number)
    .bind(lesson)
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .map(|(feature, fingerprint, title)| Link {
        feature,
        fingerprint,
        title,
    })
    .collect();
    Ok(LessonFeatures {
        lesson: lesson.to_owned(),
        title,
        features,
    })
}

/// Links the lesson `lesson` of version `number` of the course `id`, a
/// draft or a published one, to `features`, as the application lists them
/// now: they become all the features it covers, each kept with its
/// fingerprint. None unlinks it from every one. Only this version's links
/// change: a draft already opened from it keeps the links it copied.
///
/// # Errors
///
/// [`Error::Refused`] when `features` holds more than
/// [`MOST_FEATURES`], a key twice, or a
/// feature that does not [check](Feature::check), at `features[i]`;
/// [`Error::NoVersion`]; [`Error::NoLesson`]; [`Error::Database`].
pub async fn link(
    conn: &mut PgConnection,
    id: CourseId,
    number: i32,
    lesson: &str,
    features: &[Feature],
) -> Result<LessonFeatures, Error> {
    check_list("features", features)?;
    let mut tx = conn.begin().await?;
    let version = locked_lesson(&mut tx, id, number, lesson).await?;
    sqlx::query(
        "DELETE FROM magic_certifications.lesson_features \
          WHERE course_id = $1 AND number = $2 AND lesson = $3",
    )
    .bind(id.0)
    .bind(number)
    .bind(lesson)
    .execute(&mut *tx)
    .await?;
    let (keys, fingerprints, titles) = columns(features);
    sqlx::query(
        "INSERT INTO magic_certifications.lesson_features \
                (course_id, number, lesson, feature, fingerprint, title) \
         SELECT $1, $2, $3, f.key, f.fingerprint, f.title \
           FROM unnest($4::text[], $5::text[], $6::text[]) AS f (key, fingerprint, title)",
    )
    .bind(id.0)
    .bind(number)
    .bind(lesson)
    .bind(&keys)
    .bind(&fingerprints)
    .bind(&titles)
    .execute(&mut *tx)
    .await?;
    let linked = lesson_of(&mut tx, &version, lesson).await?;
    tx.commit().await?;
    Ok(linked)
}

/// The keys, the fingerprints and the titles of `features`, each a column.
fn columns(features: &[Feature]) -> (Vec<&str>, Vec<&str>, Vec<&str>) {
    (
        features.iter().map(|f| f.key.as_str()).collect(),
        features.iter().map(|f| f.fingerprint.as_str()).collect(),
        features.iter().map(|f| f.title.as_str()).collect(),
    )
}

/// Links the lesson `lesson` of version `number` of the course `id` to
/// `feature`, one more of those it covers, kept with its fingerprint and
/// its title of now; the others stay as they are. Linked already, it keeps
/// those of now, as if its video had been confirmed for it.
///
/// # Errors
///
/// [`Error::Refused`] when `feature` does not [check](Feature::check), at
/// `feature.key`, `feature.title` or `feature.fingerprint`, or with
/// [`InvalidCode::TooMany`] at `features` when the lesson would cover more
/// than [`MOST_FEATURES`]; [`Error::NoVersion`]; [`Error::NoLesson`];
/// [`Error::Database`].
pub async fn link_feature(
    conn: &mut PgConnection,
    id: CourseId,
    number: i32,
    lesson: &str,
    feature: &Feature,
) -> Result<LessonFeatures, Error> {
    feature.check("feature")?;
    let mut tx = conn.begin().await?;
    let version = locked_lesson(&mut tx, id, number, lesson).await?;
    sqlx::query(
        "INSERT INTO magic_certifications.lesson_features \
                (course_id, number, lesson, feature, fingerprint, title) \
         VALUES ($1, $2, $3, $4, $5, $6) \
         ON CONFLICT (course_id, number, lesson, feature) \
         DO UPDATE SET fingerprint = excluded.fingerprint, title = excluded.title",
    )
    .bind(id.0)
    .bind(number)
    .bind(lesson)
    .bind(&feature.key)
    .bind(&feature.fingerprint)
    .bind(&feature.title)
    .execute(&mut *tx)
    .await?;
    let linked = lesson_of(&mut tx, &version, lesson).await?;
    if linked.features.len() > MOST_FEATURES {
        return Err(Invalid::new(
            "features",
            InvalidCode::TooMany,
            format!(
                "holds {}, and holds {MOST_FEATURES} at most",
                linked.features.len()
            ),
        )
        .into());
    }
    tx.commit().await?;
    Ok(linked)
}

/// Unlinks the lesson `lesson` of version `number` of the course `id` from
/// the feature keyed `feature`: it no longer covers it, and the others
/// stay as they are. A feature it does not cover changes nothing.
///
/// # Errors
///
/// [`Error::NoVersion`]; [`Error::NoLesson`]; [`Error::Database`].
pub async fn unlink_feature(
    conn: &mut PgConnection,
    id: CourseId,
    number: i32,
    lesson: &str,
    feature: &str,
) -> Result<LessonFeatures, Error> {
    let mut tx = conn.begin().await?;
    let version = locked_lesson(&mut tx, id, number, lesson).await?;
    sqlx::query(
        "DELETE FROM magic_certifications.lesson_features \
          WHERE course_id = $1 AND number = $2 AND lesson = $3 AND feature = $4",
    )
    .bind(id.0)
    .bind(number)
    .bind(lesson)
    .bind(feature)
    .execute(&mut *tx)
    .await?;
    let unlinked = lesson_of(&mut tx, &version, lesson).await?;
    tx.commit().await?;
    Ok(unlinked)
}

/// Confirms that the video of the lesson `lesson`, of version `number` of
/// the course `id`, still shows what `feature` does, as the application
/// lists it now: the lesson keeps its fingerprint and its title of now,
/// and the other features it covers stay as they are — changed, when they
/// are. A feature the lesson does not cover changes nothing: it is linked
/// with [`link_feature`]; one the application no longer lists is let go
/// with [`unlink_feature`].
///
/// # Errors
///
/// [`Error::Refused`] when `feature` does not [check](Feature::check), at
/// `feature.key`, `feature.title` or `feature.fingerprint`;
/// [`Error::NoVersion`]; [`Error::NoLesson`]; [`Error::Database`].
pub async fn confirm_feature(
    conn: &mut PgConnection,
    id: CourseId,
    number: i32,
    lesson: &str,
    feature: &Feature,
) -> Result<LessonFeatures, Error> {
    feature.check("feature")?;
    let mut tx = conn.begin().await?;
    let version = locked_lesson(&mut tx, id, number, lesson).await?;
    sqlx::query(
        "UPDATE magic_certifications.lesson_features SET fingerprint = $5, title = $6 \
          WHERE course_id = $1 AND number = $2 AND lesson = $3 AND feature = $4",
    )
    .bind(id.0)
    .bind(number)
    .bind(lesson)
    .bind(&feature.key)
    .bind(&feature.fingerprint)
    .bind(&feature.title)
    .execute(&mut *tx)
    .await?;
    let confirmed = lesson_of(&mut tx, &version, lesson).await?;
    tx.commit().await?;
    Ok(confirmed)
}

/// Confirms that the video of the lesson `lesson`, of version `number` of
/// the course `id`, still shows what the application does, by `features`,
/// its list of now: each feature the lesson covers keeps its fingerprint of
/// the list, and one the list no longer holds is let go. The lesson is no
/// longer stale. A published version is confirmed like a draft, since
/// what is confirmed is a fact about the video, not a change to the
/// course.
///
/// # Errors
///
/// [`Error::Refused`] when `features` holds more than
/// [`MOST_FEATURES`], a key twice, or a
/// feature that does not [check](Feature::check), at `features[i]`;
/// [`Error::NoVersion`]; [`Error::NoLesson`]; [`Error::Database`].
pub async fn confirm(
    conn: &mut PgConnection,
    id: CourseId,
    number: i32,
    lesson: &str,
    features: &[Feature],
) -> Result<LessonFeatures, Error> {
    check_list("features", features)?;
    let mut tx = conn.begin().await?;
    let version = locked_lesson(&mut tx, id, number, lesson).await?;
    let (keys, fingerprints, titles) = columns(features);
    sqlx::query(
        "DELETE FROM magic_certifications.lesson_features \
          WHERE course_id = $1 AND number = $2 AND lesson = $3 AND feature <> ALL ($4::text[])",
    )
    .bind(id.0)
    .bind(number)
    .bind(lesson)
    .bind(&keys)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE magic_certifications.lesson_features l \
            SET fingerprint = f.fingerprint, title = f.title \
           FROM unnest($4::text[], $5::text[], $6::text[]) AS f (key, fingerprint, title) \
          WHERE l.course_id = $1 AND l.number = $2 AND l.lesson = $3 AND l.feature = f.key \
            AND (l.fingerprint, l.title) IS DISTINCT FROM (f.fingerprint, f.title)",
    )
    .bind(id.0)
    .bind(number)
    .bind(lesson)
    .bind(&keys)
    .bind(&fingerprints)
    .bind(&titles)
    .execute(&mut *tx)
    .await?;
    let confirmed = lesson_of(&mut tx, &version, lesson).await?;
    tx.commit().await?;
    Ok(confirmed)
}

/// Version `number` of the course `id`, the course locked until the
/// transaction ends, so that its draft is neither saved nor published
/// meanwhile.
async fn locked_version(
    tx: &mut PgConnection,
    id: CourseId,
    number: i32,
) -> Result<Version, Error> {
    lock(tx, id).await.map_err(|e| match e {
        Error::NoCourse(_) => Error::NoVersion { course: id, number },
        e => e,
    })?;
    courses::version(tx, id, number).await
}

/// Version `number` of the course `id`, which has the lesson `lesson`, the
/// course locked until the transaction ends.
async fn locked_lesson(
    tx: &mut PgConnection,
    id: CourseId,
    number: i32,
    lesson: &str,
) -> Result<Version, Error> {
    let version = locked_version(tx, id, number).await?;
    if version.lesson(lesson).is_none() {
        return Err(Error::NoLesson(lesson.to_owned()));
    }
    Ok(version)
}

/// How much of `features`, the application's list of now, version
/// `number` of the course `id` covers, and which of its lessons are stale
/// ([`Coverage::of`]).
///
/// # Errors
///
/// [`Error::Refused`] when `features` holds more than
/// [`MOST_FEATURES`], a key twice, or a
/// feature that does not [check](Feature::check), at `features[i]`;
/// [`Error::NoVersion`]; [`Error::Database`].
pub async fn coverage(
    conn: &mut PgConnection,
    id: CourseId,
    number: i32,
    features: &[Feature],
) -> Result<Coverage, Error> {
    check_list("features", features)?;
    let lessons = lessons(conn, id, number).await?;
    Ok(Coverage::of(&lessons, features))
}
