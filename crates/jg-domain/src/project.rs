//! `jamgoblin.toml`.

use serde::{Deserialize, Serialize};

use crate::SCHEMA_VERSION;
use crate::check::CheckFailure;
use crate::common::{
    Date, RelPath, TomlWriter, date_from_toml, field_error, format_date, parse_toml,
};

pub const CONFIG: &str = "jamgoblin.toml";

word_enum!(Engine { Bevy = "bevy" });

word_enum!(Target {
    Windows = "windows",
    Macos = "macos",
    Linux = "linux",
    Web = "web",
    Ios = "ios",
    Android = "android",
});

word_enum!(
    /// The screen that a game is made for: upright for one finger or the mouse, or wide for keys
    /// and the mouse.
    Shape {
        Upright = "upright",
        Wide = "wide",
    }
);

impl Shape {
    /// A game for a computer and not for a phone is wide. A game only for the browser is upright,
    /// because people open it on their phones too.
    pub fn of(targets: &[Target]) -> Self {
        let any = |of: &[Target]| targets.iter().any(|target| of.contains(target));
        if any(&[Target::Macos, Target::Windows, Target::Linux])
            && !any(&[Target::Ios, Target::Android])
        {
            Self::Wide
        } else {
            Self::Upright
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectConfig {
    pub schema_version: u32,
    pub engine: Engine,
    pub engine_version: String,
    pub targets: Vec<Target>,
    /// It never changes in a made game.
    pub shape: Shape,
    pub title: String,
    pub created: Date,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    schema_version: u32,
    engine: Engine,
    engine_version: String,
    #[serde(default)]
    targets: Vec<Target>,
    shape: Option<Shape>,
    title: String,
    created: toml::value::Datetime,
}

/// The format version of a project.
pub fn schema(text: &str) -> Option<u32> {
    let table: toml::Table = text.parse().ok()?;
    u32::try_from(table.get("schema_version")?.as_integer()?).ok()
}

/// The schema version a project needs, when it is newer than this build can read.
pub fn needed_schema(text: &str) -> Option<u32> {
    schema(text).filter(|version| *version > SCHEMA_VERSION)
}

pub fn parse_project_config(path: &RelPath, text: &str) -> Result<ProjectConfig, CheckFailure> {
    if let Some(needed) = needed_schema(text) {
        return Err(CheckFailure::new(
            path,
            None,
            format!(
                "this project needs schema version {needed}, and this Jam Goblin reads up to {SCHEMA_VERSION}"
            ),
        ));
    }
    if text
        .parse::<toml::Table>()
        .is_ok_and(|table| table.get("engine").and_then(toml::Value::as_str) == Some("godot"))
    {
        return Err(CheckFailure::new(
            path,
            None,
            "this game was made for Godot, which Jam Goblin no longer supports",
        ));
    }
    let raw: RawConfig = parse_toml(path, text, 1)?;
    Ok(ProjectConfig {
        schema_version: raw.schema_version,
        engine: raw.engine,
        engine_version: raw.engine_version,
        targets: raw.targets,
        shape: raw.shape.unwrap_or(Shape::Upright),
        title: raw.title,
        created: date_from_toml(&raw.created).map_err(|e| field_error(path, "created", e))?,
    })
}

pub fn write_project_config(config: &ProjectConfig) -> String {
    TomlWriter::default()
        .raw("schema_version", config.schema_version)
        .str("engine", config.engine.as_str())
        .str("engine_version", &config.engine_version)
        .list("targets", &config.targets)
        .opt_str(
            "shape",
            (config.shape == Shape::Wide).then_some(config.shape.as_str()),
        )
        .str("title", &config.title)
        .raw("created", format_date(config.created))
        .finish()
}
