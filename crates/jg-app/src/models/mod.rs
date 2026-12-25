//! The app state that views read. Only `ServiceClient` events and user actions change it.

pub mod chat;
pub mod compare;
pub mod log;
pub mod project;
pub mod run;
pub mod shelf;
pub mod stage;
pub mod toolchain;
pub mod tools;

use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{App, AppContext as _, Context, Entity, Task};
use jg_protocol::jg_domain::card::CardLine;
use jg_protocol::jg_domain::common::{DecisionId, ProjectId, RelPath, RunId, TaskId};
use jg_protocol::jg_domain::event::AskAnswer;
use jg_protocol::jg_domain::project::Target;
use jg_protocol::jg_domain::snapshot::LogRef;
use jg_protocol::{CommandBody, GAME_IN_USE, NewNote, PlayBuild, PushEvent, ReplyBody, WebBuild};

use crate::app_settings::AppSettings;
use crate::clock::AnimationClock;
use crate::models::project::ProjectModel;
use crate::models::shelf::ShelfModel;
use crate::models::toolchain::ToolchainModel;
use crate::models::tools::ToolsModel;
use crate::preview::Preview;
use crate::service_client::{ClientEvent, DataSource, Failure, ServiceClient, reply_body};
use crate::views::Screen;
use crate::words;

/// How often the app tries to open a game that another service still holds.
const IN_USE_GAP: Duration = Duration::from_secs(2);
/// The run of Pec starts in this time.
const START_GAP: Duration = Duration::from_secs(8);
/// The lines of a log in one answer of the service. A frame holds them all.
const PAGE: u32 = 400;
/// How often the shelf asks what is new.
const LOOK_GAP: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    Connecting,
    Connected,
    Reconnecting,
    Failed(Failure),
}

/// A problem that replaces the whole window with one message and one action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorScreen {
    DamagedInstall,
    NewerFormat,
}

pub struct AppState {
    pub screen: Screen,
    /// Where the way back from Settings goes.
    from: Screen,
    pub connection: Connection,
    pub project: Option<Entity<ProjectModel>>,
    pub tools: ToolsModel,
    pub toolchain: ToolchainModel,
    pub notice: Option<String>,
    /// When the director last asked Pec for something. The run of Pec starts a moment later.
    asked: Option<Instant>,
    /// The message that the service refused. The notes show it again.
    pub unsent: Option<String>,
    pub error: Option<ErrorScreen>,
    /// The games on the shelf, from `look_at_games`.
    pub shelf: ShelfModel,
    /// `start_idea` or `make_game` waits for the service.
    pub creating: bool,
    pub clock: AnimationClock,
    pub settings: AppSettings,
    /// Where `settings` is saved. `None` in tests.
    pub config_folder: Option<PathBuf>,
    pub source: Rc<dyn DataSource>,
    client: Option<ServiceClient>,
    /// The project opened last, until its first snapshot arrives.
    opening: Option<ProjectId>,
    /// The project whose changes the service sends.
    subscribed: Option<ProjectId>,
    /// The folder of `project`, or of the project that opens now.
    pub path: Option<PathBuf>,
    looks: Task<()>,
    /// The web server of the last `play`.
    preview: Option<Preview>,
}

impl AppState {
    pub fn new(clock: AnimationClock, settings: AppSettings, source: Rc<dyn DataSource>) -> Self {
        Self {
            screen: Screen::default(),
            from: Screen::Shelf,
            connection: Connection::Connecting,
            project: None,
            tools: ToolsModel::default(),
            toolchain: ToolchainModel::default(),
            notice: None,
            asked: None,
            unsent: None,
            error: None,
            shelf: ShelfModel::default(),
            creating: false,
            clock,
            settings,
            config_folder: None,
            source,
            client: None,
            opening: None,
            subscribed: None,
            path: None,
            looks: Task::ready(()),
            preview: None,
        }
    }

