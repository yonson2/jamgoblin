//! Every user-facing string. Studio words only: Decision, Task, Second opinion, Usage rights.
//! A test fails if a banned word appears here.

pub const APP_NAME: &str = "Jam Goblin";

// Connection and error screens.
pub const CONNECTING: &str = "Starting Jam Goblin…";
pub const RECONNECTING: &str = "Reconnecting…";
pub const DAMAGED_INSTALL: &str =
    "Jam Goblin cannot start its background service. Install Jam Goblin again.";
pub const NEWER_FORMAT: &str =
    "This project was made with a newer Jam Goblin. Update Jam Goblin to open it.";
pub const OPEN_FAILED: &str = "Cannot open the project";

pub const CHAT_WITH_YOU: &str = "Chat with you";
pub const NO: &str = "No";
pub const START_AGAIN: &str = "Work starts again by itself.";

pub const SETTINGS: &str = "Settings";

// Departments. Qa is the second-opinion desk.
pub const PEC: &str = "Pec";
pub const PRODUCER: &str = "Producer";
pub const ART: &str = "Art";
pub const AUDIO: &str = "Audio";
pub const STORY: &str = "Story";
pub const CODE: &str = "Code";
pub const SECOND_OPINION: &str = "Second opinion";

// Usage-rights badges (design file 19).
pub const PLACEHOLDER: &str = "Not for sale";

// Chat.
pub const YOU: &str = "You";
pub const SEND: &str = "Send";
pub const NO_MESSAGES: &str = "What should we make?";
pub const NO_MESSAGES_TEXT: &str =
    "What does the player do? Start with one idea and we can work out the rest.";

// Files that Pec must repair.
pub const RIGHTS_RECORD_NAME: &str = "Usage-rights record";
pub const WORK_LOG: &str = "A work log";

// The second opinion.
pub const SECOND_TRIES: &str = "A second goblin tries it";
pub const NOTHING_BROKEN: &str = "A second goblin found nothing broken.";
pub const ONE_PROBLEM: &str = "A second goblin found 1 problem. It went back for repair.";
pub const FOUND: &str = "A second goblin found";
pub const PROBLEMS: &str = "problems. They went back for repair.";
pub const ONE_SMALL_THING: &str = "1 small thing is for later.";
pub const SMALL_THINGS: &str = "small things are for later.";
pub const REVIEW_UNFINISHED: &str = "A second goblin looked at it, but could not finish.";

// Sounds.
pub const SOUNDS: &str = "Sounds";
pub const PLAY: &str = "Play";
pub const PAUSE: &str = "Pause";
pub const AUDIO_READY: &str = "Audio ready";
pub const NO_AUDIO_DEVICE: &str = "No audio device";
pub const CANNOT_PLAY: &str = "This sound cannot be played";

// Settings and tools.
pub const CLAUDE_CODE: &str = "Claude Code";
pub const CODEX: &str = "Codex";
pub const NOT_INSTALLED: &str = "Not installed";
pub const CHECKING: &str = "Checking…";

// No agent tool.
pub const NO_AGENT_TOOL: &str = "No agent tool installed";
pub const NEEDS_AGENT_TOOL: &str = "Install one, then open Jam Goblin again.";

/// Shown on every action that needs agents (Decide, Send).
pub const NEEDS_AGENTS: &str = "Available when agents are connected";

// Game setup and web builds.
pub const BUILD_TOOLS: &str = "Game tools";
pub const GIT: &str = "Git";
pub const RUST: &str = "Rust and web tools";
pub const LINKER: &str = "System build tools";
pub const OUTDATED: &str = "Update needed";
pub const BLOCKED_TOOL: &str = "Needs attention";
pub const ACCEPT_INSTALL: &str = "Accept licence and install";
pub const BUILD_LICENCE: &str = "Read the Visual Studio Build Tools licence";
pub const CHECK_TOOLS: &str = "Check again";
pub const TOOL_DOWNLOAD: &str = "Downloading Rust";
pub const TOOL_LINKER: &str = "Setting up system build tools";
pub const TOOL_RUST: &str = "Setting up Rust and web tools";
pub const INSTALLING: &str = "Installing game tools…";
pub const TOOLS_READY: &str = "All game tools are ready.";
pub const INSTALL_HINT: &str = "Install the missing game tools.";
pub const COPY_COMMAND: &str = "Copy command";
pub const LINUX_HELP: &str =
    "If the system prompt does not appear, run this command in a terminal.";
