//! Every user-facing string. Studio words only: Decision, Task, Second opinion, Usage rights.
//! A test fails if a banned word appears here.

pub const APP_NAME: &str = "Jam Goblin";

// Connection and error screens.
pub const CONNECTING: &str = "Starting Jam Goblin…";
pub const RECONNECTING: &str = "Reconnecting…";
pub const DAMAGED_INSTALL: &str =
    "Jam Goblin cannot start its background service. The install may be damaged.";
pub const REINSTALL: &str = "Reinstall Jam Goblin";
pub const NEWER_FORMAT: &str =
    "This project was made with a newer Jam Goblin. Update Jam Goblin to open it.";
pub const UPDATE: &str = "Get the latest Jam Goblin";
pub const OPEN_FAILED: &str = "Cannot open the project";

// Status lines (design file 38).
pub const IDLE: &str = "Idle";
pub const WORKING: &str = "Working";
pub const NEEDS_YOU: &str = "Needs you";
pub const PAUSED: &str = "Paused";
pub const PAUSED_UNTIL: &str = "Paused until";
pub const PLAN_LIMIT: &str = "plan limit reached";
pub const STOPPED: &str = "Stopped";
pub const CANCELLED: &str = "Cancelled";
pub const DONE: &str = "Done";
pub const MORE: &str = "more";
pub const CHAT_WITH_YOU: &str = "Chat with you";
pub const NO_REASON: &str = "no reason given";
pub const UTC: &str = "UTC";

// Screens (the sidebar).
pub const STUDIO: &str = "Studio";
pub const CHAT: &str = "Chat";
pub const NEEDS_YOU_SCREEN: &str = "Needs you";
pub const TASKS: &str = "Tasks";
pub const ASSETS: &str = "Assets";
pub const USAGE_RIGHTS: &str = "Usage rights";
pub const SETTINGS: &str = "Settings";

// Departments. Qa is the second-opinion desk.
pub const PRODUCER: &str = "Producer";
pub const ART: &str = "Art";
pub const AUDIO: &str = "Audio";
pub const STORY: &str = "Story";
pub const CODE: &str = "Code";
pub const SECOND_OPINION: &str = "Second opinion";

// Board columns.
pub const READY: &str = "Ready";
pub const BLOCKED: &str = "Blocked";
pub const ACTIVE: &str = "Active";

// Usage-rights badges (design file 19).
pub const SELLABLE: &str = "Sellable";
pub const RIGHTS_NOT_CONFIRMED: &str = "Rights not confirmed";
pub const PLACEHOLDER: &str = "Placeholder: not for sale";

// Department screen.
pub const RUNS: &str = "Runs";
pub const NO_TASKS: &str = "No tasks yet";
pub const NO_RUNS: &str = "No runs yet";
pub const NO_ASSETS: &str = "No files yet";

// Chat.
pub const YOU: &str = "You";
pub const SEND: &str = "Send";
pub const NO_MESSAGES: &str = "No messages yet";
pub const CHAT_PLACEHOLDER: &str = "Tell the producer what to make";

// Needs you.
pub const DECISIONS: &str = "Decisions";
pub const FILES_TO_FIX: &str = "Files to fix";
pub const BLOCKED_FROM_SALE: &str = "Blocked from sale";
pub const NOTHING_NEEDS_YOU: &str = "Nothing needs you right now";
pub const DECIDE: &str = "Decide";
pub const RECOMMENDED: &str = "Recommended";
pub const LINE: &str = "line";
pub const CHECK_ACTION: &str = "Ask the producer to fix this file";