    #[must_use]
    pub fn with_client(mut self, client: ServiceClient, config_folder: PathBuf) -> Self {
        self.client = Some(client);
        self.config_folder = Some(config_folder);
        self
    }

    pub fn show(&mut self, screen: Screen, cx: &mut Context<Self>) {
        if self.screen != Screen::Settings {
            self.from = self.screen;
        }
        self.screen = screen;
        self.load_for_screen(cx);
        if screen == Screen::Shelf {
            self.look_at_games(cx);
        }
        cx.notify();
    }

    /// Leaves Settings.
    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        self.show(self.from, cx);
    }

    pub fn change_settings(
        &mut self,
        change: impl FnOnce(&mut AppSettings),
        cx: &mut Context<Self>,
    ) {
        let light = self.settings.light;
        change(&mut self.settings);
        if self.settings.light != light {
            crate::theme::set_light(self.settings.light, cx);
        }
        self.save_settings();
        cx.notify();
    }

    /// How many things wait for the director's answer in the notes.
    pub fn waits(&self, cx: &App) -> usize {
        let project = self.project.as_ref();
        let waits = project.map_or(0, |project| project.read(cx).waits().len());
        waits + usize::from(self.tools.none_found())
    }

    /// What waits for the director's answer, in one line. The files of the game wait in Parts.
    pub fn waits_text(&self, cx: &App) -> Option<String> {
        if self.tools.none_found() {
            return Some(words::NO_AGENT_TOOL.to_owned());
        }
        let mut waits = self.project.as_ref()?.read(cx).waits();
        match waits.len() {
            0 => None,
            1 => waits.pop(),
            count => Some(format!("{count} {}", words::ITEMS_WAITING)),
        }
    }

    /// Reads the part of the logs that the snapshot does not hold.
    fn load_for_screen(&self, cx: &mut Context<Self>) {
        match self.screen {
            Screen::Play | Screen::NewGame => self.load_chat_history(cx),
            Screen::Goblins => self.load_job(cx),
            _ => {}
        }
    }

    /// Shows the conversation of a job. `None`: of who works now.
    pub fn show_job(&mut self, log: Option<LogRef>, cx: &mut Context<Self>) {
        if let Some(project) = &self.project {
            project.update(cx, |project, _| project.open_job(log));
        }
        self.show(Screen::Goblins, cx);
    }

    /// For tests and screens that start from a loaded project.
    pub fn set_project(&mut self, project: ProjectModel, cx: &mut Context<Self>) {
        self.connection = Connection::Connected;
        self.project = Some(cx.new(|_| project));
        self.load_for_screen(cx);
        cx.notify();
    }

    pub fn on_event(&mut self, event: ClientEvent, cx: &mut Context<Self>) {
        match event {
            ClientEvent::Connected => self.connection = Connection::Connected,
            ClientEvent::Reconnecting => {
                self.connection = Connection::Reconnecting;
                // A build stops with its service. A new connection sends the state again.
                if let Some(project) = &self.project {
                    project.update(cx, |project, _| {
                        project.web_build = None;
                        project.play_build = None;
                        project.old_builds.clear();
                        // The lines of this time are only in the file.
                        if let Some(open) = &mut project.open_log {
                            open.loaded = false;
                        }
                    });
                }
            }
            ClientEvent::Failed(failure) => {
                self.connection = Connection::Failed(failure);
                self.error = Some(ErrorScreen::DamagedInstall);
            }
            ClientEvent::Push(push) => self.on_push(*push, cx),
        }
        cx.notify();
    }

    fn on_push(&mut self, push: PushEvent, cx: &mut Context<Self>) {
        match push {
            PushEvent::Snapshot { project, snapshot } => match &self.project {
                Some(model) if model.read(cx).id == project => {
                    model.update(cx, |model, cx| {
                        model.apply_snapshot(*snapshot);
                        cx.notify();
                    });
                    self.load_for_screen(cx);
                }
                _ if self.opening.as_ref() == Some(&project) => {
                    self.opening = None;
                    self.project =
                        Some(cx.new(|_| ProjectModel::from_snapshot(project, *snapshot)));
                    self.load_for_screen(cx);
                }
                _ => {}
            },
            PushEvent::RunEvent {
                project,
                log,
                index,
                line,
            } => self.update_project(&project, cx, |model| {
                model.apply_run_event(&log, index, &line);
            }),
            PushEvent::ReplayRestart { project } => {
                self.update_project(&project, cx, ProjectModel::restart);
            }
            PushEvent::WebBuild { project, build } => {
                self.update_project(&project, cx, |model| model.web_build = Some(build));
            }
            PushEvent::PlayBuild {
                project,
                version,
                build,
            } => self.update_project(&project, cx, |model| match version {
                None => model.play_build = Some(build),
                Some(number) => {
                    model.old_builds.insert(number, build);
                }
            }),
            PushEvent::RuntimeStatus { .. } | PushEvent::AgentTools { .. } => {
                self.tools.apply(&push);
            }
            PushEvent::ServiceNotice { text } => self.notice = Some(text),
            PushEvent::Toolchain(_) | PushEvent::InstallProgress { .. } => {
                self.toolchain.apply(&push);
            }
        }
    }

    fn update_project(
        &self,
        id: &ProjectId,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut ProjectModel),
    ) {
        if let Some(model) = &self.project
            && model.read(cx).id == *id
        {
            model.update(cx, |model, cx| {
                change(model);
                cx.notify();
            });
        }
    }

    /// The open project, when it is a game: not when it is an idea.
    pub fn game(&self) -> Option<&Entity<ProjectModel>> {
        self.project.as_ref().filter(|_| !self.has_idea())
    }

    /// The open project is an idea that is not a game yet.
    pub fn has_idea(&self) -> bool {
        self.settings.draft.is_some() && self.settings.draft == self.path
    }

    /// Plays a game from the shelf.
    pub fn play_game(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.path.as_ref() != Some(&path) || self.project.is_none() {
            self.open(path, cx);
        }
        self.show(Screen::Play, cx);
    }

    /// Goes on with the idea that waits, or starts at an empty one.
    pub fn new_game(&mut self, cx: &mut Context<Self>) {
        if let Some(draft) = self.settings.draft.clone()
            && !self.has_idea()
        {
            self.open(draft, cx);
        }
        self.show(Screen::NewGame, cx);
    }

    /// Lets go of the idea. The service deletes it when the next one starts.
    pub fn drop_idea(&mut self, cx: &mut Context<Self>) {
        if self.has_idea() {
            self.close();
        }
        self.settings.draft = None;
        self.save_settings();
        cx.notify();
    }

    /// Gives the director's idea to Pec. The card arrives in the snapshot of the draft. A failure
    /// shows as the notice.
    pub fn start_idea(&mut self, idea: String, targets: Vec<Target>, cx: &mut Context<Self>) {
        let body = CommandBody::StartIdea { idea, targets };
        self.make(body, Screen::NewGame, cx);
    }

    /// Changes where people play the game of the idea. A refusal shows as the notice.
    pub fn change_targets(&self, targets: Vec<Target>, cx: &mut Context<Self>) {
        let body = |project| CommandBody::ChangeTargets { project, targets };
        self.submit(body, cx);
    }

    /// Pec has the words of the director, and did not start to work yet.
    pub fn just_asked(&self) -> bool {
        self.asked.is_some_and(|asked| asked.elapsed() < START_GAP)
    }

    /// Changes one line of the card, with no agent. A refusal shows as the notice.
    pub fn change_card(&self, line: CardLine, text: String, cx: &mut Context<Self>) {
        let body = |project| CommandBody::ChangeCard {
            project,
            line,
            text,
        };
        self.submit(body, cx);
    }

    /// The director agrees to the card: the idea becomes a game. A failure shows as the notice.
    pub fn make_game(&mut self, cx: &mut Context<Self>) {
        let Some(project) = self.project.as_ref().filter(|_| self.has_idea()) else {
            return;
        };
        let body = CommandBody::MakeGame {
            draft: project.read(cx).id.clone(),
            parent: self.settings.games_folder(),
        };
        self.make(body, Screen::Play, cx);
    }

    /// Makes a draft or a game, opens it and shows it.
    fn make(&mut self, body: CommandBody, screen: Screen, cx: &mut Context<Self>) {
        let Some(client) = self.client.clone().filter(|_| !self.creating) else {
            return;
        };
        self.creating = true;
        self.notice = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let made = reply_body(client.command(body).await);
            let _ = this.update(cx, |this, cx| {
                this.creating = false;
                match made {
                    Ok(ReplyBody::Created { path, .. }) => {
                        this.asked = Some(Instant::now());
                        this.settings.draft = (screen == Screen::NewGame).then(|| path.clone());
                        this.open(path, cx);
                        this.show(screen, cx);
                    }
                    Ok(_) => {}
                    Err(reason) => this.notice = Some(reason),
                }
                cx.notify();
            });
            cx.background_executor().timer(START_GAP).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    /// Asks what is new in each game, now and again while the shelf shows.
    fn look_at_games(&mut self, cx: &mut Context<Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        self.looks = cx.spawn(async move |this, cx| {
            loop {
                let Ok(games) = this.read_with(cx, |this, _| this.settings.recent.clone()) else {
                    return;
                };
                for path in games {
                    let body = CommandBody::Glance { path: path.clone() };
                    let glance = match reply_body(client.command(body).await) {
                        Ok(ReplyBody::Glance(glance)) => Some(*glance),
                        _ => None,
                    };
                    let looks = this.update(cx, |this, cx| {
                        this.shelf.set(&path, glance, &this.settings.recent);
                        cx.notify();
                        this.screen == Screen::Shelf
                    });
                    if !looks.unwrap_or(false) {
                        return;
                    }
                }
                cx.background_executor().timer(LOOK_GAP).await;
            }
        });
    }

    /// The director plays the newest version, so it is not new any more.
    pub fn played(&mut self, cx: &App) {
        if let (Some(path), Some(project)) = (&self.path, &self.project) {
            let versions = project.read(cx).versions_made();
            let game = path.to_string_lossy().into_owned();
            if self.settings.played.insert(game, versions) != Some(versions) {
                self.save_settings();
            }
        }
    }

    /// Lets go of the open project. The service goes on with its work.
    fn close(&mut self) {
        self.path = None;
        self.opening = None;
        if let (Some(project), Some(client)) = (self.subscribed.take(), self.client.clone()) {
            // Without this, a second `Subscribe` sends no snapshot.
            client.send(CommandBody::Unsubscribe { project });
        }
        self.project = None;
    }

    /// Opens a project and subscribes to it. The project shows when its first snapshot arrives.
    pub fn open(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let path = std::path::absolute(&path).unwrap_or(path);
        self.close();
        self.path = Some(path.clone());
        cx.spawn(async move |this, cx| {
            let mut waited = false;
            let project = loop {
                let body = CommandBody::OpenProject { path: path.clone() };
                match reply_body(client.command(body).await) {
                    Ok(ReplyBody::Opened { project }) => break project,
                    Ok(_) => return,
                    Err(reason) => {
                        // After an update, the older service first finishes its run.
                        let waits = reason == GAME_IN_USE;
                        let told = this.update(cx, |this, cx| {
                            let here = this.path.as_ref() == Some(&path);
                            if here {
                                this.open_failed(&reason, cx);
                            }
                            here
                        });
                        if !waits || !told.unwrap_or(false) {
                            return;
                        }
                        waited = true;
                        cx.background_executor().timer(IN_USE_GAP).await;
                    }
                }
            };
            let _ = this.update(cx, |this, cx| {
                // The director went to another game in the meantime.
                if this.path.as_ref() != Some(&path) {
                    return;
                }
                if waited {
                    this.notice = None;
                }
                this.opening = Some(project.clone());
                this.subscribed = Some(project.clone());
                if !this.has_idea() {
                    this.settings.add_recent(&path);
                }
                this.save_settings();
                client.send(CommandBody::Subscribe { project });
                cx.notify();
            });
        })
        .detach();
    }

    /// Builds the open project's `main` for the web. The state arrives in
    /// `ProjectModel::web_build`. An error is the service's reason: no build started.
    pub fn build_web(&self, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        self.project_command(
            |project| CommandBody::Export {
                project,
                target: Target::Web,
            },
            cx,
        )
    }

    /// Asks for the program of a version for the stage, or of the game as it is now. It arrives in
    /// `ProjectModel::build`. An error is the service's reason.
    pub fn ask_play(
        &self,
        version: Option<u32>,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), String>> {
        if let Some(project) = &self.project {
            // An old reason is not the answer to this ask.
            project.update(cx, |project, _| {
                let failed = |build: &PlayBuild| matches!(build, PlayBuild::Failed { .. });
                project.play_build.take_if(|build| failed(build));
                project.old_builds.retain(|_, build| !failed(build));
            });
        }
        self.project_command(|project| CommandBody::Play { project, version }, cx)
    }

    /// The director likes a version. A refusal shows as the notice.
    pub fn keep_version(&self, version: u32, cx: &mut Context<Self>) {
        self.submit(|project| CommandBody::KeepVersion { project, version }, cx);
    }

    /// Gives the game the files of a version. The task gives true when the game has them. A refusal
    /// shows as the notice.
    pub fn go_to_version(&self, version: u32, cx: &mut Context<Self>) -> Task<bool> {
        let body = |project| CommandBody::GoToVersion { project, version };
        let answer = self.project_command(body, cx);
        cx.spawn(async move |this, cx| {
            let answer = answer.await;
            let moved = answer.is_ok();
            let _ = this.update(cx, |this, cx| {
                match answer {
                    // The program of `main` was the one of another version.
                    Ok(()) => {
                        if let Some(project) = &this.project {
                            project.update(cx, |project, _| project.play_build = None);
                        }
                    }
                    Err(reason) => this.notice = Some(reason),
                }
                cx.notify();
            });
            moved
        })
    }

    /// Opens the ready web build in the browser. Does nothing when no build is ready.
    pub fn play(&mut self, cx: &mut Context<Self>) {
        let Some(WebBuild::Ready { folder, .. }) = self
            .project
            .as_ref()
            .and_then(|project| project.read(cx).web_build.clone())
        else {
            return;
        };
        if !self.preview.as_ref().is_some_and(|p| p.serves(&folder)) {
            match Preview::start(&folder) {
                Ok(preview) => self.preview = Some(preview),
                Err(error) => {
                    self.notice = Some(error.to_string());
                    cx.notify();
                    return;
                }
            }
        }
        if let Some(preview) = &self.preview {
            cx.open_url(&preview.url);
        }
    }

    /// Sends the director's message to the producer. The message and the answer arrive in the chat.
    /// A refusal shows as the notice, and `unsent` holds the text.
    pub fn send_chat(&self, text: String, cx: &mut Context<Self>) {
        self.send_note(text, None, cx);
    }

    /// The message with what the director points at.
    pub fn send_note(&self, text: String, note: Option<Box<NewNote>>, cx: &mut Context<Self>) {
        let unsent = text.clone();
        let body = |project| CommandBody::SendChat {
            project,
            text,
            note,
        };
        let answer = self.project_command(body, cx);
        cx.spawn(async move |this, cx| {
            if let Err(reason) = answer.await {
                let _ = this.update(cx, |this, cx| {
                    this.notice = Some(reason);
                    this.unsent = Some(unsent);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// The producer can hear the director.
    pub fn can_send(&self) -> bool {
        self.connection == Connection::Connected
            && self.project.is_some()
            && !self.tools.none_found()
    }

    /// Makes the director's choice: `choice` is the label of an option. The new snapshot shows it,
    /// and the producer goes on with it. A refusal shows as the notice.
    pub fn decide(&self, decision: DecisionId, choice: String, cx: &mut Context<Self>) {
        let body = |project| CommandBody::Decide {
            project,
            decision,
            choice,
        };
        self.submit(body, cx);
    }

    /// Answers the open ask of a run (`ProjectModel::open_asks`). The run goes on with the answer.
    pub fn answer_ask(&self, run: RunId, ask: String, answer: AskAnswer, cx: &mut Context<Self>) {
        let body = |project| CommandBody::AnswerAsk {
            project,
            run,
            ask,
            answer,
        };
        self.submit(body, cx);
    }

    /// Stops a working run. It stays paused until `resume_run`.
    pub fn stop_run(&self, run: RunId, cx: &mut Context<Self>) {
        self.submit(|project| CommandBody::StopRun { project, run }, cx);
    }

    /// A paused or failed run goes on, as soon as the worker is free.
    pub fn resume_run(&self, run: RunId, cx: &mut Context<Self>) {
        self.submit(|project| CommandBody::ResumeRun { project, run }, cx);
    }

    /// The game goes on without what a task makes. Pec hears it.
    pub fn leave_out(&self, task: TaskId, cx: &mut Context<Self>) {
        self.submit(|project| CommandBody::LeaveOut { project, task }, cx);
    }

    /// The director says if they may use and sell a file of the game.
    pub fn answer_rights(&self, media: RelPath, yours: bool, cx: &mut Context<Self>) {
        let body = |project| CommandBody::AnswerRights {
            project,
            media,
            yours,
        };
        self.submit(body, cx);
    }

    /// The goblins of every game rest, or work again. `ToolsModel::rests` changes with the push.
    pub fn rest(&self, rests: bool, cx: &mut Context<Self>) {
        let answer = self.command(CommandBody::Rest { rests }, cx);
        Self::show_refusal(answer, cx);
    }

    /// The app quits: the runs pause, and the next start goes on with them. This is no `Task`,
    /// because GPUI runs no tasks during a quit.
    pub fn pause_all(&self) -> impl Future<Output = ()> + use<> {
        let client = self.client.clone();
        async move {
            if let Some(client) = client {
                client.command(CommandBody::PauseAll).await;
            }
        }
    }

    /// Sends a command about the open project, and shows a refusal as the notice.
    fn submit(&self, body: impl FnOnce(ProjectId) -> CommandBody, cx: &mut Context<Self>) {
        Self::show_refusal(self.project_command(body, cx), cx);
    }

    fn show_refusal(answer: Task<Result<(), String>>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            if let Err(reason) = answer.await {
                let _ = this.update(cx, |this, cx| {
                    this.notice = Some(reason);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn project_command(
        &self,
        body: impl FnOnce(ProjectId) -> CommandBody,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), String>> {
        let Some(project) = &self.project else {
            return Task::ready(Err("no project is open".to_owned()));
        };
        self.command(body(project.read(cx).id.clone()), cx)
    }

    /// Chooses the agent tool of every new session. `ToolsModel::uses` changes with the push. An
    /// error is the service's reason.
    pub fn use_agent(&self, runtime: &str, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        let runtime = runtime.to_owned();
        self.command(CommandBody::UseAgent { runtime }, cx)
    }

    /// Starts the login of an agent tool in the browser, or starts it again.
    /// `ToolsModel::login` has its state. A login that fails is a notice.
    pub fn log_in(&self, runtime: &str, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        let runtime = runtime.to_owned();
        self.command(CommandBody::LogIn { runtime }, cx)
    }

    /// Asks the service to check the toolchain again. The new status arrives as a push.
    pub fn check_toolchain(&self, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        self.command(CommandBody::CheckToolchain, cx)
    }

    /// Installs every toolchain part that is not ready. On Windows, when the linker is missing,
    /// the director must accept the Visual Studio Build Tools licence first. The progress arrives
    /// as pushes. An error is the service's reason.
    pub fn install_toolchain(
        &self,
        accept_build_tools_licence: bool,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), String>> {
        let body = CommandBody::InstallToolchain {
            accept_build_tools_licence,
        };
        self.command(body, cx)
    }

    fn command(&self, body: CommandBody, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        let Some(client) = self.client.clone() else {
            return Task::ready(Err("the service is not connected".to_owned()));
        };
        cx.spawn(async move |_, _| reply_body(client.command(body).await).map(|_| ()))
    }

    fn open_failed(&mut self, reason: &str, cx: &mut Context<Self>) {
        if self.has_idea() {
            // The idea is gone, so the screen is empty for a new one.
            self.settings.draft = None;
            self.path = None;
            self.save_settings();
            cx.notify();
            return;
        }
        // The store's text for `NewerSchema` asks to update Jam Goblin.
        if reason.contains("schema version") {
            self.error = Some(ErrorScreen::NewerFormat);
        } else {
            self.notice = Some(format!("{}: {reason}", words::OPEN_FAILED));
            if self.project.is_none() {
                self.show(Screen::Shelf, cx);
            }
        }
        cx.notify();
    }

    pub fn save_settings(&self) {
        if let Some(folder) = &self.config_folder
            && let Err(error) = self.settings.save(folder)
        {
            eprintln!("jamgoblin: cannot save the settings: {error}");
        }
    }

    /// Reads the whole log of the open job, once.
    fn load_job(&self, cx: &mut Context<Self>) {
        let Some(project) = self.project.clone() else {
            return;
        };
        let job = project.update(cx, |project, _| {
            if project.open_log.is_none() {
                project.open_job(None);
            }
            let open = project.open_log.as_ref().filter(|open| !open.loaded)?;
            let end = project.job(&open.log)?.cursor.lines;
            Some((project.id.clone(), open.log.clone(), end))
        });
        let Some((id, log, end)) = job else {
            return;
        };
        let source = Rc::clone(&self.source);
        cx.spawn(async move |this, cx| {
            let mut lines = Vec::new();
            for from in (0..end).step_by(PAGE as usize) {
                match source.read_log(&id, &log, from, PAGE.min(end - from)).await {
                    Ok(page) => lines.extend(page),
                    // The next snapshot tries again.
                    Err(_) => return,
                }
            }
            project.update(cx, |project, _| {
                let open = project.open_log.as_mut();
                if let Some(open) = open.filter(|open| open.log == log && !open.loaded) {
                    open.set_lines(lines);
                }
            });
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    /// Loads the producer chat's history once, with `ReadLog`: the newest day and the one before.
    pub fn load_chat_history(&self, cx: &mut Context<Self>) {
        let Some(project) = self.project.clone() else {
            return;
        };
        let (id, log, end, before) = {
            let model = project.read(cx);
            let Some(chat) = model.chat.as_ref().filter(|chat| !chat.loaded) else {
                return;
            };
            let before = model.chat_before().filter(|_| chat.before.is_empty());
            let log = chat.cursor.log.clone();
            (model.id.clone(), log, chat.history_end, before.cloned())
        };
        let source = Rc::clone(&self.source);
        cx.spawn(async move |_, cx| {
            let before = match before {
                Some(cursor) => source
                    .read_log(&id, &cursor.log, 0, cursor.lines)
                    .await
                    .ok(),
                None => None,
            };
            let lines = source.read_log(&id, &log, 0, end).await.unwrap_or_default();
            project.update(cx, |model, cx| {
                if let Some(chat) = model.chat.as_mut().filter(|chat| !chat.loaded) {
                    if let Some(before) = before {
                        chat.set_before(&before);
                    }
                    chat.set_history(&lines);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}
