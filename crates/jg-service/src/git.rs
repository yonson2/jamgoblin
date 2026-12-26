//! Git for the service. Every command names its git folder and work tree, turns hooks and
//! fsmonitor off, reads no system config, and commits as the director.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context as _, Result, bail};

use crate::toolchain::find_git;

const MAIN: &str = "main";
const RUNS_REF: &str = "refs/heads/jamgoblin/runs";
const RUNS_SOURCES: [&str; 2] = [RUNS_REF, "refs/remotes/origin/jamgoblin/runs"];
/// What the service writes on `main`. The run and chat logs go to their own branch.
pub const RECORDS: [&str; 2] = [".jamgoblin", "jamgoblin.toml"];
const RIGHTS: &str = ".jamgoblin/rights";
const LOG_FOLDERS: [&str; 2] = [".jamgoblin/runs", ".jamgoblin/chat"];
const NO_HOOKS: &str = if cfg!(windows) {
    "core.hooksPath=NUL"
} else {
    "core.hooksPath=/dev/null"
};

/// One git folder and its work tree.
pub struct Git {
    git_dir: PathBuf,
    work_tree: PathBuf,
}

/// The main checkout of a game, with the common git folder of all its worktrees.
pub struct Repo {
    main: Git,
    common: PathBuf,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Merge {
    Merged,
    /// These paths hold both versions, with conflict marks. The next checkpoint ends the merge.
    Conflict(Vec<String>),
}

/// One path that differs between `main` and a task branch.
#[derive(Debug, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    /// The mode in the task branch. `None` when the file is deleted there.
    pub mode: Option<String>,
    /// The content in the task branch, or in `main` when the file is deleted.
    pub blob: String,
}

impl Change {
    pub fn is_link(&self) -> bool {
        self.mode.as_deref() == Some("120000")
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum FastForward {
    Done,
    /// The main checkout has uncommitted changes to these paths, which the task also changed.
    Blocked(Vec<String>),
}

/// Makes a new repository with `main` and the files ref format.
pub fn init(root: &Path) -> Result<()> {
    let mut command = base_command(root);
    command
        .args(["-c", "init.defaultRefFormat=files", "init", "--quiet"])
        .args(["--initial-branch", MAIN])
        .arg(root);
    output(command).map(drop)
}

pub fn task_branch(task: &str, run: &str) -> String {
    format!("task/{task}-{run}")
}

const RUN_LINE: &str = "Run: ";

/// The message of a commit of a run's work. `label` names the department and the task.
pub fn work_message(label: &str, text: &str, run: &str) -> String {
    format!("{label}: {}\n\n{RUN_LINE}{run}", text.trim())
}

/// The run that a commit message names. A commit of the director has none.
fn run_of(message: &str) -> Option<&str> {
    message
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix(RUN_LINE))
}

impl Repo {
    /// Finds the git folder of the main checkout once. Refuses `extensions.worktreeConfig`.
    pub fn open(root: &Path) -> Result<Self> {
        let mut command = base_command(root);
        command.args(["rev-parse", "--path-format=absolute", "--absolute-git-dir"]);
        command.args(["--git-common-dir", "--show-prefix"]);
        let text = output(command)?;
        let mut lines = text.lines().map(PathBuf::from);
        let (Some(git_dir), Some(common)) = (lines.next(), lines.next()) else {
            bail!("git rev-parse gave no git folder for {}", root.display());
        };
        if lines
            .next()
            .is_some_and(|prefix| !prefix.as_os_str().is_empty())
        {
            bail!("{} is inside another git repository", root.display());
        }
        let repo = Self {
            main: Git {
                git_dir,
                work_tree: root.to_path_buf(),
            },
            common,
        };
        if repo.main.config("extensions.worktreeConfig")?.as_deref() == Some("true") {
            bail!("the repository uses extensions.worktreeConfig, which Jam Goblin does not allow");
        }
        Ok(repo)
    }

    #[cfg(test)]
    pub fn main(&self) -> &Git {
        &self.main
    }

    /// A new game's first commit. With no name or email in the director's git settings, the game
    /// gets the name of their computer account, as git itself does.
    pub fn first_commit(&self, message: &str) -> Result<()> {
        let account = ["USER", "USERNAME"]
            .iter()
            .find_map(|name| std::env::var(name).ok())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "director".to_owned());
        for (key, value) in [
            ("user.name", account.clone()),
            ("user.email", format!("{account}@localhost")),
        ] {
            if self.main.config(key)?.is_none() {
                self.main.git(["config", key, &value])?;
            }
        }
        self.main
            .checkpoint(message)?
            .context("the new game has no files")
            .map(drop)
    }

    /// The commit of `main`.
    pub fn main_commit(&self) -> Result<String> {
        self.main.rev(&format!("refs/heads/{MAIN}"))
    }

    /// The files of the game on `main`. Unlike the commit, this stays the same when only tasks and
    /// decisions change.
    pub fn game_tree(&self) -> Result<String> {
        self.game_tree_on(MAIN)
    }

    pub fn game_tree_on(&self, branch: &str) -> Result<String> {
        self.main.rev(&format!("refs/heads/{branch}:game"))
    }

    /// The run that changed the game last, when a run did.
    pub fn game_run(&self) -> Result<Option<String>> {
        let message = self
            .main
            .git(["log", "-1", "--format=%B", MAIN, "--", "game"])?;
        Ok(run_of(&message).map(str::to_owned))
    }

