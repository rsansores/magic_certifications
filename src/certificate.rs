//! A certificate: its number, its holder, the days it is valid between, and
//! what the public registry reads of it.

use crate::check::{Invalid, InvalidCode};
use crate::grading::Grade;
use crate::learning::{EnrollmentId, Random};
use crate::model::CourseId;
use serde::{Deserialize, Serialize};
use time::{Date, Month, OffsetDateTime};
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// A certificate, as the application names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(as = CertificationCertificateId, description = "The id of a certificate.")
)]
#[serde(transparent)]
pub struct CertificateId(pub i64);

impl std::fmt::Display for CertificateId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// The 32 characters of a number: the digits and the capital letters but
/// I, L, O and U, which are read as 1, 1, 0 or not at all.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// The characters of a number drawn at random; one more, the last, checks
/// them.
const DRAWN: usize = 8;

/// The number of a certificate, unique and never issued again: nine
/// characters of `0`–`9` and `A`–`Z` but `I`, `L`, `O` and `U`, written in
/// three groups of three, `7KQ-2M9-XA0`. The eight first are drawn at
/// random; the last checks them (Luhn mod 32), so that a character typed
/// wrong, or two next to each other swapped, is told apart from a number
/// that is not issued. An application may write it after a prefix of its
/// own, which it takes off before it parses one.
///
/// ```
/// use magic_certifications::CertificateNumber;
///
/// let number = CertificateNumber::parse("7kq 2m9 xa").unwrap_err();
/// assert_eq!(number.part(), "number");
/// let mut first = |_bound: usize| 0;
/// let drawn = CertificateNumber::draw(&mut first);
/// assert_eq!(drawn.as_str(), "000-000-000");
/// // Read as it is typed: lowercase, spaces, and O for 0.
/// assert_eq!(CertificateNumber::parse(" ooo 000-ooo ").unwrap(), drawn);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(into = "String", try_from = "String")]
pub struct CertificateNumber(String);

impl CertificateNumber {
    /// A number drawn by `random`, its check character after it.
    pub fn draw(random: &mut dyn Random) -> Self {
        let mut digits: Vec<usize> = (0..DRAWN).map(|_| random.below(32) % 32).collect();
        digits.push(check_digit(&digits));
        Self::of(&digits)
    }

    /// The number `text` is, as a person types it: in any case, with
    /// spaces and dashes anywhere, `I` and `L` read as `1` and `O` as `0`.
    ///
    /// # Errors
    ///
    /// An [`Invalid`] at `number` with [`InvalidCode::Number`] when it is not
    /// nine such characters whose last checks the others.
    pub fn parse(text: &str) -> Result<Self, Invalid> {
        let refused = || {
            Invalid::new(
                "number",
                InvalidCode::Number,
                "is not a certificate's number: nine of 0-9 and A-Z but I, L, O and U, the last \
                 checking the others",
            )
        };
        let mut digits = Vec::with_capacity(DRAWN + 1);
        for c in text.chars() {
            if c.is_whitespace() || c == '-' {
                continue;
            }
            let c = match c.to_ascii_uppercase() {
                'I' | 'L' => '1',
                'O' => '0',
                c => c,
            };
            let digit = ALPHABET
                .iter()
                .position(|a| char::from(*a) == c)
                .ok_or_else(refused)?;
            digits.push(digit);
            if digits.len() > DRAWN + 1 {
                return Err(refused());
            }
        }
        if digits.len() != DRAWN + 1 || check_digit(&digits[..DRAWN]) != digits[DRAWN] {
            return Err(refused());
        }
        Ok(Self::of(&digits))
    }

    /// The number, as it is written: `7KQ-2M9-XA0`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The number as the database holds it, written by the crate: its form
    /// is the table's to check, so a row written by anything else reads as
    /// it is rather than failing the read.
    pub(crate) fn stored(text: String) -> Self {
        Self(text)
    }

    fn of(digits: &[usize]) -> Self {
        let mut text = String::with_capacity(11);
        for (i, d) in digits.iter().enumerate() {
            if i > 0 && i % 3 == 0 {
                text.push('-');
            }
            text.push(char::from(ALPHABET[*d]));
        }
        Self(text)
    }
}

/// The character that checks `digits` (Luhn mod 32): every second one from
/// the right doubled, its two base-32 digits added.
fn check_digit(digits: &[usize]) -> usize {
    let sum: usize = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| {
            let addend = if i % 2 == 0 { d * 2 } else { *d };
            addend / 32 + addend % 32
        })
        .sum();
    (32 - sum % 32) % 32
}