// Why a file cannot be sold, and what to do (design file 19).
pub const NO_RECORD: &str = "Nobody recorded where this file came from";
pub const NO_RECORD_ACTION: &str = "Ask the producer to record its source and plan";
pub const STALE_RECORD: &str = "The file changed after its usage rights were recorded";
pub const STALE_RECORD_ACTION: &str = "Ask the producer to check the usage rights again";
pub const NOT_COMMERCIAL: &str = "The plan it was made with does not allow selling";
pub const NOT_COMMERCIAL_ACTION: &str = "Replace the file, or make it again on a paid plan";
pub const RIGHTS_UNKNOWN: &str = "Nobody knows yet whether this file may be sold";
pub const RIGHTS_UNKNOWN_ACTION: &str = "Ask the producer to read the provider's terms";
pub const SOURCE_BLOCKED: &str = "A file it was made from cannot be sold";
pub const SOURCE_BLOCKED_ACTION: &str = "Fix that file first";

// Tasks board.
pub const APPROVE: &str = "Approve";
pub const NO_FINDINGS: &str = "Second opinion: no findings";
pub const HAS_FINDINGS: &str = "Second opinion: findings";
pub const REVIEW_BLOCKED: &str = "Second opinion: blocked";

// Assets and audio.
pub const IMAGES: &str = "Images";
pub const SOUNDS: &str = "Sounds";
pub const PLAY: &str = "Play";
pub const PAUSE: &str = "Pause";
pub const AUDIO_READY: &str = "Audio ready";
pub const NO_AUDIO_DEVICE: &str = "No audio device";
pub const CANNOT_PLAY: &str = "This sound cannot be played";

// Usage rights.
pub const READY_TO_SELL: &str = "Ready to sell";
pub const BLOCKED_FILE: &str = "file";
pub const BLOCKED_FILES: &str = "files";
pub const FILE: &str = "File";
pub const SOURCES: &str = "Made from";
pub const PLAN: &str = "Plan";
pub const CAN_BE_SOLD: &str = "Can be sold";
pub const EVIDENCE: &str = "Evidence";
pub const STATUS: &str = "Status";
pub const YES: &str = "Yes";
pub const NO: &str = "No";
pub const UNKNOWN: &str = "Unknown";
pub const NONE: &str = "None";
pub const NO_GAME_FILES: &str = "The game has no media files yet";

// Settings and tools.
pub const CONNECTED_TOOLS: &str = "Connected tools";
pub const CLAUDE_CODE: &str = "Claude Code";
pub const CODEX: &str = "Codex";
pub const API_KEYS: &str = "API key or OpenRouter";
pub const LATER_VERSION: &str = "Coming in a later version";
pub const INSTALLED: &str = "Installed";
pub const INSTALLED_VERSION_UNKNOWN: &str = "Installed, version unknown";
pub const NOT_INSTALLED: &str = "Not installed";
pub const CHECKING: &str = "Checking…";
pub const MOTION: &str = "Motion";
pub const REDUCE_MOTION: &str = "Reduce motion";
pub const REDUCE_MOTION_HINT: &str = "The studio characters stand still.";

// First run.
pub const WELCOME: &str = "Welcome to Jam Goblin";
pub const WELCOME_TEXT: &str = "Tell the producer what game you want. Your studio makes the art, sound, story and code, and asks you when it needs a decision.";
pub const MAKE_NEW_GAME: &str = "Make a new game";
pub const NEEDS_AGENT_TOOL: &str = "To make games, Jam Goblin needs Claude Code or Codex. Install one, then open Jam Goblin again. API keys and OpenRouter come in a later version.";

/// Shown on every action that needs agents (Decide, Approve, Send, Make a new game).
pub const NEEDS_AGENTS: &str = "Available when agents are connected";

#[cfg(test)]
mod tests {
    const BANNED: &[&str] = &["issue", "gate", "ledger", "commit"];

    /// Scans the whole table, up to this test module.
    #[test]
    fn no_banned_word() {
        let source = include_str!("words.rs");
        let table = source[..source.find("#[cfg(test)]").unwrap()].to_lowercase();
        for token in table.split(|c: char| !c.is_alphabetic()) {
            let singular = token.strip_suffix('s').unwrap_or(token);
            assert!(
                !BANNED.contains(&token) && !BANNED.contains(&singular),
                "words.rs uses the banned word {token:?}"
            );
        }
    }
}