    /// Commits the tasks, decisions and other records that the service wrote. The director's own
    /// changes stay as they are. Does nothing when the main checkout is on another branch.
    pub fn commit_records(&self, message: &str) -> Result<bool> {
        let head = self.main.git(["symbolic-ref", "--quiet", "HEAD"]).ok();
        if head.as_deref().map(str::trim) != Some("refs/heads/main") {
            return Ok(false);
        }
        let with = |args: &[&'static str]| {
            let mut all = args.to_vec();
            all.extend(RECORDS);
            all.extend([":(exclude).jamgoblin/runs", ":(exclude).jamgoblin/chat"]);
            all
        };
        // `git add` refuses to leave out a folder that `.gitignore` already names.
        let mut add = vec!["add", "--all", "--"];
        add.extend(RECORDS);
        self.main.git(add)?;
        let mut unstage = vec!["reset", "--quiet", "--"];
        unstage.extend(LOG_FOLDERS);
        self.main.git(unstage)?;
        let same = ["diff", "--cached", "--quiet", "--no-ext-diff", "--"];
        if self.main.git(with(&same)).is_ok() {
            return Ok(false);
        }
        let mut command = self.main.command();
        command.args(["commit", "--quiet", "--no-verify", "-m", message, "--"]);
        command.args(with(&[]));
        self.main.director(&mut command)?;
        output(command)?;
        Ok(true)
    }

    /// What the task branch changes in `main`. The branch must hold `main`. A moved file is one
    /// change, not a deleted one.
    pub fn changes(&self, branch: &str) -> Result<Vec<Change>> {
        let text = self.main.git([
            "diff",
            "--raw",
            "-z",
            "--find-renames",
            "--no-abbrev",
            "--no-ext-diff",
            "--no-textconv",
            MAIN,
            branch,
        ])?;
        let mut fields = text.split('\0');
        let mut changes = Vec::new();
        // `:<old mode> <new mode> <old blob> <new blob> <status>`, the path, and for a rename or
        // a copy the new path.
        while let Some(head) = fields.next().filter(|head| !head.is_empty()) {
            let parts: Vec<&str> = head.split(' ').collect();
            let (&[_, mode, old, new, status], Some(mut path)) = (parts.as_slice(), fields.next())
            else {
                bail!("git diff gave a line that is not clear: {head}");
            };
            if status.starts_with(['R', 'C']) {
                path = fields.next().context("git diff gave no new path")?;
            }
            let deleted = status == "D";
            changes.push(Change {
                path: path.to_owned(),
                mode: (!deleted).then(|| mode.to_owned()),
                blob: if deleted { old } else { new }.to_owned(),
            });
        }
        Ok(changes)
    }