impl std::fmt::Display for CertificateNumber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<CertificateNumber> for String {
    fn from(number: CertificateNumber) -> Self {
        number.0
    }
}

impl TryFrom<String> for CertificateNumber {
    type Error = Invalid;

    fn try_from(text: String) -> Result<Self, Invalid> {
        Self::parse(&text)
    }
}

/// The schema of a number: a text of its form, which a derived schema of a
/// newtype cannot say.
#[cfg(feature = "utoipa")]
mod number_schema {
    use super::CertificateNumber;
    use std::borrow::Cow;
    use utoipa::openapi::schema::{ObjectBuilder, Schema, Type};
    use utoipa::openapi::RefOr;
    use utoipa::{PartialSchema, ToSchema};

    impl PartialSchema for CertificateNumber {
        fn schema() -> RefOr<Schema> {
            ObjectBuilder::new()
                .schema_type(Type::String)
                .description(Some(
                    "The number of a certificate, unique and never issued again: nine of 0-9 and \
                     A-Z but I, L, O and U in three groups of three, the last character checking \
                     the others.",
                ))
                .min_length(Some(11))
                .max_length(Some(11))
                .pattern(Some(super::NUMBER_PATTERN))
                .into()
        }
    }

    impl ToSchema for CertificateNumber {
        fn name() -> Cow<'static, str> {
            "CertificationCertificateNumber".into()
        }
    }
}

/// The form of a number as it is written, which the database checks too.
#[cfg(any(test, feature = "utoipa"))]
pub(crate) const NUMBER_PATTERN: &str =
    "^[0-9A-HJKMNP-TV-Z]{3}-[0-9A-HJKMNP-TV-Z]{3}-[0-9A-HJKMNP-TV-Z]{3}$";

/// A day, in JSON as `2026-12-15`.
pub(crate) mod day {
    use serde::Serializer;
    use time::format_description::well_known::Iso8601;
    use time::Date;

    pub(crate) fn serialize<S: Serializer>(day: &Date, serializer: S) -> Result<S::Ok, S::Error> {
        let text = day
            .format(&Iso8601::DATE)
            .map_err(serde::ser::Error::custom)?;
        serializer.serialize_str(&text)
    }
}

/// The day a certificate issued on `issued_on` expires, valid `months`
/// months: the same day of the month that many months later, or that
/// month's last when it is shorter. It is valid on that day, and expired
/// from the next. `None` past the last day [`Date`] holds.
///
/// ```
/// use magic_certifications::expiry;
/// use time::macros::date;
///
/// assert_eq!(expiry(date!(2026-12-15), 36), Some(date!(2029-12-15)));
/// assert_eq!(expiry(date!(2028-02-29), 12), Some(date!(2029-02-28)));
/// ```
#[must_use]
pub fn expiry(issued_on: Date, months: u16) -> Option<Date> {
    let index =
        issued_on.year() * 12 + i32::from(u8::from(issued_on.month())) - 1 + i32::from(months);
    let year = index.div_euclid(12);
    let month = Month::try_from(u8::try_from(index.rem_euclid(12) + 1).ok()?).ok()?;
    let day = issued_on.day().min(month.length(year));
    Date::from_calendar_date(year, month, day).ok()
}

/// Whether a certificate is valid, on a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationValidity,
        description = "Whether a certificate is valid on the day it is read: valid (from the day it was issued to the day it expires, both included), expired (from the day after it expires) or revoked (whatever the day)."
    )
)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Validity {
    /// From the day it was issued to the day it expires, both included.
    Valid,
    /// From the day after it expires.
    Expired,
    /// Revoked, whatever the day.
    Revoked,
}

