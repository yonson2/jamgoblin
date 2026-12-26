//! The way of a task's work into `main` (blocking git work). `main` never gets a commit that did
//! not pass the check, a change to the game's records, or a change that the director must see
//! first and did not allow.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use jg_domain::common::{ContentHash, RelPath, RunId};
use jg_domain::event::{AskAnswer, AskKind};

use crate::git::{Change, FastForward, Git, Merge, RECORDS, Repo, work_message};
use crate::runs::list;

const MAIN: &str = "main";
/// Files that name other people's code.
const MANIFESTS: &[&str] = &[
    "Cargo.toml",
    "Cargo.lock",
    "package.json",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "requirements.txt",
    "pyproject.toml",
    "uv.lock",
    "Podfile",
    "Podfile.lock",
    "Package.swift",
    "build.gradle",
    "build.gradle.kts",
    "libs.versions.toml",
];
const MEDIA_FOLDERS: &[&str] = &["art-src", "audio-src", "game/assets"];

/// The work of one run.
pub struct Branch<'a> {
    pub repo: &'a Repo,
    pub work: &'a Git,
    pub folder: &'a Path,
    pub root: &'a Path,
    pub name: &'a str,
    pub label: &'a str,
    pub run: &'a RunId,
}

/// A question of the merge. The same content has the same id, so an answer holds until the
/// content changes.
#[derive(Debug, PartialEq, Eq)]
pub struct Ask {
    pub id: String,
    pub kind: AskKind,
    pub summary: String,
    pub paths: Vec<RelPath>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Prepared {
    /// The branch holds this commit of `main`. With no changed file there is nothing to check.
    Ready {
        main: String,
        changed: Vec<RelPath>,
        /// The game's files on the branch.
        tree: String,
    },
    /// The worker must change something first.
    Fix(String),
    Ask(Ask),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Landed {
    Done,
    /// The director committed to `main` during the check.
    Moved,
    /// The director has changes to these files that are not in a commit.
    Blocked(Vec<String>),
}

impl Branch<'_> {
    /// Merges `main` into the branch and looks at every change.
    pub fn prepare(&self, answers: &[(String, AskAnswer)]) -> Result<Prepared> {
        let message = |text: &str| work_message(self.label, text, self.run.as_str());
        self.repo.commit_records("Update the plan")?;
        self.work.checkpoint(&message("Save the work"))?;
        let main = self.repo.main_commit()?;
        if let Merge::Conflict(paths) = self.work.merge_main(&message("Merge main"))? {
            return Ok(Prepared::Fix(format!(
                "The game changed while you worked, in the same places as your work. These files \
                 now hold both versions, between `<<<<<<<` and `>>>>>>>`:\n{}\nMake one version of \
                 each that keeps both changes.",
                bullets(&paths)
            )));
        }
        let mut changes = self.repo.changes(self.name)?;
        let records: Vec<&str> = changes
            .iter()
            .map(|change| change.path.as_str())
            .filter(|path| is_record(path))
            .collect();
        if !records.is_empty() {
            tracing::info!(
                ?records,
                "a run changed the game's records; they are put back"
            );
            self.work.restore(&records, &message("Leave the records"))?;
            changes = self.repo.changes(self.name)?;
        }
        if let Some(problem) = self.problem(&changes)? {
            return Ok(Prepared::Fix(problem));
        }
        for ask in [self.new_code(&changes), self.deleted(&changes)?] {
            let Some(ask) = ask else { continue };
            match answers.iter().rev().find(|(id, _)| *id == ask.id) {
                Some((_, AskAnswer::AllowOnce)) => {}
                Some((_, AskAnswer::Deny)) => {
                    return Ok(Prepared::Fix(format!(
                        "The director already said no to this change, and it is still there:\n{}",
                        list(&ask.paths)
                    )));
                }
                None => return Ok(Prepared::Ask(ask)),
            }
        }
        Ok(Prepared::Ready {
            main,
            changed: changes
                .iter()
                .map(|change| RelPath::new(change.path.as_str()))
                .collect(),
            tree: self.repo.game_tree_on(self.name)?,
        })
    }

    /// Moves `main` to the checked branch.
    pub fn land(&self, main: &str) -> Result<Landed> {
        if self.repo.main_commit()? != main {
            return Ok(Landed::Moved);
        }
        Ok(match self.repo.fast_forward(self.name)? {
            FastForward::Done => Landed::Done,
            FastForward::Blocked(paths) => Landed::Blocked(paths),
        })
    }

    fn problem(&self, changes: &[Change]) -> Result<Option<String>> {
        let marked: Vec<&str> = changes
            .iter()
            .filter(|change| change.mode.is_some() && !change.is_link())
            .map(|change| change.path.as_str())
            .filter(|path| has_conflict_marks(&self.repo.text(self.name, path)))
            .collect();
        if !marked.is_empty() {
            return Ok(Some(format!(
                "These files still hold two versions, between `<<<<<<<` and `>>>>>>>`:\n{}",
                bullets(&marked)
            )));
        }
        let outside: Vec<&str> = changes
            .iter()
            .filter(|change| change.is_link())
            .map(|change| change.path.as_str())
            .filter(|path| leaves(path, &self.repo.text(self.name, path)))
            .collect();
        if !outside.is_empty() {
            return Ok(Some(format!(
                "These links point outside the game's folder. Remove them:\n{}",
                bullets(&outside)
            )));
        }
        // What the studio would show as broken, for example a picture with no sidecar.
        let before = jg_store::load_project(self.root)?.checks;
        let after = jg_store::load_project(self.folder)?.checks;
        let new: Vec<String> = after
            .iter()
            .filter(|check| !is_record(check.file.as_str()) && !before.contains(check))
            .map(ToString::to_string)
            .collect();
        Ok((!new.is_empty()).then(|| format!("These files are not complete:\n{}", bullets(&new))))
    }

    fn new_code(&self, changes: &[Change]) -> Option<Ask> {
        let changes: Vec<&Change> = changes
            .iter()
            .filter(|change| {
                let path = RelPath::new(change.path.as_str());
                MANIFESTS.contains(&path.file_name()) || path.is_in(".github")
            })
            .collect();
        let mut said = Vec::new();
        for change in &changes {
            let path = change.path.as_str();
            if path.ends_with("Cargo.toml") {
                let old = self.repo.text(MAIN, path);
                said.extend(new_packages(&old, &self.repo.text(self.name, path)));
            }
        }
        let summary = if said.is_empty() {
            "The task changes files that decide which outside code the game uses".to_owned()
        } else {
            said.join(". ")
        };
        ask(AskKind::NewDependencies, summary, &changes)
    }

    fn deleted(&self, changes: &[Change]) -> Result<Option<Ask>> {
        let mut deleted = Vec::new();
        for change in changes.iter().filter(|change| change.mode.is_none()) {
            let path = RelPath::new(change.path.as_str());
            if jg_store::is_build_output(&path)
                || self.repo.is_from_template(path.as_str(), &change.blob)?
            {
                continue;
            }
            let media = MEDIA_FOLDERS.iter().any(|folder| path.is_in(folder));
            if media || self.repo.is_from_director(path.as_str())? {
                deleted.push(change);
            }
        }
        let summary = match deleted.len() {
            1 => "The task deletes 1 file".to_owned(),
            count => format!("The task deletes {count} files"),
        };
        Ok(ask(AskKind::DeletedFiles, summary, &deleted))
    }
}

fn ask(kind: AskKind, summary: String, changes: &[&Change]) -> Option<Ask> {
    if changes.is_empty() {
        return None;
    }
    let content: Vec<String> = changes
        .iter()
        .map(|change| format!("{} {}", change.blob, change.path))
        .collect();
    let hash = ContentHash::of(content.join("\n").as_bytes()).to_string();
    Some(Ask {
        id: format!("{}-{}", kind.as_str(), &hash[..12]),
        kind,
        summary,
        paths: changes
            .iter()
            .map(|change| RelPath::new(change.path.as_str()))
            .collect(),
    })
}

fn bullets(items: &[impl AsRef<str>]) -> String {
    let lines: Vec<String> = items.iter().map(|i| format!("- {}", i.as_ref())).collect();
    lines.join("\n")
}

fn is_record(path: &str) -> bool {
    RECORDS
        .iter()
        .any(|record| path == *record || RelPath::new(path).is_in(record))
}

fn has_conflict_marks(text: &str) -> bool {
    let starts = |mark: &str| text.lines().any(|line| line.starts_with(mark));
    starts("<<<<<<< ") && starts(">>>>>>> ")
}

/// Whether a symbolic link at `path` leaves the repository.
fn leaves(path: &str, target: &str) -> bool {
    let target = target.replace('\\', "/");
    if target.starts_with('/') || target.get(1..2) == Some(":") {
        return true;
    }
    let mut depth = path.split('/').count() - 1;
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." if depth == 0 => return true,
            ".." => depth -= 1,
            _ => depth += 1,
        }
    }
    false
}

