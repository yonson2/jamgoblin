use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read as _, Seek as _, SeekFrom};
use std::path::{Component, Path, PathBuf};

use jg_domain::SCHEMA_VERSION;
use jg_domain::asset::{assets, parse_rights, parse_sidecar};
use jg_domain::card::{GAME_CARD, GameCard, parse_card};
use jg_domain::check::CheckFailure;
use jg_domain::common::{
    ContentHash, Entry, ProjectData, RelPath, format_date, is_media, parse_date,
};
use jg_domain::decision::parse_decision;
use jg_domain::event::EventLine;
use jg_domain::migrate::migrate;
use jg_domain::project::{CONFIG, needed_schema, parse_project_config, schema};
use jg_domain::review::parse_review;
use jg_domain::rules;
use jg_domain::snapshot::{
    GAME_PREVIEW, LogCursor, LogRef, ProjectSnapshot, RunSummary, summarize_run,
};
use jg_domain::task::parse_task;
use jg_domain::version::parse_version;

use crate::StoreError;
use crate::logs::parse_log;

type Parser<T> = fn(&RelPath, &str) -> Result<T, CheckFailure>;

/// Reads a project folder. A broken file adds a failed check; it never stops the load. An older
/// game is read as if its files had the format of this Jam Goblin already.
pub fn load_project(root: &Path) -> Result<ProjectSnapshot, StoreError> {
    let config_text = match fs::read_to_string(root.join(CONFIG)) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(StoreError::NotAProject);
        }
        Err(error) => return Err(error.into()),
    };
    if let Some(needed) = needed_schema(&config_text) {
        return Err(StoreError::NewerSchema { needed });
    }
    let from = schema(&config_text).unwrap_or(SCHEMA_VERSION);
    let config = read_entry(root, from, RelPath::new(CONFIG), parse_project_config)?;

    let mut files = BTreeMap::new();
    let mut sidecars = Vec::new();
    for dir in ["art-src", "audio-src", "game"] {
        for path in walk(root, dir)? {
            if is_media(&path) {
                let bytes = fs::read(root.join(path.as_str()))?;
                files.insert(path, ContentHash::of(&bytes));
            } else if dir != "game" && is_sidecar(&path) {
                sidecars.push(read_entry(root, from, path, parse_sidecar)?);
            }
        }
    }

    let data = ProjectData {
        config,
        tasks: read_entries(root, from, ".jamgoblin/tasks", "md", parse_task)?,
        decisions: read_entries(root, from, ".jamgoblin/decisions", "md", parse_decision)?,
        reviews: read_entries(root, from, ".jamgoblin/reviews", "md", parse_review)?,
        sidecars,
        rights: read_entries(root, from, ".jamgoblin/rights", "toml", parse_rights)?,
        files,
    };
    let mut checks = rules::check(&data);
    let card = read_card(root, from)?;
    checks.extend(card.iter().filter_map(|card| card.parsed.clone().err()));
    let versions = read_entries(root, from, ".jamgoblin/versions", "toml", parse_version)?;
    checks.extend(versions.iter().filter_map(|v| v.parsed.clone().err()));

    let mut runs = Vec::new();
    for path in walk_ext(root, ".jamgoblin/runs", "jsonl")? {
        let (lines, total) = read_log(root, &path, &mut checks)?;
        if let Some(first) = lines.first() {
            let log = LogRef::Run(first.run.clone());
            runs.extend(summarize(log, &lines, total, &data));
        }
    }

    let mut chat = Vec::new();
    for path in walk_ext(root, ".jamgoblin/chat", "jsonl")? {
        let stem = path.file_name().trim_end_matches(".jsonl");
        let Some(day) = parse_date(stem) else {
            checks.push(CheckFailure::new(
                &path,
                None,
                "the chat log name is not a date like 2026-12-16",
            ));
            continue;
        };
        let (lines, total) = read_log(root, &path, &mut checks)?;
        let mut by_run: Vec<Vec<EventLine>> = Vec::new();
        for line in lines {
            match by_run.iter_mut().find(|group| group[0].run == line.run) {
                Some(group) => group.push(line),
                None => by_run.push(vec![line]),
            }
        }
        for group in &by_run {
            runs.extend(summarize(LogRef::Chat(day), group, total, &data));
        }
        chat.push(LogCursor {
            log: LogRef::Chat(day),
            lines: total,
        });
    }

    checks.sort();
    let game_preview = match fs::read(root.join(GAME_PREVIEW)) {
        Ok(bytes) => Some(ContentHash::of(&bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    let assets = assets(&data);
    Ok(ProjectSnapshot {
        config: data.config,
        card,
        tasks: data.tasks,
        decisions: data.decisions,
        reviews: data.reviews,
        versions,
        assets,
        runs,
        chat,
        checks,
        game_preview,
    })
}

/// The new texts of the files of an older game. `None` when the game has the format of this Jam
/// Goblin, or when a file does not parse: then no file must change.
pub fn moved_files(root: &Path) -> Result<Option<Vec<(RelPath, String)>>, StoreError> {
    let config = RelPath::new(CONFIG);
    let from = schema(&fs::read_to_string(root.join(CONFIG))?);
    let Some(from) = from.filter(|from| *from < SCHEMA_VERSION) else {
        return Ok(None);
    };
    let mut paths = walk(root, ".jamgoblin")?;
    paths.retain(|path| matches!(path.extension(), Some("toml" | "md")));
    // The last one: it says that the move is complete.
    paths.push(config);
    let mut files = Vec::new();
    for path in paths {
        let Ok(old) = String::from_utf8(fs::read(root.join(path.as_str()))?) else {
            return Ok(None);
        };
        let Some(new) = migrate(from, &path, &old) else {
            return Ok(None);
        };
        if new != old {
            files.push((path, new));
        }
    }
    Ok(Some(files))
}

fn read_card(root: &Path, from: u32) -> Result<Option<Entry<GameCard>>, StoreError> {
    if !root.join(GAME_CARD).exists() {
        return Ok(None);
    }
    Ok(Some(read_entry(
        root,
        from,
        RelPath::new(GAME_CARD),
        parse_card,
    )?))
}

/// Reads `len` bytes at `offset` of a file in the project. Refuses a path outside the project root.
pub fn read_chunk(
    root: &Path,
    rel_path: &RelPath,
    offset: u64,
    len: u64,
) -> Result<Vec<u8>, StoreError> {
    let mut file = File::open(resolve(root, rel_path)?)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = Vec::new();
    file.take(len).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The size and content hash of a file in the project. Refuses a path outside the project root.
pub fn blob_info(root: &Path, rel_path: &RelPath) -> Result<(u64, ContentHash), StoreError> {
    let bytes = fs::read(resolve(root, rel_path)?)?;
    Ok((bytes.len() as u64, ContentHash::of(&bytes)))
}

/// The length of `2026-12-16T10-42-07Z`, the start time at the front of a run log name.
const START_LEN: usize = 20;

/// The file of a run log or a chat log, if it exists.
pub fn log_path(root: &Path, log: &LogRef) -> Option<PathBuf> {
    let path = match log {
        LogRef::Chat(day) => root
            .join(".jamgoblin/chat")
            .join(format!("{}.jsonl", format_date(*day))),
        LogRef::Run(run) => {
            let suffix = format!("-{run}.jsonl");
            let found = walk_ext(root, ".jamgoblin/runs", "jsonl")
                .ok()?
                .into_iter()
                .find(|path| {
                    let name = path.file_name();
                    name.len() == START_LEN + suffix.len() && name.ends_with(&suffix)
                })?;
            root.join(found.as_str())
        }
    };
    path.is_file().then_some(path)
}

fn resolve(root: &Path, rel_path: &RelPath) -> Result<PathBuf, StoreError> {
    let relative = Path::new(rel_path.as_str());
    if relative
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(StoreError::OutsideRoot);
    }
    let full = match root.join(relative).canonicalize() {
        Ok(full) => full,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(StoreError::NotFound),
        Err(error) => return Err(error.into()),
    };
    if !full.starts_with(root.canonicalize()?) {
        return Err(StoreError::OutsideRoot);
    }
    Ok(full)
}

fn summarize(
    log: LogRef,
    lines: &[EventLine],
    total: u32,
    data: &ProjectData,
) -> Option<RunSummary> {
    let mut summary = summarize_run(log, lines, data)?;
    summary.cursor.lines = total;
    Some(summary)
}

fn read_log(
    root: &Path,
    path: &RelPath,
    checks: &mut Vec<CheckFailure>,
) -> io::Result<(Vec<EventLine>, u32)> {
    let text = fs::read_to_string(root.join(path.as_str()))?;
    let (lines, failures) = parse_log(path, &text);
    checks.extend(failures);
    let total = u32::try_from(text.lines().count()).unwrap_or(u32::MAX);
    Ok((lines, total))
}

/// `<media file name>.json`.
fn is_sidecar(path: &RelPath) -> bool {
    path.as_str()
        .strip_suffix(".json")
        .is_some_and(|media| is_media(&RelPath::new(media)))
}

/// Reads a file of a game of version `from`.
fn read_entry<T>(root: &Path, from: u32, path: RelPath, parse: Parser<T>) -> io::Result<Entry<T>> {
    let bytes = fs::read(root.join(path.as_str()))?;
    let parsed = match String::from_utf8(bytes) {
        Ok(text) if from < SCHEMA_VERSION => {
            parse(&path, &migrate(from, &path, &text).unwrap_or(text))
        }
        Ok(text) => parse(&path, &text),
        Err(_) => Err(CheckFailure::new(&path, None, "the file is not UTF-8 text")),
    };
    Ok(Entry { path, parsed })
}

fn read_entries<T>(
    root: &Path,
    from: u32,
    dir: &str,
    ext: &str,
    parse: Parser<T>,
) -> io::Result<Vec<Entry<T>>> {
    walk_ext(root, dir, ext)?
        .into_iter()
        .map(|path| read_entry(root, from, path, parse))
        .collect()
}

fn walk_ext(root: &Path, dir: &str, ext: &str) -> io::Result<Vec<RelPath>> {
    let mut paths = walk(root, dir)?;
    paths.retain(|path| path.extension() == Some(ext));
    Ok(paths)
}

/// Build output inside the game folder: `game/target` and the Android `build` folders.
pub fn is_build_output(path: &RelPath) -> bool {
    let path = path.as_str();
    path == "game/target"
        || path.starts_with("game/target/")
        || path
            .strip_prefix("game/mobile/android/")
            .is_some_and(|rest| rest.split('/').any(|part| part == "build"))
}

/// Every file under `dir`, recursively, sorted, without build output. A missing folder gives no files.
fn walk(root: &Path, dir: &str) -> io::Result<Vec<RelPath>> {
    let mut paths = Vec::new();
    let mut pending = vec![dir.to_owned()];
    while let Some(dir) = pending.pop() {
        let entries = match fs::read_dir(root.join(&dir)) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        for entry in entries {
            let entry = entry?;
            let path = format!("{dir}/{}", entry.file_name().to_string_lossy());
            if entry.file_type()?.is_dir() {
                if !is_build_output(&RelPath::new(&path)) {
                    pending.push(path);
                }
            } else {
                paths.push(RelPath::new(path));
            }
        }
    }
    paths.sort();
    Ok(paths)
}
