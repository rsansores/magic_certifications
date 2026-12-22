//! The bounds of what a version holds: every text, number and list a
//! version is checked against before it is written, and that its OpenAPI
//! schemas say. Texts are counted in characters.

/// The longest title of a version, a lesson or a quiz, and the longest
/// text of a choice.
pub const LONGEST_TITLE: usize = 255;

/// The longest summary, description or question.
pub const LONGEST_TEXT: usize = 10_000;

/// The longest key of a lesson, a quiz, a question or a choice.
pub const LONGEST_KEY: usize = 64;

/// The longest name of a video, as the application's storage names it.
pub const LONGEST_VIDEO: usize = 1_024;

/// The most seconds a lesson says its video lasts: a day.
pub const LONGEST_DURATION: u32 = 86_400;

/// The longest address a player reads a video at, as the application's
/// storage gives it.
pub const LONGEST_ADDRESS: usize = 4_096;

/// The most lessons, quizzes and sections a syllabus holds.
pub const MOST_ITEMS: usize = 200;

/// The most questions a quiz's pool holds.
pub const MOST_QUESTIONS: usize = 500;

/// The fewest choices a question has.
pub const FEWEST_CHOICES: usize = 2;

/// The most choices a question has.
pub const MOST_CHOICES: usize = 10;

/// The most attempts a quiz allows.
pub const MOST_ATTEMPTS: u8 = 10;

/// The most months a certificate is valid.
pub const MOST_VALID_MONTHS: u16 = 120;

/// The longest identifier of a learner, as the application names them.
pub const LONGEST_LEARNER: usize = 255;

/// The longest name of a certificate's holder, as it is printed.
pub const LONGEST_HOLDER: usize = 255;

/// The longest reason a certificate is revoked for.
pub const LONGEST_REASON: usize = 1_000;

/// The longest text the public registry is searched for.
pub const LONGEST_SEARCH: usize = 255;

/// The most certificates a page of the public registry lists.
pub const MOST_LISTED: u16 = 100;

/// How many certificates a page of the public registry lists unless the
/// application asks for another number.
pub const DEFAULT_LISTED: u16 = 20;

/// The longest key of a feature of the application, as the application
/// names it.
pub const LONGEST_FEATURE: usize = 1_024;

/// The longest fingerprint of a feature of the application.
pub const LONGEST_FINGERPRINT: usize = 255;

/// The most features the application lists, and a lesson covers.
pub const MOST_FEATURES: usize = 10_000;