    /// The text of a file on `main` or a branch. Empty when it does not exist.
    pub fn text(&self, branch: &str, path: &str) -> String {
        let object = format!("{branch}:{path}");
        self.main
            .bytes(["cat-file", "blob", object.as_str()])
            .map_or_default(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Whether `blob` is what the game's first commit has at `path`: the template's own file.
    pub fn is_from_template(&self, path: &str, blob: &str) -> Result<bool> {
        let roots = self.main.git(["rev-list", "--max-parents=0", MAIN])?;
        Ok(roots.lines().any(|root| {
            self.main
                .rev(&format!("{root}:{path}"))
                .is_ok_and(|b| b == blob)
        }))
    }

    /// Whether the director added this file of `main`, and not a run or the template.
    pub fn is_from_director(&self, path: &str) -> Result<bool> {
        let added = ["log", "-1", "--diff-filter=A", "--format=%P%x00%B", MAIN];
        let text = self.main.git(added.into_iter().chain(["--", path]))?;
        Ok(text
            .split_once('\0')
            .is_some_and(|(parents, message)| !parents.is_empty() && run_of(message).is_none()))
    }

    /// The work folder at `path`: made on first use, found again after that.
    /// The git folder comes from the common git folder, never from the work folder's `.git` file.
    pub fn work_folder(&self, path: &Path) -> Result<Git> {
        if let Some(git) = self.find_worktree(path)? {
            return Ok(git);
        }
        self.main.git(["worktree", "prune"])?;
        let mut command = self.main.command();
        command.args(["worktree", "add", "--quiet", "--detach"]);
        command.arg(path).arg(MAIN);
        output(command)?;
        self.find_worktree(path)?
            .context("git worktree add made no worktree record")
    }

    fn find_worktree(&self, path: &Path) -> Result<Option<Git>> {
        let Ok(work_tree) = path.canonicalize() else {
            return Ok(None);
        };
        let records = match fs::read_dir(self.common.join("worktrees")) {
            Ok(records) => records,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        for record in records {
            let git_dir = record?.path();
            let Ok(target) = fs::read_to_string(git_dir.join("gitdir")) else {
                continue;
            };
            let target = Path::new(target.trim());
            if target.parent().and_then(|dir| dir.canonicalize().ok()) == Some(work_tree.clone()) {
                return Ok(Some(Git {
                    git_dir,
                    work_tree: path.to_path_buf(),
                }));
            }
        }
        Ok(None)
    }

    /// The commit that added this file to `main`.
    pub fn added_in(&self, path: &str) -> Result<Option<String>> {
        let added = ["log", "-1", "--diff-filter=A", "--format=%H", MAIN, "--"];
        let commit = self.main.git(added.into_iter().chain([path]))?;
        Ok(Some(commit.trim().to_owned()).filter(|commit| !commit.is_empty()))
    }

    /// Makes a commit on top of `main` with the game's files of `tree`, and with the usage-rights
    /// records of the commit `rights` that `main` does not have. `main` does not move.
    pub fn with_game(&self, tree: &str, rights: Option<&str>, message: &str) -> Result<String> {
        let index = self.common.join("jamgoblin-game.index");
        let _ = fs::remove_file(&index);
        let made = self.write_game_commit(&index, tree, rights, message);
        let _ = fs::remove_file(&index);
        made
    }

    fn write_game_commit(
        &self,
        index: &Path,
        tree: &str,
        rights: Option<&str>,
        message: &str,
    ) -> Result<String> {
        let git = |args: &[&str], input: Option<&str>| {
            let mut command = self.main.command();
            command.env("GIT_INDEX_FILE", index).args(args);
            output_with(command, input)
        };
        let main = self.main_commit()?;
        git(&["read-tree", &main], None)?;
        git(
            &["rm", "-r", "-f", "--cached", "--quiet", "--", "game"],
            None,
        )?;
        git(&["read-tree", "--prefix=game/", tree], None)?;
        if let Some(rights) = rights {
            let records =
                |commit: &str| self.main.git(["ls-tree", "-r", "-z", commit, "--", RIGHTS]);
            let path = |entry: &str| entry.split_once('\t').map(|(_, path)| path.to_owned());
            let here = records(&main)?;
            let here: BTreeSet<String> = here.split('\0').filter_map(path).collect();
            let mut gone = String::new();
            for entry in records(rights)?.split('\0') {
                if path(entry).is_some_and(|path| !here.contains(&path)) {
                    let _ = write!(gone, "{entry}\0");
                }
            }
            git(&["update-index", "-z", "--index-info"], Some(&gone))?;
        }
        let tree = git(&["write-tree"], None)?;
        let mut command = self.main.command();
        command.args(["commit-tree", tree.trim(), "-p", &main, "-m", message]);
        self.main.director(&mut command)?;
        Ok(output(command)?.trim().to_owned())
    }

    /// Moves `main` to a task branch or a commit, which already holds `main`.
    pub fn fast_forward(&self, branch: &str) -> Result<FastForward> {
        let touched = self.main.paths([
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            &format!("{MAIN}...{branch}"),
        ])?;
        let dirty = self.dirty()?;
        let blocked: Vec<String> = touched.intersection(&dirty).cloned().collect();
        if !blocked.is_empty() {
            return Ok(FastForward::Blocked(blocked));
        }
        let head = self.main.git(["symbolic-ref", "--quiet", "HEAD"]).ok();
        if head.as_deref().map(str::trim) == Some("refs/heads/main") {
            self.main.git(["merge", "--quiet", "--ff-only", branch])?;
        } else {
            let old = self.main.rev(MAIN)?;
            let new = self.main.rev(branch)?;
            self.main
                .git(["merge-base", "--is-ancestor", &old, &new])
                .context("the task branch does not hold main")?;
            self.main
                .git(["update-ref", &format!("refs/heads/{MAIN}"), &new, &old])?;
        }
        Ok(FastForward::Done)
    }

    /// Changed, staged and untracked paths in the main checkout.
    fn dirty(&self) -> Result<BTreeSet<String>> {
        let text = self.main.git([
            "status",
            "--porcelain=v1",
            "-z",
            "--no-renames",
            "--untracked-files=all",
        ])?;
        Ok(text
            .split('\0')
            .filter_map(|entry| entry.get(3..))
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
            .collect())
    }

    /// Commits every run and chat log of the main checkout to `jamgoblin/runs`, with no checkout.
    /// Returns false when the branch already holds them.
    pub fn save_runs(&self, message: &str) -> Result<bool> {
        let mut paths = Vec::new();
        for folder in LOG_FOLDERS {
            let Ok(entries) = fs::read_dir(self.main.work_tree.join(folder)) else {
                continue;
            };
            for entry in entries {
                let name = entry?.file_name().to_string_lossy().into_owned();
                if is_log_name(&name) {
                    paths.push(format!("{folder}/{name}"));
                }
            }
        }
        if paths.is_empty() {
            return Ok(false);
        }
        paths.sort();
        let index = self.common.join("jamgoblin-runs.index");
        let _ = fs::remove_file(&index);
        let result = self.write_runs_commit(&index, &paths, message);
        let _ = fs::remove_file(&index);
        result
    }

    fn write_runs_commit(&self, index: &Path, paths: &[String], message: &str) -> Result<bool> {
        let git = |args: &[&str], input: Option<&str>| {
            let mut command = self.main.command();
            command.env("GIT_INDEX_FILE", index).args(args);
            output_with(command, input)
        };
        let parent = self.main.rev(RUNS_REF).ok();
        if let Some(parent) = &parent {
            git(&["read-tree", parent], None)?;
        }
        let mut list = paths.join("\n");
        list.push('\n');
        let hashes = git(
            &["hash-object", "-w", "--no-filters", "--stdin-paths"],
            Some(&list),
        )?;
        let mut info = String::new();
        for (hash, path) in hashes.lines().zip(paths) {
            let _ = write!(info, "100644 {hash}\t{path}\0");
        }
        git(
            &["update-index", "--add", "-z", "--index-info"],
            Some(&info),
        )?;
        let tree = git(&["write-tree"], None)?.trim().to_owned();
        if let Some(parent) = &parent
            && self.main.rev(&format!("{parent}^{{tree}}"))? == tree
        {
            return Ok(false);
        }
        let mut args = vec!["commit-tree", tree.as_str(), "-m", message];
        if let Some(parent) = &parent {
            args.extend(["-p", parent]);
        }
        let mut command = self.main.command();
        command.args(&args);
        self.main.director(&mut command)?;
        let commit = output(command)?.trim().to_owned();
        let old = parent.as_deref().unwrap_or("");
        self.main.git(["update-ref", RUNS_REF, &commit, old])?;
        Ok(true)
    }

    /// Writes the logs of `jamgoblin/runs` (or `origin/jamgoblin/runs`) that the main checkout
    /// does not have. Returns how many files it wrote.
    pub fn restore_runs(&self) -> Result<usize> {
        let Some(source) = RUNS_SOURCES
            .iter()
            .find_map(|source| self.main.rev(source).ok())
        else {
            return Ok(0);
        };
        let mut args = vec!["ls-tree", "-r", "-z", source.as_str(), "--"];
        args.extend(LOG_FOLDERS);
        let listing = self.main.git(args)?;
        let mut written = 0;
        for entry in listing.split('\0').filter(|entry| !entry.is_empty()) {
            let Some((head, path)) = entry.split_once('\t') else {
                continue;
            };
            let mut head = head.split(' ');
            let (Some("100644"), Some("blob"), Some(hash)) =
                (head.next(), head.next(), head.next())
            else {
                continue;
            };
            let Some((folder, name)) = path.rsplit_once('/') else {
                continue;
            };
            if !LOG_FOLDERS.contains(&folder) || !is_log_name(name) {
                continue;
            }
            let file = self.main.work_tree.join(folder).join(name);
            if file.exists() {
                continue;
            }
            let bytes = self.main.bytes(["cat-file", "blob", hash])?;
            fs::create_dir_all(self.main.work_tree.join(folder))?;
            fs::write(&file, bytes)?;
            written += 1;
        }
        Ok(written)
    }
}

impl Git {
    /// Checks out a new task branch from `main` and removes every file git does not track.
    pub fn start_task(&self, branch: &str) -> Result<()> {
        self.git(["checkout", "--quiet", "--force", "-B", branch, MAIN])?;
        self.git(["clean", "-ffdxq"])?;
        Ok(())
    }

    /// Goes on with a task branch. Work that a crash left uncommitted stays.
    pub fn resume_task(&self, branch: &str, message: &str) -> Result<()> {
        if self.rev(&format!("refs/heads/{branch}")).is_err() {
            return self.start_task(branch);
        }
        let head = self.git(["symbolic-ref", "--quiet", "--short", "HEAD"]);
        if head.is_ok_and(|head| head.trim() == branch) {
            return self.checkpoint(message).map(drop);
        }
        self.git(["checkout", "--quiet", "--force", branch])?;
        self.git(["clean", "-ffdxq"])?;
        Ok(())
    }

    /// The commit that is checked out.
    pub fn commit(&self) -> Result<String> {
        self.rev("HEAD")
    }

    /// Goes back to a commit of the same branch. Files that git ignores stay.
    pub fn put_back(&self, commit: &str) -> Result<()> {
        self.git(["reset", "--quiet", "--hard", commit])?;
        self.git(["clean", "-ffdq"])?;
        Ok(())
    }

    /// Commits the work that a crash left on a task branch.
    pub fn save_task(&self) -> Result<()> {
        let head = self.git(["symbolic-ref", "--quiet", "--short", "HEAD"]);
        let head = head.unwrap_or_default();
        let branch = head.trim().strip_prefix("task/");
        if let Some((task, run)) = branch.and_then(|branch| branch.split_once('-')) {
            let label = format!("Task {task}");
            self.checkpoint(&work_message(&label, "Save the work", run))?;
        }
        Ok(())
    }

    /// Gives these paths the content that they have on `main`, and commits that.
    pub fn restore(&self, paths: &[&str], message: &str) -> Result<()> {
        let source = format!("--source={MAIN}");
        let args = ["restore", &source, "--staged", "--worktree", "--"];
        self.git(args.into_iter().chain(paths.iter().copied()))?;
        self.checkpoint(message).map(drop)
    }

    /// Checks out a commit with no branch and removes every file git does not track.
    pub fn checkout(&self, commit: &str) -> Result<()> {
        self.git(["checkout", "--quiet", "--force", "--detach", commit])?;
        self.git(["clean", "-ffdxq"])?;
        Ok(())
    }

    /// Commits every change in the work tree. Returns the commit, or `None` when nothing changed.
    pub fn checkpoint(&self, message: &str) -> Result<Option<String>> {
        self.git(["add", "--all"])?;
        // A merge with conflicts ends with this commit, also when the files are as before it.
        if !self.git_dir.join("MERGE_HEAD").is_file()
            && self
                .git(["diff", "--cached", "--quiet", "--no-ext-diff"])
                .is_ok()
        {
            return Ok(None);
        }
        let mut command = self.command();
        command.args(["commit", "--quiet", "--no-verify", "-m", message]);
        self.director(&mut command)?;
        output(command)?;
        self.rev("HEAD").map(Some)
    }

    /// Merges `main` into the checked-out task branch.
    pub fn merge_main(&self, message: &str) -> Result<Merge> {
        let mut command = self.command();
        command.args([
            "merge",
            "--quiet",
            "--no-ff",
            "--no-edit",
            "-m",
            message,
            MAIN,
        ]);
        self.director(&mut command)?;
        if output(command).is_ok() {
            return Ok(Merge::Merged);
        }
        let conflicts = self.paths(["diff", "--name-only", "-z", "--diff-filter=U"])?;
        if conflicts.is_empty() {
            bail!("git merge failed with no conflicts");
        }
        Ok(Merge::Conflict(conflicts.into_iter().collect()))
    }

    fn command(&self) -> Command {
        let mut command = base_command(&self.work_tree);
        command
            .arg("--git-dir")
            .arg(&self.git_dir)
            .arg("--work-tree")
            .arg(&self.work_tree);
        command
    }

    /// Author and committer: the director, from the game repository's git settings.
    fn director(&self, command: &mut Command) -> Result<()> {
        let name = self.config("user.name")?;
        let email = self.config("user.email")?;
        let (Some(name), Some(email)) = (name, email) else {
            bail!("the game repository has no user.name or user.email");
        };
        for who in ["AUTHOR", "COMMITTER"] {
            command.env(format!("GIT_{who}_NAME"), &name);
            command.env(format!("GIT_{who}_EMAIL"), &email);
        }
        Ok(())
    }

    fn config(&self, key: &str) -> Result<Option<String>> {
        let mut command = self.command();
        command.args(["config", "--get", key]);
        let out = command.output()?;
        match out.status.code() {
            Some(0) => Ok(Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())),
            Some(1) => Ok(None),
            _ => bail!(
                "git config failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        }
    }

    fn rev(&self, name: &str) -> Result<String> {
        Ok(self
            .git(["rev-parse", "--verify", "--quiet", "--end-of-options", name])?
            .trim()
            .to_owned())
    }

    fn paths<'a>(&self, args: impl IntoIterator<Item = &'a str>) -> Result<BTreeSet<String>> {
        Ok(self
            .git(args)?
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
            .collect())
    }

    fn git<'a>(&self, args: impl IntoIterator<Item = &'a str>) -> Result<String> {
        let mut command = self.command();
        command.args(args);
        output(command)
    }

    fn bytes<'a>(&self, args: impl IntoIterator<Item = &'a str>) -> Result<Vec<u8>> {
        let mut command = self.command();
        command.args(args);
        run(command, None)
    }
}

/// `git` with no inherited `GIT_*` variables, no system config, no pager, no prompts, and
/// hooks, fsmonitor and signing off.
fn base_command(dir: &Path) -> Command {
    let mut command = Command::new(find_git().unwrap_or_else(|| "git".into()));
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    command
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_PAGER", "cat")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["-c", NO_HOOKS, "-c", "core.fsmonitor=false"])
        .args(["-c", "commit.gpgSign=false"]);
    command
}

/// A run or chat log file name: `<something>.jsonl`, one path part.
fn is_log_name(name: &str) -> bool {
    name.strip_suffix(".jsonl")
        .is_some_and(|stem| !stem.is_empty() && !stem.starts_with('.'))
        && !name.contains(['/', '\\'])
}

fn output(command: Command) -> Result<String> {
    output_with(command, None)
}

fn output_with(command: Command, input: Option<&str>) -> Result<String> {
    Ok(String::from_utf8(run(command, input)?)?)
}

fn run(mut command: Command, input: Option<&str>) -> Result<Vec<u8>> {
    command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().context("cannot start git")?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        stdin.write_all(input.as_bytes())?;
    }
    let out = child.wait_with_output()?;
    if !out.status.success() {
        let args: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(out.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Rig {
        _home: tempfile::TempDir,
        root: PathBuf,
        worker_path: PathBuf,
        repo: Repo,
    }

    fn rig() -> Rig {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("game");
        fs::create_dir(&root).unwrap();
        init(&root).unwrap();
        let repo = Repo::open(&root).unwrap();
        repo.main
            .git(["config", "user.name", "Dee Rector"])
            .unwrap();
        repo.main
            .git(["config", "user.email", "dee@example.invalid"])
            .unwrap();
        fs::write(root.join("a.txt"), "one\n").unwrap();
        fs::write(root.join("b.txt"), "one\n").unwrap();
        repo.main.checkpoint("start").unwrap().unwrap();
        let worker_path = home.path().join("worktrees/worker");
        Rig {
            _home: home,
            root,
            worker_path,
            repo,
        }
    }

    fn show(git: &Git, what: &str) -> String {
        git.git(["show", "-s", &format!("--format={what}"), "HEAD"])
            .unwrap()
            .trim()
            .to_owned()
    }

    #[test]
    fn new_repository_uses_main_and_files_refs() {
        let rig = rig();
        assert_eq!(
            show(rig.repo.main(), "%an <%ae> %cn"),
            "Dee Rector <dee@example.invalid> Dee Rector"
        );
        let head = rig.repo.main.git(["symbolic-ref", "HEAD"]).unwrap();
        assert_eq!(head.trim(), "refs/heads/main");
        let format = rig.repo.main.config("extensions.refStorage").unwrap();
        assert!(format.is_none_or(|format| format == "files"));
    }

    #[test]
    fn worktree_config_is_refused() {
        let rig = rig();
        rig.repo
            .main
            .git(["config", "extensions.worktreeConfig", "true"])
            .unwrap();
        assert!(Repo::open(&rig.root).is_err());
    }

    #[test]
    fn a_folder_inside_a_repository_is_refused() {
        let rig = rig();
        let inside = rig.root.join("inside");
        fs::create_dir(&inside).unwrap();
        let error = Repo::open(&inside).map(drop).unwrap_err().to_string();
        assert!(error.contains("inside another git repository"), "{error}");
    }

    #[test]
    fn hooks_never_run() {
        let rig = rig();
        let marker = rig.root.join("hook-ran");
        let hooks = rig.root.join("my-hooks");
        fs::create_dir(&hooks).unwrap();
        let script = format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display());
        for dir in [rig.repo.common.join("hooks"), hooks.clone()] {
            for hook in [
                "pre-commit",
                "commit-msg",
                "post-commit",
                "post-checkout",
                "pre-merge-commit",
            ] {
                let path = dir.join(hook);
                fs::write(&path, &script).unwrap();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt as _;
                    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
                }
            }
        }
        rig.repo
            .main
            .git(["config", "core.hooksPath", hooks.to_str().unwrap()])
            .unwrap();
        let worker = rig.repo.work_folder(&rig.worker_path).unwrap();
        worker.start_task("task/0001-r1").unwrap();
        fs::write(rig.worker_path.join("c.txt"), "new\n").unwrap();
        assert!(worker.checkpoint("work").unwrap().is_some());
        assert_eq!(worker.merge_main("merge main").unwrap(), Merge::Merged);
        assert_eq!(
            rig.repo.fast_forward("task/0001-r1").unwrap(),
            FastForward::Done
        );
        assert!(!marker.exists(), "a hook ran");
    }

