use std::collections::BTreeMap;
use std::fmt::{self, Write as _};
use std::str::FromStr;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};
use time::format_description::well_known::Rfc3339;
use time::macros::format_description;

use crate::asset::{RightsRecord, Sidecar};
use crate::check::CheckFailure;
use crate::decision::Decision;
use crate::frontmatter;
use crate::project::ProjectConfig;
use crate::review::Review;
use crate::task::Task;

pub type Date = time::Date;
/// Always UTC, written in RFC 3339 with `Z`.
pub type DateTime = time::OffsetDateTime;

/// An enum stored as one lowercase word in files.
macro_rules! word_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident = $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name { $($variant),+ }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }
        }

        impl std::str::FromStr for $name {
            type Err = String;
            fn from_str(text: &str) -> Result<Self, String> {
                match text {
                    $($text => Ok(Self::$variant),)+
                    _ => Err(format!("\"{text}\" is not one of: {}", [$($text),+].join(", "))),
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = String::deserialize(deserializer)?;
                text.parse().map_err(serde::de::Error::custom)
            }
        }
    };
}

/// Serde through `Display` and `FromStr`, for types written as one string.
macro_rules! string_serde {
    ($name:ty) => {
        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = String::deserialize(deserializer)?;
                text.parse().map_err(serde::de::Error::custom)
            }
        }
    };
}

/// A path relative to the project root. It always uses `/`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RelPath(String);

impl RelPath {
    pub fn new(path: impl Into<String>) -> Self {
        Self(path.into().replace('\\', "/"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn file_name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or(&self.0)
    }

    pub fn extension(&self) -> Option<&str> {
        self.file_name().rsplit_once('.').map(|(_, ext)| ext)
    }

    /// True when the path is inside the folder `dir` (written without a final `/`).
    pub fn is_in(&self, dir: &str) -> bool {
        self.0
            .strip_prefix(dir)
            .is_some_and(|rest| rest.starts_with('/'))
    }
}

impl fmt::Display for RelPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

macro_rules! number_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub u32);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{:04}", self.0)
            }
        }

        impl FromStr for $name {
            type Err = String;
            fn from_str(text: &str) -> Result<Self, String> {
                if text.len() >= 4 && text.bytes().all(|b| b.is_ascii_digit()) {
                    text.parse().map(Self).map_err(|_| format!("\"{text}\" is too large"))
                } else {
                    Err(format!("\"{text}\" is not a number with 4 digits, like \"0005\""))
                }
            }
        }

        string_serde!($name);
    };
}

number_id!(
    /// A task number, written with 4 digits.
    TaskId
);
number_id!(
    /// A decision number, written with 4 digits. Decisions have their own sequence.
    DecisionId
);

/// A reference to a task or a decision, written `"task:0005"` or `"decision:0003"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ItemRef {
    Task(TaskId),
    Decision(DecisionId),
}

impl fmt::Display for ItemRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Task(id) => write!(f, "task:{id}"),
            Self::Decision(id) => write!(f, "decision:{id}"),
        }
    }
}

impl FromStr for ItemRef {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        match text.split_once(':') {
            Some(("task", id)) => id.parse().map(Self::Task),
            Some(("decision", id)) => id.parse().map(Self::Decision),
            _ => Err(format!(
                "\"{text}\" is not \"task:NNNN\" or \"decision:NNNN\""
            )),
        }
    }
}

string_serde!(ItemRef);

/// Letters, digits and `-`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RunId(String);

impl RunId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RunId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for RunId {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        if !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            Ok(Self(text.to_owned()))
        } else {
            Err(format!(
                "\"{text}\" is not a run id (letters, digits and \"-\")"
            ))
        }
    }
}

string_serde!(RunId);

/// The full SHA-256 hash of a file's bytes, as lowercase hex.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ContentHash(String);

