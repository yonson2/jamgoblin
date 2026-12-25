//! Protocol v0 between the app and the service. Each side sends length-prefixed JSON frames (`frame`).

pub mod frame;
pub mod paths;
pub mod toolchain;

use std::collections::BTreeMap;
use std::path::PathBuf;

pub use jg_domain;
use jg_domain::card::CardLine;
use jg_domain::common::{ContentHash, DecisionId, ProjectId, RelPath, RunId, TaskId};
use jg_domain::event::{AskAnswer, EventLine};
use jg_domain::note::Point;
use jg_domain::project::Target;
use jg_domain::snapshot::{LogRef, ProjectSnapshot};
use jg_domain::task::Department;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use toolchain::{InstallStep, StepState, ToolchainStatus};

/// The reason of a rejected `OpenProject` while another service works on the game. The app tries
/// again.
pub const GAME_IN_USE: &str = "this game finishes its work in another Jam Goblin";

/// 1 from M2: `Hello` carries a token.
pub const PROTOCOL_VERSION: u32 = 1;
/// The build version of both the app and the service.
pub const BUILD: &str = env!("CARGO_PKG_VERSION");
/// The largest `ReadBlob` chunk.
pub const MAX_BLOB_CHUNK: u32 = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientMessage {
    /// The app sends `director_token`; an agent's MCP shim sends `session_token`. The service
    /// closes a connection with neither.
    Hello {
        protocol_version: u32,
        client_build: String,
        director_token: Option<String>,
        session_token: Option<String>,
    },
    Command {
        id: u64,
        body: CommandBody,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandBody {
    OpenProject {
        path: PathBuf,
    },
    Subscribe {
        project: ProjectId,
    },
    Unsubscribe {
        project: ProjectId,
    },
    ReadLog {
        project: ProjectId,
        log: LogRef,
        from: u32,
        max: u32,
    },
    /// `len` is at most `MAX_BLOB_CHUNK`.
    ReadBlob {
        project: ProjectId,
        path: RelPath,
        offset: u64,
        len: u32,
    },
    /// Selects the studio artwork, a PNG file in the project. `None` clears it.
    SetArtwork {
        project: ProjectId,
        artwork: Option<RelPath>,
    },
    Decide {
        project: ProjectId,
        decision: DecisionId,
        choice: String,
    },
    SendChat {
        project: ProjectId,
        text: String,
        note: Option<Box<NewNote>>,
    },
    Approve {
        project: ProjectId,
        task: TaskId,
    },
    /// Answers the open ask of a paused run. The run goes on with the answer.
    AnswerAsk {
        project: ProjectId,
        run: RunId,
        ask: String,
        answer: AskAnswer,
    },
    /// Stops the working run. It is paused until `ResumeRun`.
    StopRun {
        project: ProjectId,
        run: RunId,
    },
    /// A paused or failed run goes on. Rejected while it waits for an answer.
    ResumeRun {
        project: ProjectId,
        run: RunId,
    },
    /// The director does not want a task that is not done. The producer hears it. Rejected while a
    /// run works on it.
    LeaveOut {
        project: ProjectId,
        task: TaskId,
    },
    /// The director says whether they may sell a file of the game that nobody knows about.
    AnswerRights {
        project: ProjectId,
        media: RelPath,
        yours: bool,
    },
    /// The goblins rest in every game until the director wakes them: the runs pause, and no new one
    /// starts. The producer still answers. The service pushes `AgentTools`.
    Rest {
        rests: bool,
    },
    /// The director quits the app: every run pauses, and the service exits when they have stopped
    /// and no app is connected. The runs go on when an app connects again.
    PauseAll,
    /// Makes a draft from the director's idea, opens it, and gives the idea to the producer, who
    /// writes the card (`ProjectSnapshot::card`). A draft is a project with no game, in Jam
    /// Goblin's own data. A new idea deletes the drafts before it. The reply is `Created`.
    StartIdea {
        idea: String,
        /// Where people play the game. At least one: the director chooses, never the producer.
        targets: Vec<Target>,
    },
    /// Changes where people play the game of a draft. Rejected while the producer works.
    ChangeTargets {
        project: ProjectId,
        targets: Vec<Target>,
    },
    /// Changes one line of a draft's card, with no agent. Rejected while the producer works.
    ChangeCard {
        project: ProjectId,
        line: CardLine,
        text: String,
    },
    /// The director agrees to the card: makes the game in a new folder inside `parent`, takes the
    /// talk there, opens it, and deletes the draft. The producer then makes the first tasks. The
    /// reply is `Created`.
    MakeGame {
        draft: ProjectId,
        parent: PathBuf,
    },
    /// What the shelf shows of a game. It does not open the game. The reply is `Glance`.
    Glance {
        path: PathBuf,
    },
    /// Builds `main` for a target. Only `Web` works in Milestone 2. The reply comes at once; the
    /// service pushes `WebBuild` to the project's subscribers. Rejected while a build runs.
    Export {
        project: ProjectId,
        target: Target,
    },
    /// Asks for the program of `main`, for the stage, or of one version. The reply comes at once;
    /// the service pushes `PlayBuild` to the project's subscribers, and for `main` again after each
    /// change of the game. With no program yet, the build waits until no worker runs.
    Play {
        project: ProjectId,
        version: Option<u32>,
    },
    /// The director likes a version. The new ones that it stands on stay too.
    KeepVersion {
        project: ProjectId,
        version: u32,
    },
    /// Gives the game the files of a version, an older one or one that the director left before.
    /// The versions that it does not stand on leave the game. Ask for the program again with
    /// `Play`.
    GoToVersion {
        project: ProjectId,
        version: u32,
    },
    /// The agent tool of every new session. Rejected when it cannot work now. The service pushes
    /// `AgentTools`.
    UseAgent {
        runtime: String,
    },
    /// Starts the login of an agent tool that has its own login in Jam Goblin (Codex). The tool
    /// opens its page in the browser. The reply comes at once. The service pushes `AgentTools`
    /// when the login waits and when it ends, and a login that works also chooses the tool.
    LogIn {
        runtime: String,
    },
    /// Checks the toolchain again. The service pushes `Toolchain`.
    CheckToolchain,
    /// Installs every part that is not ready. Rejected while an install runs. The service pushes
    /// `InstallProgress`, then `Toolchain`. On Windows, when the linker is not ready, the director
    /// must first accept the Visual Studio Build Tools licence, or the command is rejected.
    InstallToolchain {
        accept_build_tools_licence: bool,
    },
    /// The tools of the run's role. The reply is `Tools`. Only an agent's own socket takes this
    /// and `JgCall`, and it takes nothing else.
    JgTools,
    /// Calls one tool for the run. The reply is `Text`.
    JgCall {
        tool: String,
        args: Value,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceMessage {
    Welcome {
        protocol_version: u32,
        service_build: String,
    },
    VersionMismatch {
        expected: u32,
    },
    Reply {
        id: u64,
        result: ReplyResult,
    },
    Push(PushEvent),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplyResult {
    Ok(ReplyBody),
    Rejected { reason: String },
    Error { message: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplyBody {
    Done,
    Opened {
        project: ProjectId,
    },
    /// The new game is open. `path` is its folder.
    Created {
        project: ProjectId,
        path: PathBuf,
    },
    Glance(Box<Glance>),
    LogLines {
        lines: Vec<EventLine>,
    },
    Tools {
        tools: Vec<Tool>,
    },
    Text {
        text: String,
    },
    /// Every chunk of one file carries the same `content_hash`. If it changes, the client starts again.
    BlobChunk {
        #[serde(with = "base64_bytes")]
        bytes: Vec<u8>,
        total_len: u64,
        content_hash: ContentHash,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PushEvent {
    /// Sent on `Subscribe`, and again in full after every change.
    Snapshot {
        project: ProjectId,
        snapshot: Box<ProjectSnapshot>,
    },
    /// `index` is the line's index in its log file. A `text_delta` piece has none.
    RunEvent {
        project: ProjectId,
        log: LogRef,
        index: Option<u32>,
        line: EventLine,
    },
    /// Sent on every connection, right after `Welcome`.
    RuntimeStatus {
        runtime: String,
        installed: bool,
        version: Option<String>,
    },
    /// Sent on every connection, after `RuntimeStatus`, and after each change. `uses` is the tool
    /// of the next session; with `None`, no agent can work. `logins` has only the installed tools
    /// with their own login in Jam Goblin. `rests`: the director let the goblins rest.
    AgentTools {
        uses: Option<String>,
        logins: BTreeMap<String, Login>,
        rests: bool,
    },
    ServiceNotice {
        text: String,
    },
    /// Sent after `Subscribe` when the project has a build, and on every change.
    WebBuild {
        project: ProjectId,
        build: WebBuild,
    },
    /// `version` is `None` for the program of `main`: this is sent after `Subscribe` when there is
    /// one, and on every change. The program of a version is sent only after `Play`.
    PlayBuild {
        project: ProjectId,
        version: Option<u32>,
        build: PlayBuild,
    },
    /// Replay mode: sent just before the replay starts again.
    ReplayRestart {
        project: ProjectId,
    },
    /// Sent on every connection, right after `Welcome`, and after each check.
    Toolchain(ToolchainStatus),
    /// `line` is the last output line of the running step, if it has one.
    InstallProgress {
        step: InstallStep,
        state: StepState,
        line: Option<String>,
    },
}

/// One `jg` tool, as an agent sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tool {
    pub name: String,
    pub description: String,
    /// JSON Schema.
    pub input_schema: Value,
}

/// One game on the shelf.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Glance {
    pub title: String,
    /// The jar's colours, `#rrggbb`.
    pub colours: Vec<String>,
    /// A PNG: the last picture from a check.
    #[serde(with = "base64_bytes")]
    pub picture: Vec<u8>,
    /// How many versions the goblins made so far.
    pub versions: u32,
    /// What a goblin does in the game now.
    pub works_on: Option<(Department, String)>,
    /// How many things wait for the director.
    pub waits: u32,
}

/// The director stops the game and points at a thing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewNote {
    pub point: Point,
    /// What the director sees, as a PNG picture.
    #[serde(with = "base64_bytes")]
    pub picture: Vec<u8>,
    /// The take that leads there, as JSON. Only the stage reads it.
    pub take: String,
}

/// The web build of a project's `main`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebBuild {
    /// `line` is the last output line.
    Building {
        line: Option<String>,
    },
    /// `folder` holds `index.html`. A browser needs it from a web server, not from a file. `run`
    /// is the run that changed the game last, when a run did.
    Ready {
        folder: PathBuf,
        run: Option<RunId>,
    },
    Failed {
        reason: String,
    },
}

/// The program of a game for the stage.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayBuild {
    /// `line` is the last output line.
    Building {
        line: Option<String>,
    },
    /// The app runs `program` itself, in the run sandbox, where it cannot read the `denied` paths.
    /// `version` is the newest version in it. A game with no version of its own yet has none.
    Ready {
        program: PathBuf,
        denied: Vec<PathBuf>,
        version: Option<u32>,
    },
    Failed {
        reason: String,
    },
}

/// The login of an agent tool in Jam Goblin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Login {
    Out,
    /// The tool's page is open in the browser.
    Waiting,
    In,
}

mod base64_bytes {
    use base64::prelude::{BASE64_STANDARD, Engine as _};
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&BASE64_STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(deserializer)?;
        BASE64_STANDARD
            .decode(text)
            .map_err(serde::de::Error::custom)
    }
}