pub const SANDBOX: &str = "Agent sandbox";
pub const PROTECTED: &str = "Agents run in a sandbox";
pub const UNPROTECTED: &str = "Agents are not sandboxed on this computer";

pub fn disk_usage(tools: u64, builds: u64) -> String {
    fn size(bytes: u64) -> String {
        match bytes {
            0..1_000 => format!("{bytes} B"),
            1_000..1_000_000 => format!("{} KB", bytes / 1_000),
            1_000_000..1_000_000_000 => format!("{} MB", bytes / 1_000_000),
            _ => format!("{}.{} GB", bytes / 1_000_000_000, bytes / 100_000_000 % 10),
        }
    }
    format!("Tools {} · Builds {}", size(tools), size(builds))
}

pub const INSTALL: &str = "Install";
pub const RETRY_INSTALL: &str = "Try again";
pub const CHECK_MANUALLY: &str = "Follow the instructions above, then check again.";
pub const CHOOSE_FOLDER: &str = "Choose folder";
pub const PLAY_WEB: &str = "Play in browser";

// Producer and workers.
pub const ITEMS_WAITING: &str = "items need you";
pub const WRITE_ACCESS: &str = "Write access";
pub const NEW_DEPENDENCIES: &str = "New dependencies";
pub const DELETED_FILES: &str = "Files to delete";
pub const ACCESS_SCOPE: &str = "Allow this run to write to the listed files once.";
pub const CHANGE_SCOPE: &str =
    "Allow once adds these changes to your game. Deny keeps them separate.";
pub const ALLOW_ONCE: &str = "Allow once";
pub const DENY: &str = "Deny";

// Who works, in the bar of a game.
pub const WORKS: &str = "works";
pub const GAME_BUILDS: &str = "The game builds";
pub const NOBODY_WORKS_NOW: &str = "Nobody works now";
pub const NOTHING_WAITS: &str = "Nothing waits for you";
pub const THING_WAITS: &str = "thing waits for you";
pub const THINGS_WAIT: &str = "things wait for you";

// The Play screen.
pub const PARTS: &str = "Parts";
pub const FROM_THE_START: &str = "From the start";
pub const SHOW_TOUCHES: &str = "Show touches";
pub const HIDE_TOUCHES: &str = "Hide touches";
pub const SMALL_PHONE: &str = "Small phone";
pub const LARGE_PHONE: &str = "Large phone";
pub const MOUSE_IS_FINGER: &str = "The mouse is your finger.";
pub const KEYS_GO_THERE: &str = "Your keys and the mouse go to the game.";
pub const CLICK_FOR_KEYS: &str = "Click the game to use your keys there.";
pub const TRY_IT: &str = "Try it";
pub const STOP_AND_POINT: &str = "Stop and point";
pub const POINT_KEY: &str = "N";
pub const PLAY_ON: &str = "Play on";
pub const POINT_AT: &str = "Point at anything";
pub const POINT_AT_TEXT: &str = "Click it in the game, or take its name here.";
/// The name of a place with no thing.
pub const HERE: &str = "Here";
pub const WHAT_HERE: &str = "What do you want?";
pub const CANCEL: &str = "Cancel";
pub const SEND_TO_PEC: &str = "Send to Pec";
pub const THE_BAR: &str = "Go back in this game";
pub const GOBLINS_BUILD: &str = "The goblins build your game";
pub const GOBLINS_BUILD_TEXT: &str = "The first time takes some minutes.";
pub const GAME_NOT_BUILT: &str = "The goblins could not build the game";
pub const GAME_NOT_STARTED: &str = "The game does not start";
pub const GAME_CRASHED: &str = "The game stopped";
pub const GAME_HUNG: &str = "The game does not answer";
pub const GAME_SAFE: &str = "Your game is safe. Start it again, or tell Pec what you did.";
pub const FIRST_VERSION: &str = "First version";
pub const NEXT_VERSION: &str = "Next";
pub const THEN_VERSION: &str = "Then";
pub const IS_DONE: &str = "Done";
pub const NOTES_WITH_PEC: &str = "Notes with Pec";
pub const TELL_PEC: &str = "Tell Pec what to change";
pub const PEC_WORKS: &str = "Pec works on an answer…";
pub const SHOW_ME: &str = "Show me";
pub const TRY_AGAIN: &str = "Try again";