impl ContentHash {
    pub fn of(bytes: &[u8]) -> Self {
        Self(hex(&Sha256::digest(bytes)))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The first 16 hex characters of the SHA-256 hash of the canonical project path.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProjectId(String);

impl ProjectId {
    pub fn from_canonical_path(path: &str) -> Self {
        let mut text = hex(&Sha256::digest(path.as_bytes()));
        text.truncate(16);
        Self(text)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

const COST_DECIMALS: usize = 9;

/// A decimal number of US dollars, stored as text (for example `"0.053"`), so it round-trips exactly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cost(String);

impl Cost {
    fn nanos(&self) -> u128 {
        let (whole, frac) = self.0.split_once('.').unwrap_or((&self.0, ""));
        let whole: u128 = whole.parse().unwrap_or(0);
        let frac: u128 = format!("{frac:0<COST_DECIMALS$}").parse().unwrap_or(0);
        whole * 10u128.pow(9) + frac
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The exact sum of two costs.
    #[must_use]
    pub fn add(&self, other: &Self) -> Self {
        let total = self.nanos() + other.nanos();
        let scale = 10u128.pow(9);
        let frac = format!("{:09}", total % scale);
        let frac = frac.trim_end_matches('0');
        if frac.is_empty() {
            Self((total / scale).to_string())
        } else {
            Self(format!("{}.{frac}", total / scale))
        }
    }
}

impl fmt::Display for Cost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for Cost {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        let (whole, frac) = text.split_once('.').unwrap_or((text, ""));
        let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
        let valid = !whole.is_empty()
            && whole.len() <= 12
            && digits(whole)
            && digits(frac)
            && frac.len() <= COST_DECIMALS
            && (text.contains('.') != frac.is_empty());
        if valid {
            Ok(Self(text.to_owned()))
        } else {
            Err(format!(
                "\"{text}\" is not a cost in dollars, like \"0.053\""
            ))
        }
    }
}

string_serde!(Cost);

/// One file and its parse result. A broken file is kept and shown as broken.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry<T> {
    pub path: RelPath,
    pub parsed: Result<T, CheckFailure>,
}

impl<T> Entry<T> {
    pub fn ok(&self) -> Option<&T> {
        self.parsed.as_ref().ok()
    }
}

/// Every parsed file of a project, and every media file with its hash. Every list is sorted by path.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectData {
    pub config: Entry<ProjectConfig>,
    pub tasks: Vec<Entry<Task>>,
    pub decisions: Vec<Entry<Decision>>,
    pub reviews: Vec<Entry<Review>>,
    pub sidecars: Vec<Entry<Sidecar>>,
    pub rights: Vec<Entry<RightsRecord>>,
    pub files: BTreeMap<RelPath, ContentHash>,
}

pub const MEDIA_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "svg", "gif", "ogg", "wav", "mp3", "flac", "glb", "gltf", "fbx",
    "blend", "ttf", "otf", "mp4", "webm",
];

pub fn is_media(path: &RelPath) -> bool {
    path.extension()
        .is_some_and(|ext| MEDIA_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
}

/// Writes a date like `2026-12-16`.
pub fn format_date(date: Date) -> String {
    date.format(format_description!("[year]-[month]-[day]"))
        .unwrap_or_default()
}

pub(crate) fn format_datetime(at: DateTime) -> String {
    at.format(&Rfc3339).unwrap_or_default()
}

/// Parses a date written like `2026-12-16`.
pub fn parse_date(text: &str) -> Option<Date> {
    Date::parse(text, format_description!("[year]-[month]-[day]")).ok()
}

pub(crate) fn date_from_toml(value: &toml::value::Datetime) -> Result<Date, String> {
    let text = value.to_string();
    parse_date(&text).ok_or_else(|| format!("{text} is not a date like 2026-12-16"))
}

pub(crate) fn datetime_from_toml(value: &toml::value::Datetime) -> Result<DateTime, String> {
    let text = value.to_string();
    DateTime::parse(&text, &Rfc3339)
        .map_err(|_| format!("{text} is not a UTC time like 2026-12-16T10:42:07Z"))
}

/// Writes TOML `key = value` lines in the canonical layout.
#[derive(Default)]
pub(crate) struct TomlWriter(String);

impl TomlWriter {
    pub fn raw(&mut self, key: &str, value: impl fmt::Display) -> &mut Self {
        let _ = writeln!(self.0, "{key} = {value}");
        self
    }

    pub fn str(&mut self, key: &str, value: &str) -> &mut Self {
        self.raw(key, quote(value))
    }

    pub fn opt_str(&mut self, key: &str, value: Option<&str>) -> &mut Self {
        if let Some(value) = value {
            self.str(key, value);
        }
        self
    }

    /// An inline list of strings. An empty list is left out.
    pub fn list<T: fmt::Display>(&mut self, key: &str, items: &[T]) -> &mut Self {
        if !items.is_empty() {
            let items: Vec<String> = items.iter().map(|item| quote(&item.to_string())).collect();
            self.raw(key, format!("[{}]", items.join(", ")));
        }
        self
    }

    pub fn line(&mut self, text: &str) -> &mut Self {
        self.0.push_str(text);
        self.0.push('\n');
        self
    }

    pub fn finish(&mut self) -> String {
        std::mem::take(&mut self.0)
    }
}

/// A TOML basic string.
pub(crate) fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Parses TOML text into `T`. `first_line` is the file line of the first line of `text`.
pub(crate) fn parse_toml<T: DeserializeOwned>(
    path: &RelPath,
    text: &str,
    first_line: u32,
) -> Result<T, CheckFailure> {
    toml::from_str(text).map_err(|error| {
        let line = error.span().map(|span| {
            let before = text.get(..span.start).unwrap_or(text);
            first_line + u32::try_from(before.matches('\n').count()).unwrap_or(0)
        });
        CheckFailure::new(path, line, error.message().trim_end().to_owned())
    })
}

/// Parses a Markdown file with a TOML header. Returns the header struct and the body.
pub(crate) fn parse_markdown<T: DeserializeOwned>(
    path: &RelPath,
    text: &str,
) -> Result<(T, String), CheckFailure> {
    let (header, body) = frontmatter::split(text)
        .map_err(|error| CheckFailure::new(path, Some(error.line()), error.to_string()))?;
    let header = parse_toml(path, header, 2)?;
    Ok((header, body.to_owned()))
}

pub(crate) fn field_error(path: &RelPath, field: &str, problem: impl fmt::Display) -> CheckFailure {
    CheckFailure::new(path, None, format!("{field}: {problem}"))
}
