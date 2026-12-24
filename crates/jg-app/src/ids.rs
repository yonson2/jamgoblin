//! Stable element ids for the driver and the tests. Screen ids are those of design file 46.

use jg_protocol::jg_domain::common::{DecisionId, RelPath, RunId, TaskId};
use jg_protocol::jg_domain::task::Department;

pub const NEEDS_YOU_COUNT: &str = "needs-you-count";
pub const TALK_TO_PEC: &str = "talk-to-pec";
pub const STUDIO_ALERT: &str = "studio-alert";
pub const NOTHING_NEEDS_YOU: &str = "nothing-needs-you";
pub const RIGHTS_SUMMARY: &str = "rights-summary";
pub const CHAT_INPUT: &str = "chat-input";
pub const CHAT_SEND: &str = "chat-send";
pub const CHAT_STREAMING: &str = "chat-streaming";
pub const NEEDS_AGENT_TOOL: &str = "needs-agent-tool";

/// One chat message, counted from 0.
pub fn message(index: usize) -> String {
    format!("message-{index}")
}

pub fn nav(screen: &str) -> String {
    format!("nav-{screen}")
}

pub fn spot(department: Department) -> String {
    format!("spot-{}", department.as_str())
}

/// The status line under a studio spot.
pub fn status(department: Department) -> String {
    format!("status-{}", department.as_str())
}

pub fn task(id: TaskId) -> String {
    format!("task-{id}")
}

pub fn broken_task(index: usize) -> String {
    format!("task-broken-{index}")
}

pub fn run(id: &RunId) -> String {
    format!("run-{id}")
}

pub fn asset(path: &RelPath) -> String {
    format!("asset-{path}")
}

pub fn easel(path: &RelPath) -> String {
    format!("easel-{path}")
}

pub fn decision(id: DecisionId) -> String {
    format!("decision-{id}")
}

pub fn decide(id: DecisionId) -> String {
    format!("decide-{id}")
}

/// One failed check, counted from 0.
pub fn check(index: usize) -> String {
    format!("check-{index}")
}

pub fn blocked(path: &RelPath) -> String {
    format!("blocked-{path}")
}

pub fn approval(id: TaskId) -> String {
    format!("approval-{id}")
}

pub fn approve(id: TaskId) -> String {
    format!("approve-{id}")
}

pub fn column(name: &str) -> String {
    format!("column-{name}")
}

pub fn play(path: &RelPath) -> String {
    format!("play-{path}")
}

/// The line under a sound: its progress, or why it cannot play.
pub fn sound_status(path: &RelPath) -> String {
    format!("sound-status-{path}")
}

pub fn rights(path: &RelPath) -> String {
    format!("rights-{path}")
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
pub const PLAY_WEB: &str = "play-web";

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

pub fn change_line(line: &str) -> String {
    format!("change-{line}")
}

pub fn coming(index: usize) -> String {
    format!("coming-{index}")
}

// The Play screen.
pub const TAB_PLAY: &str = "tab-play";
pub const TAB_PARTS: &str = "tab-parts";
pub const LET_CODE_LOOK: &str = "let-code-look";
pub const VERSION_BEFORE: &str = "version-before";
pub const QUESTION: &str = "question";
pub const STUCK: &str = "stuck";
pub const TRY_WORK_AGAIN: &str = "try-work-again";
pub const LEAVE_OUT: &str = "leave-out";
pub const ASLEEP: &str = "asleep";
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