// Behind the scenes.
pub const GOBLINS: &str = "Goblins";
pub const NO_JOBS: &str = "No goblin worked here yet";
pub const NO_JOBS_TEXT: &str = "When they start, you see here what they say and do.";
pub const PEC_ASKED: &str = "Pec asked for this";
pub const WORKS_NOW: &str = "Works now";
pub const WAITS_NOW: &str = "Waits for you";
pub const STANDS_STILL: &str = "Stands still";
pub const DID_NOT_WORK: &str = "Did not work";
pub const YOU_STOPPED_IT: &str = "You stopped it";
pub const GOES_ON: &str = "The work goes on";
pub const TOOL_LIMIT: &str = "The agent tool has a limit.";
pub const YOU_ALLOWED: &str = "You allowed it once";
pub const YOU_DENIED: &str = "You said no";
pub const NO_ANSWER_YET: &str = "No answer yet…";
pub const NO_WORDS_BACK: &str = "It worked, with no words.";
pub const DID_COMMAND: &str = "Runs";
pub const DID_LOOK: &str = "Reads";
pub const DID_CHANGE: &str = "Changes";
pub const DID_SEARCH: &str = "Looks for";
pub const DID_WEB: &str = "On the web";
pub const DID_SAVE: &str = "Saves";
pub const DID_CHECK: &str = "Checks";
pub const DID_TASK: &str = "Makes a task";
pub const DID_NOTE: &str = "Writes a note";
pub const DID_ASK: &str = "Asks you";
pub const DID_FINISH: &str = "Is done";
pub const DID_CARD: &str = "Writes the card";

// A question, and what stands still.
pub const PICK_AND_PLAY: &str = "Pick one and play it. Nothing is final.";
pub const PEC_LIKES_IT: &str = "I like this one.";
pub const USE_THIS: &str = "Use this one";
pub const ANOTHER_WAY: &str = "Or tell me another way";
pub const TRY_EACH: &str = "Try each one here";
pub const STILL_BREAKS: &str = "I tried and it still breaks.";
pub const STUCK_TEXT: &str = "The version that you play is safe. Tell me more, or I leave it out.";
pub const LEAVE_OUT: &str = "Leave it out";
pub const GOBLIN_WORKS: &str = "A goblin works on it now.";
pub const SEE_WORK: &str = "See the work";
pub const STOP_IT: &str = "Stop it";
pub const NOBODY_WORKS: &str = "Nobody works now.";
pub const START_AGAIN_AT: &str = "The goblins start again at";
pub const START_NOW: &str = "Start now";
pub const YOU_STOPPED: &str = "You stopped";
pub const THEY_REST: &str = "The goblins rest.";
pub const THEY_REST_TEXT: &str = "You told them to stop. You can play, and the game waits.";
pub const LET_THEM_WORK: &str = "Let them work";
pub const NOBODY_THINKS: &str = "Nobody can think for the goblins yet.";
pub const NEEDS_ONE_TOOL: &str = "They need Claude Code or Codex on this computer.";
pub const NO_WEB_VERSION: &str = "I could not make the version for the browser.";
pub const FILES_BROKEN: &str = "files of the studio are broken.";
pub const CANNOT_READ_IT: &str = "I cannot read this file, so I cannot work with it.";
pub const CANNOT_READ_THEM: &str = "I cannot read them, so I cannot work with them.";
pub const REPAIR: &str = "Repair it";
pub const REPAIR_THESE: &str = "Repair these files of the studio, please:";
pub const LET_CODE_LOOK: &str = "Let Code look";

pub fn go_back_or_look(version: u32) -> String {
    format!("Go back to version {version}, or let Code look at it.")
}

