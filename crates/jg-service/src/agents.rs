//! Which agent tool works. The director chooses it. Jam Goblin never changes to another vendor by
//! itself. Codex has its own login here, in `<data>/codex`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use jg_domain::common::DateTime;
use jg_drivers::{CLAUDE_CODE, CODEX, Runtime, codex};
use jg_protocol::{Login, PushEvent, ReplyBody, ReplyResult};
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;
use tokio::task::JoinHandle;

use crate::Service;
use crate::projects::rejected;
use crate::runtime::Found;

/// How long the director gets on the login page.
const LOGIN_LIMIT: Duration = Duration::from_secs(600);
/// How hard every goblin thinks (owner, 2026-12-25). The model is the default of the director's
/// account.
pub const EFFORT: &str = "high";

pub struct Agents {
    found: Vec<Found>,
    codex_home: PathBuf,
    /// Holds the runtime id of the director's choice.
    choice_file: PathBuf,
    /// Exists while the goblins rest.
    rest_file: PathBuf,
    state: Mutex<State>,
}

struct State {
    choice: Option<String>,
    codex: Login,
    /// The login that waits for the director.
    waiting: Option<JoinHandle<()>>,
}

/// The agent tool of the next session.
#[derive(Clone, Debug)]
pub struct Agent {
    pub id: &'static str,
    pub program: PathBuf,
    pub version: Option<String>,
    pub runtime: Runtime,
}

/// Jam Goblin's own Codex home.
pub fn codex_home(data: &Path) -> PathBuf {
    data.join("codex")
}

impl Agents {
    pub async fn new(found: Vec<Found>, data: &Path) -> Self {
        let codex_home = codex_home(data);
        let choice_file = data.join("agent-tool");
        let rest_file = data.join("rest");
        let choice = fs::read_to_string(&choice_file).ok();
        let agents = Self {
            found,
            codex_home,
            choice_file,
            rest_file,
            state: Mutex::new(State {
                choice: choice.map(|id| id.trim().to_owned()),
                codex: Login::Out,
                waiting: None,
            }),
        };
        let login = agents.codex_login().await;
        agents.state().codex = login;
        agents
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn codex_login(&self) -> Login {
        match self.program(CODEX) {
            Some(program) if codex::is_logged_in(program, &self.codex_home).await => Login::In,
            _ => Login::Out,
        }
    }

    fn program(&self, id: &str) -> Option<&Path> {
        let found = self.found.iter().find(|found| found.runtime == id)?;
        found.program.as_deref()
    }

    fn agent(&self, found: &Found, state: &State) -> Option<Agent> {
        let runtime = match found.runtime {
            CLAUDE_CODE => Runtime::ClaudeCode,
            CODEX if state.codex == Login::In => Runtime::Codex {
                home: self.codex_home.clone(),
            },
            _ => return None,
        };
        Some(Agent {
            id: found.runtime,
            program: found.program.clone()?,
            version: found.version.clone(),
            runtime,
        })
    }

    /// The director's choice. Without a choice, the first tool that can work.
    pub fn current(&self) -> Option<Agent> {
        let state = self.state();
        let mut usable = self.found.iter().filter_map(|f| self.agent(f, &state));
        match &state.choice {
            Some(choice) => usable.find(|agent| agent.id == choice),
            None => usable.next(),
        }
    }

    /// When the director made the choice. A limit from before it was the other tool's.
    pub fn chosen_at(&self) -> Option<DateTime> {
        let saved = fs::metadata(&self.choice_file).ok()?;
        saved.modified().ok().map(DateTime::from)
    }

    /// What every client gets after `Welcome`.
    pub fn pushes(&self) -> Vec<PushEvent> {
        let mut pushes: Vec<_> = self.found.iter().map(Found::push).collect();
        pushes.push(self.status());
        pushes
    }

    fn status(&self) -> PushEvent {
        let uses = self.current().map(|agent| agent.id.to_owned());
        let mut logins = BTreeMap::new();
        if self.program(CODEX).is_some() {
            logins.insert(CODEX.to_owned(), self.state().codex);
        }
        let rests = self.rests();
        PushEvent::AgentTools {
            uses,
            logins,
            rests,
        }
    }

    /// The director let the goblins rest, also after a new start.
    pub fn rests(&self) -> bool {
        self.rest_file.exists()
    }

    fn choose(&self, id: &str) {
        if let Err(error) = fs::write(&self.choice_file, id) {
            tracing::warn!(%error, "cannot save the choice of the agent tool");
        }
        self.state().choice = Some(id.to_owned());
    }
}

/// The director chooses the agent tool of every new session.
pub fn choose(service: &Service, id: &str) -> ReplyResult {
    let agents = &service.agents;
    let usable = {
        let state = agents.state();
        let mut found = agents.found.iter();
        found.any(|found| found.runtime == id && agents.agent(found, &state).is_some())
    };
    if !usable {
        return rejected("this agent tool is not installed, or you are not logged in to it");
    }
    agents.choose(id);
    changed(service);
    ReplyResult::Ok(ReplyBody::Done)
}

/// The goblins of every game rest, or work again.
pub fn rest(service: &Service, rests: bool) -> ReplyResult {
    let file = &service.agents.rest_file;
    let done = match rests {
        true => fs::write(file, ""),
        false if file.exists() => fs::remove_file(file),
        false => Ok(()),
    };
    if let Err(error) = done {
        return ReplyResult::Error {
            message: error.to_string(),
        };
    }
    let _ = service.pushes.send(service.agents.status());
    ReplyResult::Ok(ReplyBody::Done)
}

/// Returns when the tool, its login or the rest has changed.
pub async fn until_changed(pushes: &mut broadcast::Receiver<PushEvent>) {
    loop {
        match pushes.recv().await {
            Ok(PushEvent::AgentTools { .. }) => return,
            Ok(_) | Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => std::future::pending().await,
        }
    }
}

fn changed(service: &Service) {
    // The limit was the other subscription's.
    service.set_limit(None);
    let _ = service.pushes.send(service.agents.status());
}

/// Starts the login. The reply comes at once, and the result is a push. A second call starts
/// again, because the director can have closed the page.
pub fn log_in(service: &Arc<Service>, id: &str) -> ReplyResult {
    if id != CODEX {
        return rejected("this agent tool keeps its own login");
    }
    let Some(program) = service.agents.program(CODEX).map(Path::to_path_buf) else {
        return rejected("Codex is not installed");
    };
    let mut state = service.agents.state();
    let before = state.waiting.take();
    state.codex = Login::Waiting;
    let service = Arc::clone(service);
    let login = tokio::spawn(async move {
        if let Some(before) = before {
            before.abort();
            // Both would listen on the same port.
            let _ = before.await;
        }
        let _ = service.pushes.send(service.agents.status());
        let login = codex::log_in(&program, &service.agents.codex_home);
        let failed = match tokio::time::timeout(LOGIN_LIMIT, login).await {
            Ok(Ok(())) => None,
            Ok(Err(error)) => Some(format!("{error:#}")),
            Err(_) => Some("the Codex login took too long".to_owned()),
        };
        let login = service.agents.codex_login().await;
        service.agents.state().codex = login;
        if let Some(text) = failed {
            tracing::warn!(text, "no Codex login");
            let _ = service.pushes.send(PushEvent::ServiceNotice { text });
        } else if login == Login::In {
            // The director wants to work with it.
            service.agents.choose(CODEX);
        }
        changed(&service);
    });
    state.waiting = Some(login);
    ReplyResult::Ok(ReplyBody::Done)
}