    #[test]
    fn worker_runs_checkpoint_and_fast_forward() {
        let rig = rig();
        let worker = rig.repo.work_folder(&rig.worker_path).unwrap();
        let again = rig.repo.work_folder(&rig.worker_path).unwrap();
        assert_eq!(worker.git_dir, again.git_dir);
        // An agent can point the worktree's `.git` file anywhere. The service never reads it.
        fs::write(rig.worker_path.join(".git"), "gitdir: /nowhere\n").unwrap();
        let worker = rig.repo.work_folder(&rig.worker_path).unwrap();
        assert_eq!(worker.git_dir, again.git_dir);

        let branch = task_branch("0001", "r1");
        worker.start_task(&branch).unwrap();
        fs::write(rig.worker_path.join("junk.tmp"), "x").unwrap();
        worker.start_task(&branch).unwrap();
        assert!(!rig.worker_path.join("junk.tmp").exists());

        assert_eq!(worker.checkpoint("nothing").unwrap(), None);
        fs::write(rig.worker_path.join("a.txt"), "two\n").unwrap();
        let commit = worker.checkpoint("worker: task 0001").unwrap().unwrap();
        assert_eq!(show(&worker, "%an"), "Dee Rector");

        // The director edits b.txt by hand: no overlap with the task, so main moves.
        fs::write(rig.root.join("b.txt"), "mine\n").unwrap();
        assert_eq!(worker.merge_main("merge main").unwrap(), Merge::Merged);
        assert_eq!(rig.repo.fast_forward(&branch).unwrap(), FastForward::Done);
        assert_eq!(rig.repo.main.rev(MAIN).unwrap(), commit);
        assert_eq!(fs::read_to_string(rig.root.join("a.txt")).unwrap(), "two\n");
        assert_eq!(
            fs::read_to_string(rig.root.join("b.txt")).unwrap(),
            "mine\n"
        );
    }

