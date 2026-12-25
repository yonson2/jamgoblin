//! Stable element ids for the driver and the tests.

use jg_protocol::jg_domain::common::{DecisionId, RelPath, RunId, TaskId};

pub const CHAT_INPUT: &str = "chat-input";
/// The button of the bar when something waits for the director.
pub const TO_WAITS: &str = "to-waits";
pub const WHO_WORKS: &str = "who-works";
pub const CHAT_SEND: &str = "chat-send";
pub const CHAT_STREAMING: &str = "chat-streaming";
pub const NEEDS_AGENT_TOOL: &str = "needs-agent-tool";

/// One chat message, counted from 0.
pub fn message(index: usize) -> String {
    format!("message-{index}")
}

pub fn asset(path: &RelPath) -> String {
    format!("asset-{path}")
}

pub fn decision(id: DecisionId) -> String {
    format!("decision-{id}")
}

pub fn decide(id: DecisionId) -> String {
    format!("decide-{id}")
}

pub fn approval(id: TaskId) -> String {
    format!("approval-{id}")
}

pub fn play(path: &RelPath) -> String {
    format!("play-{path}")
}

/// The line under a sound: its progress, or why it cannot play.
pub fn sound_status(path: &RelPath) -> String {
    format!("sound-status-{path}")
}

pub fn tool(runtime: &str) -> String {
    format!("tool-{runtime}")
}

pub const CHOOSE_FOLDER: &str = "choose-folder";
pub const INSTALL: &str = "install-tools";
pub const LICENCE: &str = "build-tools-licence";
pub const CHECK_TOOLS: &str = "check-tools";
pub const COPY_COMMAND: &str = "copy-packages-command";
pub const DISK_USAGE: &str = "disk-usage";
pub const INSTALL_STATUS: &str = "install-status";

pub fn option(id: DecisionId, index: usize) -> String {
    format!("decision-{id}-option-{index}")
}

pub fn request(run: &RunId) -> String {
    format!("request-{run}")
}

// The shelf and a new game.
pub const NEW_JAR: &str = "new-jar";
pub const PLAY_NEWEST: &str = "play-newest";
pub const TO_SHELF: &str = "to-shelf";
pub const TO_SETTINGS: &str = "to-settings";
pub const IDEA: &str = "idea";
pub const TELL_THE_IDEA: &str = "tell-the-idea";
pub const START_AGAIN: &str = "start-again";
pub const SHAPE: &str = "game-shape";
pub const CARD: &str = "game-card";
pub const LINE: &str = "card-line";
pub const LINE_DONE: &str = "card-line-done";
pub const FIX: &str = "fix-the-card";
pub const FIX_SEND: &str = "fix-send";
pub const MAKE_IT: &str = "make-it";
pub const GET_TOOLS: &str = "get-tools";

pub fn jar(index: usize) -> String {
    format!("jar-{index}")
}

/// Where people play the game: `ios`, `web`.
pub fn place(target: &str) -> String {
    format!("place-{target}")
}

pub fn change_line(line: &str) -> String {
    format!("change-{line}")
}

pub fn coming(index: usize) -> String {
    format!("coming-{index}")
}

// The Play screen.
pub const TAB_PLAY: &str = "tab-play";
pub const TAB_PARTS: &str = "tab-parts";
pub const TAB_GOBLINS: &str = "tab-goblins";
pub const LET_CODE_LOOK: &str = "let-code-look";
pub const VERSION_BEFORE: &str = "version-before";
pub const QUESTION: &str = "question";
pub const STUCK: &str = "stuck";
pub const TRY_WORK_AGAIN: &str = "try-work-again";
pub const LEAVE_OUT: &str = "leave-out";
pub const ASLEEP: &str = "asleep";
pub const WORK: &str = "work";
pub const STOP_WORK: &str = "stop-work";
pub const SEE_WORK: &str = "see-work";
pub const START_NOW: &str = "start-now";
pub const WAKE: &str = "wake";
pub const BROKEN_FILES: &str = "broken-files";
pub const REPAIR: &str = "repair";
pub const NO_WEB_VERSION: &str = "no-web-version";
pub const BUILD_WEB_AGAIN: &str = "build-web-again";
pub const NOTICE: &str = "notice";
pub const NOTICE_CLOSE: &str = "notice-close";
pub const STAGE: &str = "stage";
pub const STAGE_START: &str = "stage-start";
pub const STAGE_PLAY: &str = "stage-play";
pub const STAGE_BAR: &str = "stage-bar";
pub const STAGE_AGAIN: &str = "stage-again";
pub const STAGE_TOUCHES: &str = "stage-touches";
pub const STAGE_SMALL: &str = "stage-small";
pub const STAGE_WEB: &str = "stage-web";
pub const STAGE_MESSAGE: &str = "stage-message";
pub const TRY_IT: &str = "try-it";
pub const STOP_AND_POINT: &str = "stop-and-point";
pub const POINT_MARK: &str = "point-mark";
pub const NOTE_INPUT: &str = "note-input";
pub const NOTE_CANCEL: &str = "note-cancel";
pub const NOTE_SEND: &str = "note-send";
pub const PEC_WORKS: &str = "pec-works";
pub const SHOW_ME: &str = "show-me";
pub const USE_THIS_VERSION: &str = "use-this-version";
pub const NEW_VERSION: &str = "new-version";
pub const SEE_CHANGE: &str = "see-change";
pub const KEEP_NEW: &str = "keep-new";
pub const COMPARE: &str = "compare";
pub const COMPARE_PLAY: &str = "compare-play";
pub const COMPARE_AGAIN: &str = "compare-again";
pub const COMPARE_CLOSE: &str = "compare-close";
pub const KEEP_IT: &str = "keep-it";
pub const GO_BACK: &str = "go-back";
pub const AWAY: &str = "away";
pub const PLAY_THE_GAME: &str = "play-the-game";

/// A button on the card of a version, for what came while the director was away.
pub fn away(action: &str, version: u32) -> String {
    format!("away-{action}-{version}")
}

/// One name of a thing in the game, counted from 0.
pub fn thing(index: usize) -> String {
    format!("thing-{index}")
}

// Behind the scenes.
pub const JOBS: &str = "jobs";

/// A job, the newest is 0.
pub fn job(index: usize) -> String {
    format!("job-{index}")
}

/// One row of a conversation.
pub fn step(index: usize) -> String {
    format!("step-{index}")
}

/// What an open row shows.
pub fn step_detail(index: usize) -> String {
    format!("step-{index}-detail")
}

// Parts.
pub const RIGHTS_BAR: &str = "rights-bar";
pub const ANSWER_NOW: &str = "answer-now";
pub const RIGHTS_YES: &str = "rights-yes";
pub const RIGHTS_NO: &str = "rights-no";
pub const RIGHTS_ASK_PEC: &str = "rights-ask-pec";

pub fn part_question(path: &RelPath) -> String {
    format!("may-you-use-{path}")
}

// Settings.
pub const SETTINGS_BACK: &str = "settings-back";
pub const TOOL_ERROR: &str = "tool-error";

/// One word of a setting: `light-night`.
pub fn setting(name: &str, word: &str) -> String {
    format!("{name}-{word}")
}

pub fn version(index: usize) -> String {
    format!("version-{index}")
}