/// "Adds rand 0.9" for each change to the dependency tables of a `Cargo.toml`.
fn new_packages(old: &str, new: &str) -> Vec<String> {
    let (old, new) = (packages(old), packages(new));
    let mut said = Vec::new();
    for (name, version) in &new {
        match old.get(name) {
            None => said.push(format!("Adds {name} {version}").trim_end().to_owned()),
            Some(before) if before != version => said.push(format!("Changes {name}")),
            Some(_) => {}
        }
    }
    let removed = old.keys().filter(|name| !new.contains_key(*name));
    said.extend(removed.map(|name| format!("Removes {name}")));
    said
}

fn packages(manifest: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    if let Ok(manifest) = manifest.parse::<toml::Table>() {
        collect(&manifest, &mut found);
    }
    found
}

/// Also the tables under `[target.<name>]`.
fn collect(table: &toml::Table, found: &mut BTreeMap<String, String>) {
    for (key, value) in table {
        let Some(inner) = value.as_table() else {
            continue;
        };
        if key.ends_with("dependencies") {
            for (name, spec) in inner {
                let version = spec.as_str().or_else(|| spec.get("version")?.as_str());
                let version = version.map_or_else(|| spec.to_string(), str::to_owned);
                found.insert(name.clone(), version);
            }
        } else if key == "target" {
            for target in inner.values().filter_map(toml::Value::as_table) {
                collect(target, found);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    struct Rig {
        _home: tempfile::TempDir,
        root: PathBuf,
        folder: PathBuf,
        repo: Repo,
        work: Git,
        run: RunId,
    }

    const TASK: &str = "task/0001-r-1";

    /// A new game with a worker on its first task.
    fn rig() -> Rig {
        let home = tempfile::tempdir().unwrap();
        let root = crate::new_game::tests::moss_knight(home.path());
        let folder = home.path().join("work");
        let repo = Repo::open(&root).unwrap();
        let work = repo.work_folder(&folder).unwrap();
        work.start_task(TASK).unwrap();
        Rig {
            _home: home,
            root,
            folder,
            repo,
            work,
            run: "r-1".parse().unwrap(),
        }
    }

    impl Rig {
        fn branch(&self) -> Branch<'_> {
            Branch {
                repo: &self.repo,
                work: &self.work,
                folder: &self.folder,
                root: &self.root,
                name: TASK,
                label: "Code 0001",
                run: &self.run,
            }
        }

        fn write(&self, path: &str, text: &str) {
            let path = self.folder.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn prepare(&self, answers: &[(String, AskAnswer)]) -> Prepared {
            self.branch().prepare(answers).unwrap()
        }

        fn ready(&self, changed: &[&str]) -> Prepared {
            Prepared::Ready {
                main: self.repo.main_commit().unwrap(),
                changed: changed.iter().map(|path| RelPath::new(*path)).collect(),
                tree: self.repo.game_tree_on(TASK).unwrap(),
            }
        }

        fn fix(&self) -> String {
            match self.prepare(&[]) {
                Prepared::Fix(text) => text,
                other => panic!("{other:?}"),
            }
        }

        fn ask(&self, answers: &[(String, AskAnswer)]) -> Ask {
            match self.prepare(answers) {
                Prepared::Ask(ask) => ask,
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn work_lands_and_the_records_stay_the_services() {
        let rig = rig();
        assert_eq!(rig.prepare(&[]), rig.ready(&[]));
        rig.write("game/src/new.rs", "// new\n");
        rig.write("jamgoblin.toml", "broken");
        rig.write(".jamgoblin/tasks/0009-mine.md", "mine");
        fs::remove_file(rig.folder.join(".jamgoblin/decisions/0001-the-tower.md")).unwrap();
        let ready = rig.prepare(&[]);
        assert_eq!(ready, rig.ready(&["game/src/new.rs"]));
        let changes = rig.repo.changes(TASK).unwrap();
        assert_eq!(changes.len(), 1, "{changes:?}");
        let Prepared::Ready { main, .. } = ready else {
            unreachable!()
        };
        assert_eq!(rig.branch().land("another").unwrap(), Landed::Moved);
        assert_eq!(rig.branch().land(&main).unwrap(), Landed::Done);
        assert!(rig.root.join("game/src/new.rs").is_file());
        assert_eq!(rig.repo.game_run().unwrap().as_deref(), Some("r-1"));
    }

    #[test]
    fn a_conflict_goes_back_to_the_worker() {
        let rig = rig();
        rig.write("game/README.md", "the task\n");
        fs::write(rig.root.join("game/README.md"), "the director\n").unwrap();
        rig.repo.main().checkpoint("my edit").unwrap();
        assert!(rig.fix().contains("- game/README.md"));
        // The worker did nothing: the marks are still there.
        assert!(rig.fix().contains("still hold two versions"));
        rig.write("game/README.md", "both\n");
        assert_eq!(rig.prepare(&[]), rig.ready(&["game/README.md"]));
    }

    #[test]
    fn files_that_would_break_the_game_go_back() {
        let rig = rig();
        rig.write("art-src/hero.png", "png");
        let text = rig.fix();
        assert!(text.contains("art-src/hero.png: has no sidecar"), "{text}");
        fs::remove_file(rig.folder.join("art-src/hero.png")).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc/hosts", rig.folder.join("game/hosts")).unwrap();
            assert!(rig.fix().contains("- game/hosts"));
        }
        assert!(leaves("game/a", "../../b"));
        assert!(leaves("a", r"C:\b"));
        assert!(!leaves("game/a", "../b/./c"));
    }

    #[test]
    fn new_dependencies_ask_once_for_each_content() {
        let rig = rig();
        let manifest = rig.folder.join("game/Cargo.toml");
        let text = fs::read_to_string(&manifest).unwrap();
        let with = |line: &str| text.replacen("[dependencies]\n", line, 1);
        fs::write(&manifest, with("[dependencies]\nrand = \"0.9\"\n")).unwrap();
        let ask = rig.ask(&[]);
        assert_eq!(ask.kind, AskKind::NewDependencies);
        assert_eq!(ask.summary, "Adds rand 0.9");
        assert_eq!(ask.paths, [RelPath::new("game/Cargo.toml")]);

        let allowed = [(ask.id.clone(), AskAnswer::AllowOnce)];
        assert!(matches!(rig.prepare(&allowed), Prepared::Ready { .. }));
        let denied = [(ask.id.clone(), AskAnswer::Deny)];
        assert!(matches!(rig.prepare(&denied), Prepared::Fix(text) if text.contains("said no")));
        fs::write(&manifest, with("[dependencies]\nrand = \"0.10\"\n")).unwrap();
        assert_ne!(rig.ask(&allowed).id, ask.id);
        let old = "[dependencies]\na = \"1\"\nb = { version = \"1\" }\n";
        let new = "[dependencies]\na = \"2\"\n[target.x.dependencies]\nc = \"3\"\n";
        assert_eq!(
            new_packages(old, new),
            ["Changes a", "Adds c 3", "Removes b"]
        );
    }

    #[test]
    fn deleted_files_ask_when_they_are_not_the_templates() {
        let rig = rig();
        // The director's own file, and a picture that an earlier task made.
        fs::write(rig.root.join("notes.txt"), "mine\n").unwrap();
        rig.repo.main().checkpoint("My notes").unwrap();
        let made = work_message("Art 0002", "Draw", "r-0");
        fs::write(rig.root.join("game/assets/made.png"), "png").unwrap();
        fs::write(rig.root.join("game/src/made.rs"), "// made\n").unwrap();
        rig.repo.main().checkpoint(&made).unwrap();
        rig.work.start_task(TASK).unwrap();

        // The demo of the template, and code that a run made, go without a question.
        fs::remove_dir_all(rig.folder.join("game/src/demo")).unwrap();
        fs::remove_file(rig.folder.join("game/src/made.rs")).unwrap();
        assert!(matches!(rig.prepare(&[]), Prepared::Ready { .. }));
        for path in ["notes.txt", "game/assets/made.png"] {
            fs::remove_file(rig.folder.join(path)).unwrap();
        }
        let ask = rig.ask(&[]);
        assert_eq!(ask.kind, AskKind::DeletedFiles);
        assert_eq!(ask.summary, "The task deletes 2 files");
        assert_eq!(
            ask.paths,
            [
                RelPath::new("game/assets/made.png"),
                RelPath::new("notes.txt")
            ]
        );
    }
}