    #[test]
    fn director_edits_to_task_files_block_the_fast_forward() {
        let rig = rig();
        let worker = rig.repo.work_folder(&rig.worker_path).unwrap();
        worker.start_task("task/0001-r1").unwrap();
        fs::write(rig.worker_path.join("a.txt"), "two\n").unwrap();
        fs::write(rig.worker_path.join("new.txt"), "x\n").unwrap();
        worker.checkpoint("work").unwrap();
        let before = rig.repo.main.rev(MAIN).unwrap();
        fs::write(rig.root.join("a.txt"), "mine\n").unwrap();
        fs::write(rig.root.join("new.txt"), "mine too\n").unwrap();
        assert_eq!(
            rig.repo.fast_forward("task/0001-r1").unwrap(),
            FastForward::Blocked(vec!["a.txt".into(), "new.txt".into()])
        );
        assert_eq!(rig.repo.main.rev(MAIN).unwrap(), before);
    }

    #[test]
    fn main_moves_when_the_director_is_on_another_branch() {
        let rig = rig();
        rig.repo
            .main
            .git(["checkout", "--quiet", "-b", "mine"])
            .unwrap();
        let worker = rig.repo.work_folder(&rig.worker_path).unwrap();
        worker.start_task("task/0001-r1").unwrap();
        fs::write(rig.worker_path.join("a.txt"), "two\n").unwrap();
        let commit = worker.checkpoint("work").unwrap().unwrap();
        assert_eq!(
            rig.repo.fast_forward("task/0001-r1").unwrap(),
            FastForward::Done
        );
        assert_eq!(rig.repo.main.rev(MAIN).unwrap(), commit);
        let head = rig.repo.main.git(["symbolic-ref", "HEAD"]).unwrap();
        assert_eq!(head.trim(), "refs/heads/mine");
        assert_eq!(fs::read_to_string(rig.root.join("a.txt")).unwrap(), "one\n");
    }

