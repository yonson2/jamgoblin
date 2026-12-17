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