/// A certificate: issued to the holder of an enrollment that certified,
/// theirs whatever happens to who paid for it, valid for the course's
/// months, and in the public registry only while its holder agrees.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationCertificate,
        description = "A certificate, issued to the holder of an enrollment whose final grade certified: its number, its holder's name, the course, the days it is valid between, whether the holder agreed to be listed in the public registry, and whether it was revoked."
    )
)]
#[non_exhaustive]
pub struct Certificate {
    /// The certificate.
    pub id: CertificateId,
    /// Its number, unique and never issued again.
    pub number: CertificateNumber,
    /// The enrollment that certified.
    pub enrollment: EnrollmentId,
    /// Who holds it, as the application names them: the enrollment's
    /// learner.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub learner: String,
    /// The holder's name, as it is printed.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub holder: String,
    /// The course.
    pub course: CourseId,
    /// The number of the version the enrollment took.
    #[cfg_attr(feature = "utoipa", schema(minimum = 1))]
    pub version: i32,
    /// The title of the course, as that version has it.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub title: String,
    /// The final grade it certified with, with one decimal.
    #[cfg_attr(test, ts(type = "number"))]
    #[cfg_attr(
        feature = "utoipa",
        schema(value_type = f64, minimum = 0, maximum = 100)
    )]
    pub grade: Grade,
    /// The day it was issued.
    #[serde(serialize_with = "day::serialize")]
    #[cfg_attr(test, ts(type = "string"))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub issued_on: Date,
    /// The last day it is valid.
    #[serde(serialize_with = "day::serialize")]
    #[cfg_attr(test, ts(type = "string"))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub expires_on: Date,
    /// When its holder agreed to be listed in the public registry; none
    /// while they do not.
    #[serde(with = "time::serde::rfc3339::option")]
    #[cfg_attr(test, ts(type = "string | null"))]
    pub listed_at: Option<OffsetDateTime>,
    /// When it was revoked; none while it is not.
    #[serde(with = "time::serde::rfc3339::option")]
    #[cfg_attr(test, ts(type = "string | null"))]
    pub revoked_at: Option<OffsetDateTime>,
    /// Why it was revoked; none while it is not.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 1000))]
    pub revocation: Option<String>,
}

impl Certificate {
    /// Whether it is valid on `today`.
    #[must_use]
    pub fn validity(&self, today: Date) -> Validity {
        validity(self.revoked_at.is_some(), self.expires_on, today)
    }

    /// Whether the public registry names its holder: they agreed, and it
    /// is not revoked.
    #[must_use]
    pub fn is_listed(&self) -> bool {
        self.listed_at.is_some() && self.revoked_at.is_none()
    }
}

pub(crate) fn validity(revoked: bool, expires_on: Date, today: Date) -> Validity {
    if revoked {
        Validity::Revoked
    } else if today > expires_on {
        Validity::Expired
    } else {
        Validity::Valid
    }
}

/// A certificate as the public registry lists it: valid, and its holder
/// agreed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationListing,
        description = "A certificate in the public registry, valid and listed by its holder's agreement: its number, its holder's name, the course and the days it is valid between. Never the grade."
    )
)]
#[non_exhaustive]
pub struct Listing {
    /// Its number.
    pub number: CertificateNumber,
    /// The holder's name.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub holder: String,
    /// The title of the course.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub title: String,
    /// The day it was issued.
    #[serde(serialize_with = "day::serialize")]
    #[cfg_attr(test, ts(type = "string"))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub issued_on: Date,
    /// The last day it is valid.
    #[serde(serialize_with = "day::serialize")]
    #[cfg_attr(test, ts(type = "string"))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub expires_on: Date,
}

/// A page of the public registry, and how many it lists in all.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationListed,
        description = "A page of the public registry's certificates, ordered by holder's name, and how many match the search in all."
    )
)]
#[non_exhaustive]
pub struct Listed {
    /// The certificates of the page.
    #[cfg_attr(feature = "utoipa", schema(max_items = 100))]
    pub listings: Vec<Listing>,
    /// How many match the search, on every page.
    #[cfg_attr(test, ts(type = "number"))]
    #[cfg_attr(feature = "utoipa", schema(minimum = 0))]
    pub total: u64,
}

/// A page of certificates, as the application's staff search them, and how
/// many there are in all.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationCertificatePage,
        description = "A page of certificates, whatever their validity and whether their holder agreed to be listed or not, ordered by holder's name, and how many match the search in all."
    )
)]
#[non_exhaustive]
pub struct CertificatePage {
    /// The certificates of the page.
    #[cfg_attr(feature = "utoipa", schema(max_items = 100))]
    pub certificates: Vec<Certificate>,
    /// How many match the search, on every page.
    #[cfg_attr(test, ts(type = "number"))]
    #[cfg_attr(feature = "utoipa", schema(minimum = 0))]
    pub total: u64,
}

/// What the public registry answers for a number: whether it is valid, and
/// its holder's name only when they agreed to be listed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationVerification,
        description = "A certificate as anyone holding its number reads it: whether it is valid, expired or revoked, the course, the days it is valid between, and its holder's name only when they agreed to be listed and it is not revoked. Never the grade."
    )
)]
#[non_exhaustive]
pub struct Verification {
    /// Its number.
    pub number: CertificateNumber,
    /// Whether it is valid on the day it is read.
    pub validity: Validity,
    /// The title of the course.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub title: String,
    /// The day it was issued.
    #[serde(serialize_with = "day::serialize")]
    #[cfg_attr(test, ts(type = "string"))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub issued_on: Date,
    /// The last day it is valid.
    #[serde(serialize_with = "day::serialize")]
    #[cfg_attr(test, ts(type = "string"))]
    #[cfg_attr(feature = "utoipa", schema(value_type = String, format = Date))]
    pub expires_on: Date,
    /// The holder's name, when they agreed to be listed and it is not
    /// revoked; none otherwise.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub holder: Option<String>,
}

