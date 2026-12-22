//! Provenance (sidecars) and usage rights (rights records, badges, export blockers).

use serde::{Deserialize, Serialize};

use crate::check::CheckFailure;
use crate::common::{
    ContentHash, Cost, DateTime, Entry, ProjectData, RelPath, TaskId, TomlWriter,
    datetime_from_toml, field_error, format_datetime, parse_toml,
};

/// Provenance only: `<media file name>.json`, next to a file in `art-src/` or `audio-src/`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sidecar {
    pub provider: String,
    pub model: String,
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<Cost>,
    #[serde(with = "time::serde::rfc3339")]
    pub created: DateTime,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<TaskId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<RelPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<ContentHash>,
}

pub fn parse_sidecar(path: &RelPath, text: &str) -> Result<Sidecar, CheckFailure> {
    serde_json::from_str(text).map_err(|error| {
        let line = u32::try_from(error.line()).ok().filter(|&line| line > 0);
        CheckFailure::new(path, line, format!("the sidecar is not valid: {error}"))
    })
}

pub fn write_sidecar(sidecar: &Sidecar) -> String {
    let mut text = serde_json::to_string_pretty(sidecar).unwrap_or_default();
    text.push('\n');
    text
}

/// The sidecar path of a media file.
pub fn sidecar_path(media: &RelPath) -> RelPath {
    RelPath::new(format!("{media}.json"))
}

word_enum!(Commercial {
    Yes = "yes",
    No = "no",
    Unknown = "unknown",
});

word_enum!(StampedBy {
    Service = "service",
    Director = "director",
});

/// One usage-rights record: `.jamgoblin/rights/<content_hash>.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RightsRecord {
    pub path: RelPath,
    pub content_hash: ContentHash,
    pub sources: Vec<RelPath>,
    pub plan: String,
    pub commercial: Commercial,
    pub evidence: String,
    pub terms_url: Option<String>,
    pub stamped_by: StampedBy,
    #[serde(with = "time::serde::rfc3339")]
    pub stamped_at: DateTime,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRights {
    path: RelPath,
    content_hash: ContentHash,
    #[serde(default)]
    sources: Vec<RelPath>,
    plan: String,
    commercial: Commercial,
    evidence: String,
    terms_url: Option<String>,
    stamped_by: StampedBy,
    stamped_at: toml::value::Datetime,
}

pub fn parse_rights(path: &RelPath, text: &str) -> Result<RightsRecord, CheckFailure> {
    let raw: RawRights = parse_toml(path, text, 1)?;
    Ok(RightsRecord {
        path: raw.path,
        content_hash: raw.content_hash,
        sources: raw.sources,
        plan: raw.plan,
        commercial: raw.commercial,
        evidence: raw.evidence,
        terms_url: raw.terms_url,
        stamped_by: raw.stamped_by,
        stamped_at: datetime_from_toml(&raw.stamped_at)
            .map_err(|e| field_error(path, "stamped_at", e))?,
    })
}

pub fn write_rights(record: &RightsRecord) -> String {
    TomlWriter::default()
        .str("path", record.path.as_str())
        .str("content_hash", record.content_hash.as_str())
        .list("sources", &record.sources)
        .str("plan", &record.plan)
        .str("commercial", record.commercial.as_str())
        .str("evidence", &record.evidence)
        .opt_str("terms_url", record.terms_url.as_deref())
        .str("stamped_by", record.stamped_by.as_str())
        .raw("stamped_at", format_datetime(record.stamped_at))
        .finish()
}

/// The plan in the usage-rights record of a file that a new game gets from the template.
pub const TEMPLATE_PLAN: &str = "Jam Goblin template";

