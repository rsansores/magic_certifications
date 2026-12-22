//! Why a read or a write of a course failed.

use crate::certificate::{CertificateId, CertificateNumber};
use crate::check::Invalid;
use crate::learning::{AttemptId, EnrollmentId};
use crate::model::CourseId;

/// The SQLSTATE the database refuses a change of a published version with
/// (`sql/postgres/1.sql`).
pub(crate) const PUBLISHED_SQLSTATE: &str = "MCP01";

/// Why a read or a write of a course, or of what a learner does in one,
/// failed.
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
    /// The version has no quiz of the key.
    #[error("the version has no quiz `{0}`")]
    NoQuiz(String),
    /// The version has no section of the key.
    #[error("the version has no section `{0}`")]
    NoSection(String),
    /// The syllabus has no lesson, quiz or section of the key.
    #[error("the syllabus has nothing keyed `{0}`")]
    NoItem(String),
    /// The quiz has no question of the key.
    #[error("the quiz has no question `{0}`")]
    NoQuestion(String),
    /// No enrollment has the id.
    #[error("no enrollment is {0}")]
    NoEnrollment(EnrollmentId),
    /// No attempt has the id.
    #[error("no attempt is {0}")]
    NoAttempt(AttemptId),
    /// No certificate has the id.
    #[error("no certificate is {0}")]
    NoCertificate(CertificateId),
    /// No certificate has the number.
    #[error("no certificate is numbered {0}")]
    NoNumber(CertificateNumber),
    /// Every number drawn for a certificate was another's: the
    /// application's random numbers repeat themselves.
    #[error("{0} numbers drawn for a certificate were all issued already")]
    NumbersSpent(u32),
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
    /// [`InvalidCode::Published`](crate::InvalidCode::Published); anything else, [`Error::Database`].
    fn from(error: sqlx::Error) -> Self {
        let published = error
            .as_database_error()
            .and_then(|e| e.code())
            .is_some_and(|code| code == PUBLISHED_SQLSTATE);
        if published {
            Error::Refused(Invalid::published())
        } else {
            Error::Database(error)
        }
    }
}