// Parts.
pub const MADE_OF: &str = "What the game is made of";
pub const EVERYTHING: &str = "Everything";
pub const PICTURES: &str = "Pictures";
pub const NO_PARTS: &str = "No parts yet";
pub const NO_PARTS_TEXT: &str = "The goblins put the pictures and the sounds of your game here.";
pub const PICTURE: &str = "Picture";
pub const SOUND: &str = "Sound";
pub const MUSIC: &str = "Music";
pub const BY: &str = "by";
pub const ONLY_FOR_NOW: &str = "Only for now. The goblins replace it.";
pub const MAY_YOU_USE: &str = "May you use this?";
pub const YOU_SAID_NO: &str = "You said no. Change it?";
pub const ONE_PART_ASKS: &str = "One part has no answer about its rights.";
pub const PARTS_ASK: &str = "parts have no answer about their rights.";
pub const ANSWER_TO_SHARE: &str = "You can share the game after you answer.";
pub const ANSWER_NOW: &str = "Answer now";
pub const MAY_YOU_SELL: &str = "may you use it in a game that you sell?";
pub const MAY_YOU_SELL_TEXT: &str = "Say yes when you made it, or when its owner lets you.";
pub const YES: &str = "Yes";
pub const ONE_PART_LOST: &str = "One part cannot be in a game that you sell.";
pub const PARTS_LOST: &str = "parts cannot be in a game that you sell.";
pub const PEC_CAN_MAKE_NEW: &str = "Pec can make a new one.";
pub const ASK_PEC: &str = "Ask Pec";
pub const MAKE_NEW_PARTS: &str = "These parts cannot be sold. Make new ones, please:";

// Settings.
pub const BACK: &str = "Back";
pub const WHO_THINKS: &str = "Who thinks for the goblins";
pub const WHO_THINKS_TEXT: &str = "The goblins use the AI tool that you already pay for.";
pub const IN_USE: &str = "Ready. In use now.";
pub const READY_TO_USE: &str = "Ready. Click to use it.";
pub const LOG_IN_TO_USE: &str = "Log in to use it";
pub const FINISH_LOGIN: &str = "Finish the login in your browser";
pub const NOT_HERE: &str = "Not on this computer. See how to install it.";
pub const OTHER_TOOLS: &str = "An API key or OpenRouter: in a later version.";
pub const GOBLINS_WORK_NOW: &str = "Goblins work when the app is open";
pub const GOBLINS_WORK_TEXT: &str = "They stop when you close it, and go on when you come back.";
pub const LOOK_AND_SOUND: &str = "Look and sound";
pub const LIGHT: &str = "Light";
pub const LIGHT_TEXT: &str = "Day has pink walls. Night has plum walls.";
pub const DAY: &str = "Day";
pub const NIGHT: &str = "Night";
pub const LIKE_THE_COMPUTER: &str = "Like the computer";
pub const GAME_SOUND: &str = "Sound of the game";
pub const GAME_SOUND_TEXT: &str = "Turn it off to play in silence.";
pub const ON: &str = "On";
pub const OFF: &str = "Off";
pub const GOBLINS_IN_GAME: &str = "Goblins in the game";
pub const GOBLINS_IN_GAME_TEXT: &str = "Turn them off to see only your game.";
pub const SHOW: &str = "Show";
pub const HIDE: &str = "Hide";
pub const MOVEMENT: &str = "Movement";
pub const MOVEMENT_TEXT: &str = "With less movement, the goblins stand still.";
pub const FULL: &str = "Full";
pub const LESS: &str = "Less";

// Before and now.
pub const USE_THIS_VERSION: &str = "Use this version";
pub const SEE_WHAT_CHANGED: &str = "See what changed";
pub const KEEP_IT: &str = "Keep it";
pub const GO_BACK: &str = "Go back";
pub const BEFORE: &str = "Before";
pub const NOW: &str = "Now";
pub const CLOSE: &str = "Close";
pub const PLAY_AGAIN: &str = "Play again";
pub const SAME_TOUCHES: &str = "Same touches in both";
pub const YOUR_RUN_FROM: &str = "Your run from";
pub const TO: &str = "to";
pub const NOBODY_PLAYS: &str = "Nobody touches the game";
pub const RUN_IS_OVER: &str = "The run ends here";
pub const GOBLINS_FETCH: &str = "The goblins fetch both versions";
pub const NOTHING_TO_SEE: &str = "The goblins cannot show both versions";
pub const ALSO_LEAVE: &str = "“Go back” also takes out";
pub const IS_READY: &str = "is ready.";
pub const VERSION: &str = "Version";
pub const YOU_KEPT: &str = "You kept";
pub const YOU_WENT_BACK: &str = "You went back from";

// While you were away.
pub const AWAY: &str = "While you were away";
pub const ONE_IS_READY: &str = "One thing is ready.";
pub const THINGS_ARE_READY: &str = "things are ready.";
pub const YOU_DECIDED: &str = "You looked at all of it.";
pub const PLAY_THE_GAME: &str = "Play the game";
pub const YOU_KEPT_IT: &str = "You kept it";
pub const NOT_IN_THE_GAME: &str = "Not in the game any more";

