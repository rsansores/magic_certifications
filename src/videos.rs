//! A lesson's video, kept by the application's storage: the crate holds
//! only the name the storage gives it, and asks the storage for an address
//! a player reads it at.

use crate::check::{Invalid, InvalidCode};
use crate::learning::Coursework;
use crate::limits::LONGEST_ADDRESS;
use crate::model::{Lesson, Version};
use crate::Error;
use serde::Serialize;
use time::OffsetDateTime;

/// The application's storage of videos: what gives a player an address to
/// read a lesson's video at, for a while.
///
/// ```
/// use magic_certifications::{Address, Videos};
/// use time::{Duration, OffsetDateTime};
///
/// struct Bucket;
///
/// #[async_trait::async_trait]
/// impl Videos for Bucket {
///     async fn address(
///         &self,
///         video: &str,
///     ) -> Result<Address, Box<dyn std::error::Error + Send + Sync>> {
///         let expires_at = OffsetDateTime::now_utc() + Duration::minutes(15);
///         Ok(Address::new(format!("https://cdn.example.com/{video}?signed"), expires_at))
///     }
/// }
/// ```
#[async_trait::async_trait]
pub trait Videos: Send + Sync {
    /// An address a player reads the video `video` at — a lesson's
    /// [`Lesson::video`](crate::Lesson::video), as the storage named it —
    /// valid until it expires. The address should give away no other
    /// video's.
    ///
    /// # Errors
    ///
    /// The storage's, which [`address`] gives back as [`Error::Video`].
    async fn address(
        &self,
        video: &str,
    ) -> Result<Address, Box<dyn std::error::Error + Send + Sync>>;
}

/// Where a player reads a video, and until when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationVideoAddress,
        description = "Where a player reads the video of a lesson, and until when."
    )
)]
#[non_exhaustive]
pub struct Address {
    /// The address.
    #[cfg_attr(feature = "utoipa", schema(max_length = 4_096))]
    pub url: String,
    /// When it stops being valid.
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(test, ts(type = "string"))]
    pub expires_at: OffsetDateTime,
}

impl Address {
    /// `url`, valid until `expires_at`.
    pub fn new(url: impl Into<String>, expires_at: OffsetDateTime) -> Self {
        Self {
            url: url.into(),
            expires_at,
        }
    }
}

/// What has lessons a player reads the videos of: a [`Version`], as its
/// editor reads it, or a [`Coursework`], as its learner does.
pub trait Lessons {
    /// The lesson with the key `key`.
    fn lesson(&self, key: &str) -> Option<&Lesson>;
}

impl Lessons for Version {
    fn lesson(&self, key: &str) -> Option<&Lesson> {
        Version::lesson(self, key)
    }
}

impl Lessons for Coursework {
    fn lesson(&self, key: &str) -> Option<&Lesson> {
        Coursework::lesson(self, key)
    }
}

/// The address of the video of the lesson `lesson` of `of` — a
/// [`Version`] or a learner's [`Coursework`] — from `videos`.
///
/// # Errors
///
/// [`Error::NoLesson`] when it has no such lesson; [`Error::Refused`]
/// with [`InvalidCode::NoVideo`](crate::InvalidCode::NoVideo) at `lesson`
/// when it is a draft's lesson with no video yet; [`Error::Video`] when
/// the storage gives no address, or one longer than [`LONGEST_ADDRESS`]
/// characters.
pub async fn address(
    videos: &dyn Videos,
    of: &(impl Lessons + Sync),
    lesson: &str,
) -> Result<Address, Error> {
    let lesson = of
        .lesson(lesson)
        .ok_or_else(|| Error::NoLesson(lesson.to_owned()))?;
    if lesson.video.trim().is_empty() {
        return Err(Invalid::new("lesson", InvalidCode::NoVideo, "has no video yet").into());
    }
    let address = videos.address(&lesson.video).await.map_err(Error::Video)?;
    let length = address.url.chars().count();
    if length > LONGEST_ADDRESS {
        return Err(Error::Video(
            format!("an address of {length} characters, longer than {LONGEST_ADDRESS}").into(),
        ));
    }
    Ok(address)
}
