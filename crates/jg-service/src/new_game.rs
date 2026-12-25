//! A draft is an idea and its card. "Make it" gives a game: the template, the project files and the
//! first commit.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use jg_domain::SCHEMA_VERSION;
use jg_domain::asset::{
    AssetEntry, Commercial, RightsRecord, StampedBy, TEMPLATE_PLAN, write_rights,
};
use jg_domain::card::{GAME_CARD, GameCard, write_card};
use jg_domain::common::{DateTime, RelPath};
use jg_domain::project::{Engine, ProjectConfig, Shape, Target};
use jg_engine_bevy::{BEVY_VERSION, app_id, scaffold};
use time::OffsetDateTime;

use crate::git::{self, Repo};
use crate::tokens;

/// The version in `templates/process/pack.toml`.
const PACK_VERSION: &str = "0.1.0";
/// The talk with the producer.
const CHAT: &str = ".jamgoblin/chat";

/// Makes a draft in a new folder inside `drafts`. Returns the folder.
pub fn draft(drafts: &Path, targets: Vec<Target>) -> Result<PathBuf> {
    let root = drafts.join(&tokens::random()?[..12]);
    fs::create_dir_all(&root)?;
    let config = config("New game", targets, OffsetDateTime::now_utc());
    jg_store::write_config(&root, &config)?;
    Ok(root)
}

/// Makes the game in a new folder inside `parent`, with the talk of its draft. Returns the folder.
pub fn create(
    parent: &Path,
    card: &GameCard,
    targets: Vec<Target>,
    draft: Option<&Path>,
) -> Result<PathBuf> {
    if !parent.is_absolute() {
        bail!("{} is not a folder", parent.display());
    }
    fs::create_dir_all(parent).with_context(|| format!("cannot make {}", parent.display()))?;
    let root = parent.join(slug(&card.name));
    fs::create_dir(&root).map_err(|error| match error.kind() {
        std::io::ErrorKind::AlreadyExists => {
            anyhow::anyhow!("{} already exists", root.display())
        }
        _ => anyhow::Error::new(error).context(format!("cannot make {}", root.display())),
    })?;
    // The folder is new, so a failure leaves nothing of the director's to lose.
    if let Err(error) = fill(&root, card, targets, draft) {
        let _ = fs::remove_dir_all(&root);
        return Err(error);
    }
    Ok(root)
}

fn config(title: &str, targets: Vec<Target>, now: DateTime) -> ProjectConfig {
    ProjectConfig {
        schema_version: SCHEMA_VERSION,
        process_pack_version: PACK_VERSION.to_owned(),
        engine: Engine::Bevy,
        engine_version: BEVY_VERSION.to_owned(),
        shape: Shape::of(&targets),
        targets,
        title: title.to_owned(),
        created: now.date(),
        artwork: None,
    }
}

fn fill(root: &Path, card: &GameCard, targets: Vec<Target>, draft: Option<&Path>) -> Result<()> {
    let title = &card.name;
    let now = OffsetDateTime::now_utc();
    let config = config(title, targets, now);
    scaffold(root, title, &app_id(title), config.shape == Shape::Wide)?;
    jg_store::write_config(root, &config)?;
    jg_store::write_file(root, &RelPath::new(GAME_CARD), &write_card(card))?;
    if let Some(talk) = draft.map(|draft| draft.join(CHAT))
        && talk.is_dir()
    {
        fs::create_dir_all(root.join(CHAT))?;
        for day in fs::read_dir(talk)? {
            let day = day?;
            fs::copy(day.path(), root.join(CHAT).join(day.file_name()))?;
        }
    }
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
pub mod tests {
    use jg_domain::asset::Badge;
    use jg_domain::common::DecisionId;
    use jg_domain::decision::{Decision, DecisionKind, write_decision};

    use super::*;

    pub fn card(name: &str) -> GameCard {
        GameCard {
            name: name.to_owned(),
            you_are: "A knight made of moss".to_owned(),
            you_do: "Tap to jump".to_owned(),
            you_win: "You reach the top of the tower".to_owned(),
            it_feels: "Calm and green".to_owned(),
            you_play_it: "Upright, with one finger".to_owned(),
            colours: Vec::new(),
        }
    }

    /// Moss Knight, with decision 0001 open.
    pub fn moss_knight(parent: &Path) -> PathBuf {
        let root = create(parent, &card("Moss Knight"), vec![Target::Web], None).unwrap();
        let decision = write_decision(&Decision {
            id: DecisionId(1),
            title: "The tower".to_owned(),
            kind: DecisionKind::Taste,
            options: Vec::new(),
            recommendation: None,
            after: None,
            decided_at: None,
            choice: None,
            body: "## Context\n\nHow high is it?\n".to_owned(),
        });
        let path = RelPath::new(".jamgoblin/decisions/0001-the-tower.md");
        jg_store::write_file(&root, &path, &decision).unwrap();
        Repo::open(&root).unwrap().commit_records("Ask").unwrap();
        root
    }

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
        let draft = draft(&home.path().join("drafts"), vec![Target::Ios]).unwrap();
        let day = Path::new(CHAT).join("2026-12-24.jsonl");
        fs::create_dir_all(draft.join(CHAT)).unwrap();
        fs::write(draft.join(&day), "").unwrap();
        let games = home.path().join("games");
        let create =
            |parent: &Path, name| create(parent, &card(name), vec![Target::Ios], Some(&draft));
        let root = create(&games, "Moss Knight").unwrap();
        assert_eq!(root, games.join("moss-knight"));
        assert!(root.join(day).is_file());
        let snapshot = jg_store::load_project(&root).unwrap();
        assert_eq!(snapshot.checks, []);
        assert_eq!(snapshot.config.ok().unwrap().title, "Moss Knight");
        let written = snapshot.card.unwrap();
        assert_eq!(written.ok(), Some(&card("Moss Knight")));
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

        let error = create(&games, "Moss knight").unwrap_err().to_string();
        assert!(error.contains("already exists"), "{error}");
        assert!(root.join("jamgoblin.toml").is_file());
        assert!(create(Path::new("relative"), "A").is_err());
    }

    #[test]
    fn the_pack_version_matches() {
        let pack = include_str!("../../../templates/process/pack.toml");
        assert!(pack.contains(&format!("\nversion = \"{PACK_VERSION}\"\n")));
    }
}