/// Worst last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Badge {
    Sellable,
    Unknown,
    Placeholder,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlockerReason {
    NoRecord,
    StaleRecord,
    NotCommercial,
    RightsUnknown,
    SourceBlocked(RelPath),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssetEntry {
    pub media: RelPath,
    pub content_hash: ContentHash,
    pub sidecar: Option<Entry<Sidecar>>,
    pub rights: Option<Entry<RightsRecord>>,
    pub badge: Badge,
    pub reason: Option<BlockerReason>,
}

impl AssetEntry {
    /// The file is still the template's demo file: a known placeholder, not for sale.
    pub fn is_demo(&self) -> bool {
        self.reason == Some(BlockerReason::NotCommercial)
            && self
                .rights
                .as_ref()
                .and_then(Entry::ok)
                .is_some_and(|record| record.plan == TEMPLATE_PLAN)
    }
}

fn records_of<'a>(
    media: &'a RelPath,
    data: &'a ProjectData,
) -> impl Iterator<Item = &'a RightsRecord> {
    data.rights
        .iter()
        .filter_map(Entry::ok)
        .filter(move |record| record.path == *media)
}

/// The record of a file: the one with its path, preferring the one with its current hash.
fn record_entry<'a>(
    media: &RelPath,
    hash: &ContentHash,
    data: &'a ProjectData,
) -> Option<&'a Entry<RightsRecord>> {
    let of_media = |entry: &&Entry<RightsRecord>| entry.ok().is_some_and(|r| r.path == *media);
    data.rights
        .iter()
        .filter(of_media)
        .find(|entry| entry.ok().is_some_and(|r| r.content_hash == *hash))
        .or_else(|| data.rights.iter().find(of_media))
}

fn own_badge(
    media: &RelPath,
    hash: &ContentHash,
    data: &ProjectData,
) -> (Badge, Option<BlockerReason>) {
    let mut records = records_of(media, data).peekable();
    if records.peek().is_none() {
        return (Badge::Unknown, Some(BlockerReason::NoRecord));
    }
    match records.find(|record| record.content_hash == *hash) {
        None => (Badge::Unknown, Some(BlockerReason::StaleRecord)),
        Some(record) => match record.commercial {
            Commercial::Yes => (Badge::Sellable, None),
            Commercial::No => (Badge::Placeholder, Some(BlockerReason::NotCommercial)),
            Commercial::Unknown => (Badge::Unknown, Some(BlockerReason::RightsUnknown)),
        },
    }
}

/// The worst badge of the file's own record and its sources' records. Sources are followed one level.
pub fn badge(
    media: &RelPath,
    hash: &ContentHash,
    data: &ProjectData,
) -> (Badge, Option<BlockerReason>) {
    let (mut badge, mut reason) = own_badge(media, hash, data);
    let current = records_of(media, data).find(|record| record.content_hash == *hash);
    for source in current.map_or_default(|record| record.sources.as_slice()) {
        let source_badge = data
            .files
            .get(source)
            .map_or(Badge::Unknown, |source_hash| {
                own_badge(source, source_hash, data).0
            });
        if source_badge > badge {
            badge = source_badge;
            reason = Some(BlockerReason::SourceBlocked(source.clone()));
        }
    }
    (badge, reason)
}

/// One entry for every media file, in path order.
pub fn assets(data: &ProjectData) -> Vec<AssetEntry> {
    data.files
        .iter()
        .map(|(media, hash)| {
            let sidecar_path = sidecar_path(media);
            let (badge, reason) = badge(media, hash, data);
            AssetEntry {
                media: media.clone(),
                content_hash: hash.clone(),
                sidecar: data
                    .sidecars
                    .iter()
                    .find(|entry| entry.path == sidecar_path)
                    .cloned(),
                rights: record_entry(media, hash, data).cloned(),
                badge,
                reason,
            }
        })
        .collect()
}

/// Every media file in `game/` whose badge is not `Sellable`.
/// The asset that `path` names, when it can be the studio artwork: a PNG file in the project.
pub fn artwork_asset<'a>(assets: &'a [AssetEntry], path: &RelPath) -> Option<&'a AssetEntry> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
    {
        return None;
    }
    assets.iter().find(|asset| asset.media == *path)
}

pub fn export_blockers(assets: &[AssetEntry]) -> Vec<&AssetEntry> {
    assets
        .iter()
        .filter(|entry| entry.media.is_in("game") && entry.badge != Badge::Sellable)
        .collect()
}
