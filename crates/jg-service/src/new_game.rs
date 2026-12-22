//! "Make a new game": the template, the project files and the first commit.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use jg_domain::SCHEMA_VERSION;
use jg_domain::asset::{
    AssetEntry, Commercial, RightsRecord, StampedBy, TEMPLATE_PLAN, write_rights,
};
use jg_domain::common::DateTime;
use jg_domain::project::{Engine, ProjectConfig, Target};
use jg_engine_bevy::{BEVY_VERSION, app_id, scaffold};
use time::OffsetDateTime;

use crate::git::{self, Repo};

/// The version in `templates/process/pack.toml`.
const PACK_VERSION: &str = "0.1.0";
const THE_GAME: &str = include_str!("../../../templates/process/starter/0001-the-game.md");

/// Makes the game in a new folder inside `parent`. Returns the folder.
pub fn create(parent: &Path, title: &str) -> Result<PathBuf> {
    let title = title.trim();
    if title.is_empty() {
        bail!("the game needs a title");
    }
    if !parent.is_absolute() || !parent.is_dir() {
        bail!("{} is not a folder", parent.display());
    }
    let root = parent.join(slug(title));
    fs::create_dir(&root).map_err(|error| match error.kind() {
        std::io::ErrorKind::AlreadyExists => {
            anyhow::anyhow!("{} already exists", root.display())
        }
        _ => anyhow::Error::new(error).context(format!("cannot make {}", root.display())),
    })?;
    // The folder is new, so a failure leaves nothing of the director's to lose.
    if let Err(error) = fill(&root, title) {
        let _ = fs::remove_dir_all(&root);
        return Err(error);
    }
    Ok(root)
}

fn fill(root: &Path, title: &str) -> Result<()> {
    scaffold(root, title, &app_id(title))?;
    let now = OffsetDateTime::now_utc();
    let config = ProjectConfig {
        schema_version: SCHEMA_VERSION,
        process_pack_version: PACK_VERSION.to_owned(),
        engine: Engine::Bevy,
        engine_version: BEVY_VERSION.to_owned(),
        targets: vec![Target::Web],
        title: title.to_owned(),
        created: now.date(),
        artwork: None,
    };
    jg_store::write_config(root, &config)?;
    let decisions = root.join(".jamgoblin/decisions");
    fs::create_dir_all(&decisions)?;
    fs::write(decisions.join("0001-the-game.md"), THE_GAME)?;
    let rights = root.join(".jamgoblin/rights");
    fs::create_dir_all(&rights)?;
    for asset in jg_store::load_project(root)?.assets {
        let record = template_rights(&asset, now);
        let name = format!("{}.toml", record.content_hash);
        fs::write(rights.join(name), write_rights(&record))?;
    }
    git::init(root)?;
    Repo::open(root)?
        .first_commit(&format!("Start {title}"))
        .context("cannot make the first commit")
}

/// The usage rights of a file from the template. The font is free to use. The demo's pictures,
/// sounds and app icons only show how a game works: they are not for sale.
fn template_rights(asset: &AssetEntry, now: DateTime) -> RightsRecord {
    let font = asset.media.is_in("game/assets/fonts");
    let (plan, commercial, evidence) = if font {
        (
            "SIL Open Font License 1.1",
            Commercial::Yes,
            "art-src/DepartureMono-OFL.txt",
        )
    } else {
        (
            TEMPLATE_PLAN,
            Commercial::No,
            "A placeholder from the demo game: replace it before you publish",
        )
    };
    RightsRecord {
        path: asset.media.clone(),
        content_hash: asset.content_hash.clone(),
        sources: Vec::new(),
        plan: plan.to_owned(),
        commercial,
        evidence: evidence.to_owned(),
        terms_url: font.then(|| "https://openfontlicense.org".to_owned()),
        stamped_by: StampedBy::Service,
        stamped_at: now,
    }
}

/// A file or folder name: `Moss Knight!` gives `moss-knight`.
pub fn slug(title: &str) -> String {
    let words: Vec<String> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    if words.is_empty() {
        "game".to_owned()
    } else {
        words.join("-")
    }
}

#[cfg(test)]
mod tests {
    use jg_domain::asset::Badge;
    use jg_domain::decision::DecisionStatus;

    use super::*;

    #[test]
    fn folder_names_work_on_every_system() {
        assert_eq!(slug("Moss Knight!"), "moss-knight");
        assert_eq!(slug("../a: b?"), "a-b");
        assert_eq!(slug("ドラゴン"), "ドラゴン");
        assert_eq!(slug("!!!"), "game");
    }

    #[test]
    fn a_new_game_loads_with_no_failed_check() {
        let home = tempfile::tempdir().unwrap();
        let root = create(home.path(), " Moss Knight ").unwrap();
        assert_eq!(root, home.path().join("moss-knight"));
        let snapshot = jg_store::load_project(&root).unwrap();
        assert_eq!(snapshot.checks, []);
        assert_eq!(snapshot.config.ok().unwrap().title, "Moss Knight");
        let question = snapshot.decisions[0].ok().unwrap();
        assert_eq!(question.status(), DecisionStatus::Waiting);
        assert_eq!(question.options.len(), 0);
        assert!(snapshot.assets.len() > 10);
        for asset in &snapshot.assets {
            let expected = if asset.media.extension() == Some("otf") {
                Badge::Sellable
            } else {
                Badge::Placeholder
            };
            assert_eq!(asset.badge, expected, "{}", asset.media);
            assert_eq!(asset.is_demo(), expected == Badge::Placeholder);
        }

        let repo = Repo::open(&root).unwrap();
        assert!(repo.main_commit().is_ok());
        assert_eq!(repo.main().checkpoint("nothing").unwrap(), None);

        let error = create(home.path(), "Moss knight").unwrap_err().to_string();
        assert!(error.contains("already exists"), "{error}");
        assert!(root.join("jamgoblin.toml").is_file());
        assert!(create(home.path(), "  ").is_err());
        assert!(create(Path::new("relative"), "A").is_err());
    }

    #[test]
    fn the_pack_version_matches() {
        let pack = include_str!("../../../templates/process/pack.toml");
        assert!(pack.contains(&format!("\nversion = \"{PACK_VERSION}\"\n")));
    }
}
