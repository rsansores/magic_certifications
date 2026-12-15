//! Why a read or a write of a course failed.

use crate::check::{Invalid, InvalidCode};
use crate::model::CourseId;

/// The SQLSTATE the database refuses a change of a published version with
/// (`sql/postgres/1.sql`).
pub(crate) const PUBLISHED_SQLSTATE: &str = "MCP01";

/// Why a read or a write of a course failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// What was sent cannot be written, or the write cannot be made: the
    /// part, a code and the reason, for the caller.
    #[error("refused: {0}")]
    Refused(#[from] Invalid),
    /// No course has the id.
    #[error("no course is {0}")]
    NoCourse(CourseId),
    /// The course has no version of the number.
    #[error("course {course} has no version {number}")]
    NoVersion {
        /// The course.
        course: CourseId,
        /// The number asked for.
        number: i32,
    },
    /// The version has no lesson of the key.
    #[error("the version has no lesson `{0}`")]
    NoLesson(String),
    /// The application's storage could not give a video's address.
    #[error("video: {0}")]
    Video(Box<dyn std::error::Error + Send + Sync>),
    /// The database's schema `magic_certifications` is not at this build's
    /// version, or is not the crate's.
    #[error("schema: {0}")]
    Schema(String),
    /// The database refused a query, or could not be reached.
    #[error("database: {0}")]
    Database(sqlx::Error),
}

impl From<sqlx::Error> for Error {
    /// A change of a published version the database refused is
    /// [`InvalidCode::Published`]; anything else, [`Error::Database`].
    fn from(error: sqlx::Error) -> Self {
        let published = error
            .as_database_error()
            .and_then(|e| e.code())
            .is_some_and(|code| code == PUBLISHED_SQLSTATE);
        if published {
            Error::Refused(Invalid::new(
                "version",
                InvalidCode::Published,
                "is published, and a published version never changes",
            ))
        } else {
            Error::Database(error)
        }
    }
}