// The shelf.
pub const YOUR_GAMES: &str = "Your games";
pub const NEW_GAME: &str = "New game";
pub const SHELF_EMPTY: &str = "The first jar is empty. Fill it with an idea.";
pub const SHELF_TEXT: &str = "Take a jar and play. The goblins go on with their work.";
pub const HAS_NEW: &str = "has a new version. You can play while the goblins work.";
pub const HAS_NEWS: &str = "has new versions. You can play while the goblins work.";
pub const WAITS_FOR_YOU: &str = "waits for your answer.";
pub const NEW_VERSION: &str = "New version ready";
pub const WAITS: &str = "Waits for you";
pub const GOBLINS_WORK: &str = "The goblins work on it";
pub const NO_VERSION: &str = "No version yet";
pub const READY_TO_PLAY: &str = "Ready to play";
pub const NEW: &str = "new";

// A new game.
pub const WHAT_GAME: &str = "What is your game?";
pub const WHAT_GAME_TEXT: &str =
    "One idea is enough. Pec says back the game that you mean, and you change what is not right.";
pub const YOUR_IDEA: &str = "Your idea";
pub const IDEA_EXAMPLE: &str = "A tiny rocket brings the mail to small planets…";
pub const TELL_THE_IDEA: &str = "Tell Pec";
pub const WHERE_PLAY: &str = "Where do people play it?";
pub const CHOOSE_WHERE: &str = "Choose where people play it.";
pub const IS_UPRIGHT: &str = "An upright game, for one finger or the mouse.";
pub const IS_WIDE: &str = "A wide game, for keys and the mouse.";
pub const IPHONE: &str = "iPhone";
pub const ANDROID: &str = "Android";
pub const MAC: &str = "Mac";
pub const WINDOWS: &str = "Windows";
pub const LINUX: &str = "Linux";
pub const BROWSER: &str = "Browser";
pub const IS_THIS_YOUR_GAME: &str = "Is this your game?";
pub const WHAT_I_UNDERSTOOD: &str = "What I understood";
pub const PEC_READS: &str = "Pec reads your idea…";
pub const PEC_CHANGES: &str = "Pec changes the card…";
pub const PEC_ASKS: &str = "Pec has a question";
pub const CARD_COMES: &str = "The card of your game comes here in a moment.";
pub const PEC_IS_SILENT: &str = "Pec did not answer.";
pub const THE_NAME: &str = "The name";
pub const YOU_ARE: &str = "You are";
pub const YOU_DO: &str = "You do";
pub const YOU_WIN: &str = "You win";
pub const IT_FEELS: &str = "It feels";
pub const YOU_PLAY_IT: &str = "You play it";
pub const CHANGE: &str = "Change";
pub const DONE_CHANGE: &str = "Done";
pub const NOT_RIGHT: &str = "Answer me, or tell me what to change";
pub const MAKE_IT: &str = "Make it";
pub const MAKE_IT_TEXT: &str = "Simple shapes come first. You can change all of it later.";
pub const GOES_IN: &str = "It goes in";
pub const OTHER_FOLDER: &str = "Other folder";
pub const NEW_IDEA: &str = "Start again";
pub const ONE_MOMENT: &str = "One moment…";

// The first minutes of a game.
pub const PEC_PLANS: &str = "Pec plans the first version";
pub const FIRST_COMES: &str = "The goblins make the first version";
pub const FIRST_PART: &str = "You have nothing to do now. The first thing that you can play comes here, often after about 15 minutes.";
pub const PEC_PLANS_TEXT: &str = "You have nothing to do now. The goblins start after that.";
pub const PEC_WAITS: &str = "Pec waits for you";
pub const PEC_WAITS_TEXT: &str = "Look at the notes on the right.";
pub const NEEDS_TOOLS: &str = "The goblins need their game tools first";
pub const NEEDS_TOOLS_TEXT: &str = "Jam Goblin installs them for you. It takes some minutes.";
pub const GET_TOOLS: &str = "Get the tools";

#[cfg(test)]
mod tests {
    const BANNED: &[&str] = &["issue", "gate", "ledger", "commit", "merge", "branch"];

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