    #[test]
    fn a_conflict_stays_in_the_files_until_the_next_checkpoint() {
        let rig = rig();
        let worker = rig.repo.work_folder(&rig.worker_path).unwrap();
        worker.start_task("task/0001-r1").unwrap();
        fs::write(rig.worker_path.join("a.txt"), "task\n").unwrap();
        worker.checkpoint("task").unwrap();
        fs::write(rig.root.join("a.txt"), "main\n").unwrap();
        rig.repo.main.checkpoint("director").unwrap();
        assert_eq!(
            worker.merge_main("merge main").unwrap(),
            Merge::Conflict(vec!["a.txt".into()])
        );
        let both = fs::read_to_string(rig.worker_path.join("a.txt")).unwrap();
        assert!(both.contains("<<<<<<<"), "{both}");
        // The worker keeps its own version: no file changes, and the merge still ends.
        fs::write(rig.worker_path.join("a.txt"), "task\n").unwrap();
        assert!(worker.checkpoint("both").unwrap().is_some());
        assert_eq!(worker.merge_main("merge main").unwrap(), Merge::Merged);
        assert_eq!(
            rig.repo.fast_forward("task/0001-r1").unwrap(),
            FastForward::Done
        );
    }

    #[test]
    fn records_are_committed_without_the_directors_changes() {
        let rig = rig();
        let write = |path: &str, text: &str| {
            let path = rig.root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write("jamgoblin.toml", "a = 1\n");
        write(".jamgoblin/tasks/0001-a.md", "task\n");
        write(".jamgoblin/runs/r.jsonl", "{}\n");
        write("a.txt", "mine\n");
        write("staged.txt", "mine\n");
        rig.repo.main.git(["add", "staged.txt"]).unwrap();
        // As in a new game. git has its own rules for a folder that is ignored and left out.
        write(".git/info/exclude", ".jamgoblin/chat/\n");
        write(".jamgoblin/chat/c.jsonl", "{}\n");
        assert!(rig.repo.commit_records("Update the plan").unwrap());
        assert!(!rig.repo.commit_records("Update the plan").unwrap());
        let files = ["show", "--name-only", "--format=", "HEAD"];
        assert_eq!(
            rig.repo.main.git(files).unwrap(),
            ".jamgoblin/tasks/0001-a.md\njamgoblin.toml\n"
        );
        let status = rig.repo.main.git(["status", "--porcelain"]).unwrap();
        assert_eq!(status, " M a.txt\nA  staged.txt\n?? .jamgoblin/runs/\n");

        fs::remove_file(rig.root.join(".jamgoblin/tasks/0001-a.md")).unwrap();
        assert!(rig.repo.commit_records("Update the plan").unwrap());
        rig.repo
            .main
            .git(["checkout", "--quiet", "-b", "mine"])
            .unwrap();
        write("jamgoblin.toml", "a = 2\n");
        assert!(!rig.repo.commit_records("Update the plan").unwrap());
    }

    #[test]
    fn changes_know_who_made_a_file() {
        let rig = rig();
        let long = "a line that git can find again\n".repeat(5);
        fs::create_dir(rig.root.join("game")).unwrap();
        fs::write(rig.root.join("game/mine.txt"), "mine\n").unwrap();
        fs::write(rig.root.join("long.txt"), &long).unwrap();
        rig.repo.main.checkpoint("My own file").unwrap();
        assert_eq!(rig.repo.game_run().unwrap(), None);
        let tree = rig.repo.game_tree().unwrap();

        let worker = rig.repo.work_folder(&rig.worker_path).unwrap();
        let file = |path: &str| rig.worker_path.join(path);
        worker.start_task("task/0001-r1").unwrap();
        fs::write(file("game/run.txt"), "run\n").unwrap();
        let message = work_message("Code 0001", " Add it ", "r1");
        worker.checkpoint(&message).unwrap();
        rig.repo.fast_forward("task/0001-r1").unwrap();
        assert_eq!(rig.repo.game_run().unwrap().as_deref(), Some("r1"));
        assert_ne!(rig.repo.game_tree().unwrap(), tree);

        worker.start_task("task/0002-r2").unwrap();
        for path in ["a.txt", "game/mine.txt", "game/run.txt"] {
            fs::remove_file(file(path)).unwrap();
        }
        fs::rename(file("long.txt"), file("moved.txt")).unwrap();
        fs::write(file("b.txt"), "two\n").unwrap();
        worker.checkpoint("work").unwrap();
        let changes = rig.repo.changes("task/0002-r2").unwrap();
        let seen: Vec<_> = changes
            .iter()
            .map(|change| (change.path.as_str(), change.mode.is_some()))
            .collect();
        assert_eq!(
            seen,
            [
                ("a.txt", false),
                ("b.txt", true),
                ("game/mine.txt", false),
                ("game/run.txt", false),
                ("moved.txt", true)
            ]
        );
        let template = |index: usize| {
            let change: &Change = &changes[index];
            rig.repo.is_from_template(&change.path, &change.blob)
        };
        assert!(template(0).unwrap());
        assert!(!template(2).unwrap());
        assert!(!rig.repo.is_from_director("a.txt").unwrap());
        assert!(rig.repo.is_from_director("game/mine.txt").unwrap());
        assert!(!rig.repo.is_from_director("game/run.txt").unwrap());

        worker.restore(&["a.txt", "b.txt"], "restore").unwrap();
        let changes = rig.repo.changes("task/0002-r2").unwrap();
        assert_eq!(changes.len(), 3, "{changes:?}");
        assert_eq!(rig.repo.text("task/0002-r2", "a.txt"), "one\n");
        assert_eq!(rig.repo.text(MAIN, "nothing.txt"), "");
    }

    #[test]
    fn main_goes_to_the_files_of_an_older_game() {
        let rig = rig();
        let write = |path: &str, text: &str| {
            let path = rig.root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write("game/knight.txt", "old\n");
        write("game/demo.png", "png");
        write(".jamgoblin/rights/demo.toml", "demo\n");
        write(".jamgoblin/rights/other.toml", "old\n");
        let old = rig.repo.main.checkpoint("old").unwrap().unwrap();
        let tree = rig.repo.game_tree().unwrap();
        fs::remove_file(rig.root.join("game/demo.png")).unwrap();
        fs::remove_file(rig.root.join(".jamgoblin/rights/demo.toml")).unwrap();
        write(".jamgoblin/rights/other.toml", "new\n");
        write("game/knight.txt", "new\n");
        write("game/cape.txt", "new\n");
        rig.repo.main.checkpoint("new").unwrap().unwrap();
        let added = rig.repo.added_in(".jamgoblin/rights/demo.toml").unwrap();
        assert_eq!(added, Some(old.clone()));
        assert_eq!(rig.repo.added_in("nothing.txt").unwrap(), None);

        // The director works on other files at the same time.
        write("a.txt", "mine\n");
        let commit = rig.repo.with_game(&tree, Some(&old), "Go back").unwrap();
        assert_ne!(
            rig.repo.game_tree().unwrap(),
            tree,
            "`main` did not move yet"
        );
        assert_eq!(rig.repo.fast_forward(&commit).unwrap(), FastForward::Done);
        assert_eq!(rig.repo.game_tree().unwrap(), tree);
        let read = |path: &str| fs::read_to_string(rig.root.join(path)).unwrap();
        assert_eq!(read("game/knight.txt"), "old\n");
        assert_eq!(read("a.txt"), "mine\n");
        assert_eq!(read(".jamgoblin/rights/demo.toml"), "demo\n");
        assert_eq!(read(".jamgoblin/rights/other.toml"), "new\n");
        assert!(!rig.root.join("game/cape.txt").exists());
        let status = rig.repo.main.git(["status", "--porcelain"]).unwrap();
        assert_eq!(status, " M a.txt\n");
    }

    #[test]
    fn a_resumed_task_keeps_the_work_of_a_crash() {
        let rig = rig();
        let worker = rig.repo.work_folder(&rig.worker_path).unwrap();
        worker.start_task("task/0001-r1").unwrap();
        fs::write(rig.worker_path.join("a.txt"), "half\n").unwrap();
        worker.resume_task("task/0001-r1", "work").unwrap();
        worker.start_task("task/0002-r2").unwrap();
        let read = || fs::read_to_string(rig.worker_path.join("a.txt")).unwrap();
        assert_eq!(read(), "one\n");
        worker.resume_task("task/0001-r1", "work").unwrap();
        assert_eq!(read(), "half\n");
    }

    #[test]
    fn run_logs_go_to_their_branch_and_come_back() {
        let rig = rig();
        let runs = rig.root.join(".jamgoblin/runs");
        let chat = rig.root.join(".jamgoblin/chat");
        fs::create_dir_all(&runs).unwrap();
        fs::create_dir_all(&chat).unwrap();
        fs::write(runs.join("2026-12-16T10-00-00Z-r1.jsonl"), "{\"a\":1}\r\n").unwrap();
        fs::write(chat.join("2026-12-16.jsonl"), "{\"b\":2}\n").unwrap();
        fs::write(runs.join("notes.txt"), "not a log").unwrap();
        let head = rig.repo.main.rev("HEAD").unwrap();

        assert!(rig.repo.save_runs("logs: r1").unwrap());
        assert!(!rig.repo.save_runs("logs: r1").unwrap());
        assert_eq!(rig.repo.main.rev("HEAD").unwrap(), head);
        let status = rig
            .repo
            .main
            .git(["status", "--porcelain", "--untracked-files=no"])
            .unwrap();
        assert!(status.is_empty(), "{status}");
        let files = rig
            .repo
            .main
            .git(["ls-tree", "-r", "--name-only", RUNS_REF])
            .unwrap();
        assert_eq!(
            files.lines().collect::<Vec<_>>(),
            [
                ".jamgoblin/chat/2026-12-16.jsonl",
                ".jamgoblin/runs/2026-12-16T10-00-00Z-r1.jsonl"
            ]
        );

        fs::write(runs.join("2026-12-16T11-00-00Z-r2.jsonl"), "{}\n").unwrap();
        assert!(rig.repo.save_runs("logs: r2").unwrap());
        let parents = rig
            .repo
            .main
            .git(["rev-list", "--count", RUNS_REF])
            .unwrap();
        assert_eq!(parents.trim(), "2");

        fs::remove_dir_all(rig.root.join(".jamgoblin")).unwrap();
        assert_eq!(rig.repo.restore_runs().unwrap(), 3);
        assert_eq!(
            fs::read(runs.join("2026-12-16T10-00-00Z-r1.jsonl")).unwrap(),
            b"{\"a\":1}\r\n"
        );
        assert_eq!(rig.repo.restore_runs().unwrap(), 0);
    }

    #[test]
    fn log_names_are_one_plain_part() {
        assert!(is_log_name("2026-12-16.jsonl"));
        for bad in [
            "..jsonl",
            ".jsonl",
            "a/b.jsonl",
            "a\\b.jsonl",
            "x.json",
            ".hidden.jsonl",
        ] {
            assert!(!is_log_name(bad), "{bad}");
        }
    }
}