/// What a page of certificates asks for — the public registry's
/// ([`registry::listed`](crate::registry::listed)) or the staff's
/// ([`certificates::search`](crate::certificates::search)): a text its
/// holders' names hold, or a number, and which page.
///
/// ```
/// use magic_certifications::Search;
///
/// let search = Search::new("pérez").page(20, 10);
/// assert_eq!((search.offset, search.limit), (20, 10));
/// ```
///
/// It is read from a query as it is, each part optional:
/// `?text=perez&offset=20&limit=10`. Its text holds at most
/// [`LONGEST_SEARCH`](crate::limits::LONGEST_SEARCH) characters, and a
/// page lists from 1 to [`MOST_LISTED`](crate::limits::MOST_LISTED),
/// [`DEFAULT_LISTED`](crate::limits::DEFAULT_LISTED) when it is not said.
///
/// ```
/// use magic_certifications::Search;
///
/// let search: Search = serde_json::from_value(serde_json::json!({"text": "perez"})).unwrap();
/// assert_eq!(search, Search::new("perez"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema, utoipa::IntoParams),
    schema(
        as = CertificationSearch,
        description = "What a page of certificates asks for: a text its holders' names hold, or a number, and which page."
    ),
    into_params(parameter_in = Query)
)]
#[serde(default)]
#[non_exhaustive]
pub struct Search {
    /// What a holder's name holds, each word anywhere in it and in any
    /// order, ignoring case and accents, or a certificate's number; empty
    /// for every certificate.
    #[cfg_attr(feature = "utoipa", schema(max_length = 255), param(max_length = 255))]
    pub text: String,
    /// How many certificates the page skips.
    #[cfg_attr(feature = "utoipa", schema(minimum = 0), param(minimum = 0))]
    pub offset: u32,
    /// How many it lists: from 1 to 100, 20 when it is not said.
    #[cfg_attr(
        feature = "utoipa",
        schema(minimum = 1, maximum = 100),
        param(minimum = 1, maximum = 100)
    )]
    pub limit: u16,
}

impl Default for Search {
    /// The first page of every certificate.
    fn default() -> Self {
        Self::new("")
    }
}

impl Search {
    /// The first page of what `text` finds, of
    /// [`DEFAULT_LISTED`](crate::limits::DEFAULT_LISTED).
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            offset: 0,
            limit: crate::limits::DEFAULT_LISTED,
        }
    }

    /// The page after `offset`, of `limit`.
    #[must_use]
    pub fn page(mut self, offset: u32, limit: u16) -> Self {
        self.offset = offset;
        self.limit = limit;
        self
    }
}

impl Search {
    /// Whether it can be asked.
    ///
    /// # Errors
    ///
    /// At `text` when its text is longer than
    /// [`LONGEST_SEARCH`](crate::limits::LONGEST_SEARCH) characters or holds
    /// U+0000, or at `limit` with [`InvalidCode::OutOfRange`] when it is not
    /// from 1 to [`MOST_LISTED`](crate::limits::MOST_LISTED).
    pub fn check(&self) -> Result<(), Invalid> {
        use crate::limits::{LONGEST_SEARCH, MOST_LISTED};
        crate::check::text("text", &self.text, LONGEST_SEARCH, false)?;
        if !(1..=MOST_LISTED).contains(&self.limit) {
            return Err(Invalid::new(
                "limit",
                InvalidCode::OutOfRange,
                format!("is not from 1 to {MOST_LISTED}"),
            ));
        }
        Ok(())
    }

    /// Each word of its text as a `LIKE` pattern over a folded name, and
    /// its text as a number when it is one.
    pub(crate) fn terms(&self) -> (Vec<String>, Option<String>) {
        let patterns = fold(&self.text)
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
        let number = CertificateNumber::parse(&self.text).ok().map(String::from);
        (patterns, number)
    }
}

