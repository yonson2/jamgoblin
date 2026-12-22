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
    /// The merge was aborted. These paths had conflicts.
    Conflict(Vec<String>),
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

    /// Moves `main` to the task branch, which already holds `main`.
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

    /// Checks out a commit with no branch and removes every file git does not track.
    pub fn checkout(&self, commit: &str) -> Result<()> {
        self.git(["checkout", "--quiet", "--force", "--detach", commit])?;
        self.git(["clean", "-ffdxq"])?;
        Ok(())
    }

    /// Commits every change in the work tree. Returns the commit, or `None` when nothing changed.
    pub fn checkpoint(&self, message: &str) -> Result<Option<String>> {
        self.git(["add", "--all"])?;
        if self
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

    /// Merges `main` into the checked-out task branch. A conflict aborts the merge.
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
        self.git(["merge", "--abort"])?;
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
    fn a_conflict_aborts_the_merge() {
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
        let status = worker.git(["status", "--porcelain"]).unwrap();
        assert!(status.is_empty(), "{status}");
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