/// `text` as a search compares it: lowercase, without accents, its spaces
/// one.
pub(crate) fn fold(text: &str) -> String {
    let bare: String = text
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect();
    bare.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn a_drawn_number_parses_and_its_check_catches_a_typo() {
        let mut seed = 7usize;
        let mut random = |bound: usize| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) % bound
        };
        let form = regex::Regex::new(NUMBER_PATTERN).unwrap();
        for _ in 0..500 {
            let number = CertificateNumber::draw(&mut random);
            assert!(form.is_match(number.as_str()));
            assert_eq!(CertificateNumber::parse(number.as_str()).unwrap(), number);
            let compact: Vec<char> = number.as_str().chars().filter(|c| *c != '-').collect();
            for at in 0..compact.len() {
                for &other in ALPHABET {
                    let other = char::from(other);
                    if other == compact[at] {
                        continue;
                    }
                    let mut typo = compact.clone();
                    typo[at] = other;
                    let typo: String = typo.into_iter().collect();
                    assert!(CertificateNumber::parse(&typo).is_err(), "{typo}");
                }
            }
            for at in 0..compact.len() - 1 {
                if compact[at] == compact[at + 1] {
                    continue;
                }
                let mut swapped = compact.clone();
                swapped.swap(at, at + 1);
                let swapped: String = swapped.into_iter().collect();
                // Luhn mod 32 misses only the swap of 0 and Z (0 and 31).
                if !matches!((compact[at], compact[at + 1]), ('0', 'Z') | ('Z', '0')) {
                    assert!(CertificateNumber::parse(&swapped).is_err(), "{swapped}");
                }
            }
        }
    }

    #[test]
    fn a_number_is_read_as_it_is_typed() {
        let zeros = CertificateNumber::draw(&mut |_| 0);
        for typed in ["000-000-000", "000000000", " ooo-OOO 0o0 ", "O0O-0O0-0O0"] {
            assert_eq!(CertificateNumber::parse(typed).unwrap(), zeros, "{typed}");
        }
        for typed in [
            "",
            "000-000-00",
            "000-000-0000",
            "000-000-00U",
            "000-000-00*",
        ] {
            let refused = CertificateNumber::parse(typed).unwrap_err();
            assert_eq!(
                (refused.part(), refused.code()),
                ("number", InvalidCode::Number),
                "{typed}"
            );
        }
        let ones = CertificateNumber::parse("111-111-11").map(|_| ());
        assert!(ones.is_err());
        let json = serde_json::to_string(&zeros).unwrap();
        assert_eq!(json, "\"000-000-000\"");
        assert_eq!(
            serde_json::from_str::<CertificateNumber>(&json).unwrap(),
            zeros
        );
        assert!(serde_json::from_str::<CertificateNumber>("\"000-000-001\"").is_err());
    }

    #[test]
    fn the_expiry_is_the_months_after_the_day_issued() {
        assert_eq!(
            expiry(date!(2026 - 12 - 15), 36),
            Some(date!(2029 - 12 - 15))
        );
        assert_eq!(
            expiry(date!(2026 - 01 - 31), 1),
            Some(date!(2026 - 02 - 28))
        );
        assert_eq!(
            expiry(date!(2028 - 01 - 31), 1),
            Some(date!(2028 - 02 - 29))
        );
        assert_eq!(
            expiry(date!(2028 - 02 - 29), 12),
            Some(date!(2029 - 02 - 28))
        );
        assert_eq!(
            expiry(date!(2026 - 11 - 30), 2),
            Some(date!(2027 - 01 - 30))
        );
        assert_eq!(
            expiry(date!(2026 - 12 - 31), 120),
            Some(date!(2036 - 12 - 31))
        );
        assert_eq!(expiry(date!(9999 - 06 - 01), 7), None);
    }

    #[test]
    fn a_certificate_is_expired_from_the_day_after_it_expires() {
        let expires_on = date!(2029 - 12 - 15);
        assert_eq!(
            validity(false, expires_on, date!(2026 - 12 - 15)),
            Validity::Valid
        );
        assert_eq!(validity(false, expires_on, expires_on), Validity::Valid);
        assert_eq!(
            validity(false, expires_on, date!(2029 - 12 - 16)),
            Validity::Expired
        );
        assert_eq!(
            validity(true, expires_on, date!(2026 - 12 - 15)),
            Validity::Revoked
        );
        assert_eq!(
            validity(true, expires_on, date!(2030 - 01 - 01)),
            Validity::Revoked
        );
    }

    #[test]
    fn a_search_ignores_case_accents_and_spaces() {
        assert_eq!(fold("  José  ÁLVAREZ Núñez "), "jose alvarez nunez");
        assert_eq!(fold("Ångström Çelik"), "angstrom celik");
        assert_eq!(fold(""), "");
    }
}
