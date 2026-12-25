//! One connection: the handshake, then commands in and replies and push events out.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use interprocess::local_socket::tokio::Stream;
use jg_domain::common::ProjectId;
use jg_domain::project::Target;
use jg_protocol::frame::{read_frame, write_frame};
use jg_protocol::{
    BUILD, ClientMessage, CommandBody, PROTOCOL_VERSION, PushEvent, ReplyBody, ReplyResult,
    ServiceMessage,
};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, mpsc};
use tokio::task::JoinHandle;

use crate::Service;
use crate::agents;
use crate::builds;
use crate::plays;
use crate::producer;
use crate::projects::{LoadedProject, rejected};
use crate::rights;
use crate::scheduler;
use crate::versions;

const HELLO_TIMEOUT: Duration = Duration::from_secs(2);
const OUTBOX: usize = 256;

struct Session {
    service: Arc<Service>,
    out: mpsc::Sender<ServiceMessage>,
    forwarders: HashMap<ProjectId, JoinHandle<()>>,
}

pub async fn serve(stream: Stream, service: Arc<Service>) {
    let _app = service.app();
    // `&Stream` reads and writes, so the writer task shares the stream.
    let stream = Arc::new(stream);
    let mut reader = &*stream;

    match tokio::time::timeout(HELLO_TIMEOUT, read_frame(&mut reader)).await {
        Ok(Ok(Some(ClientMessage::Hello {
            protocol_version,
            client_build,
            director_token,
            ..
        }))) => {
            if protocol_version != PROTOCOL_VERSION {
                tracing::info!(protocol_version, client_build, "protocol version mismatch");
                let mismatch = ServiceMessage::VersionMismatch {
                    expected: PROTOCOL_VERSION,
                };
                let _ = write_frame(&mut reader, &mismatch).await;
                return;
            }
            // An agent has a socket of its own (`agent_socket`), so only the app connects here.
            if director_token.as_deref() != Some(service.director_token.as_str()) {
                tracing::warn!(client_build, "Hello without the director token; closing");
                return;
            }
            tracing::info!(client_build, "client connected");
        }
        Ok(Ok(Some(ClientMessage::Command { .. }))) => {
            tracing::warn!("a command before Hello; closing");
            return;
        }
        Ok(Ok(None)) => return,
        Ok(Err(error)) => {
            tracing::warn!(%error, "bad Hello; closing");
            return;
        }
        Err(_) => {
            tracing::warn!("no Hello within 2 s; closing");
            return;
        }
    }

    let (out, mut outbox) = mpsc::channel::<ServiceMessage>(OUTBOX);
    let writer_stream = Arc::clone(&stream);
    let writer_task = tokio::spawn(async move {
        let mut writer = &*writer_stream;
        while let Some(message) = outbox.recv().await {
            if let Err(error) = write_frame(&mut writer, &message).await {
                tracing::info!(%error, "write failed; closing");
                break;
            }
        }
    });
    let mut session = Session {
        service,
        out,
        forwarders: HashMap::new(),
    };
    // Subscribed before the status is sent, so no change is lost in between.
    let pushes = session.service.pushes.subscribe();
    let mut greeted = true;
    for message in greeting(&session.service) {
        greeted = greeted && session.out.send(message).await.is_ok();
    }
    let service_pushes = tokio::spawn(forward_service(
        Arc::clone(&session.service),
        pushes,
        session.out.clone(),
    ));
    if greeted {
        loop {
            match read_frame(&mut reader).await {
                Ok(Some(ClientMessage::Command { id, body })) => {
                    let result = session.handle(body).await;
                    let reply = ServiceMessage::Reply { id, result };
                    if session.out.send(reply).await.is_err() {
                        break;
                    }
                }
                Ok(Some(ClientMessage::Hello { .. })) => tracing::warn!("a second Hello; ignored"),
                Ok(None) => break,
                Err(error) => {
                    tracing::warn!(%error, "bad frame; closing");
                    break;
                }
            }
        }
    }
    for forwarder in session.forwarders.values() {
        forwarder.abort();
    }
    service_pushes.abort();
    writer_task.abort();
    tracing::info!("client disconnected");
}

/// What every client gets first.
fn greeting(service: &Service) -> Vec<ServiceMessage> {
    let mut messages = vec![ServiceMessage::Welcome {
        protocol_version: PROTOCOL_VERSION,
        service_build: BUILD.to_owned(),
    }];
    messages.extend(
        service
            .agents
            .pushes()
            .into_iter()
            .map(ServiceMessage::Push),
    );
    let toolchain = service.toolchain.status();
    if !toolchain.parts.is_empty() {
        messages.push(ServiceMessage::Push(PushEvent::Toolchain(toolchain)));
    }
    messages
}

impl Session {
    #[expect(clippy::too_many_lines, reason = "one short arm for each command")]
    async fn handle(&mut self, body: CommandBody) -> ReplyResult {
        match body {
            CommandBody::OpenProject { path } => {
                let reply = self.service.projects.open(path).await;
                if let ReplyResult::Ok(ReplyBody::Opened { project }) = &reply {
                    self.go_on(project);
                }
                reply
            }
            CommandBody::StartIdea { idea, targets } => {
                producer::start_idea(&self.service, &idea, targets).await
            }
            CommandBody::ChangeTargets { project, targets } => match self.project(&project) {
                Ok(draft) => producer::change_targets(&draft, targets).await,
                Err(rejected) => rejected,
            },
            CommandBody::ChangeCard {
                project,
                line,
                text,
            } => match self.project(&project) {
                Ok(draft) => producer::change_card(&draft, line, text).await,
                Err(rejected) => rejected,
            },
            CommandBody::MakeGame { draft, parent } => match self.project(&draft) {
                Ok(draft) => producer::make_game(&self.service, &draft, parent).await,
                Err(rejected) => rejected,
            },
            CommandBody::Glance { path } => self.service.projects.glance(path).await,
            CommandBody::Export { project, target } => match self.project(&project) {
                Ok(loaded) if target == Target::Web => {
                    builds::start_web_build(&self.service, &loaded)
                }
                Ok(_) => rejected("Jam Goblin can only build for the web for now"),
                Err(rejected) => rejected,
            },
            CommandBody::Play { project, version } => match self.project(&project) {
                Ok(loaded) => plays::play(&self.service, &loaded, version).await,
                Err(rejected) => rejected,
            },
            CommandBody::KeepVersion { project, version } => match self.project(&project) {
                Ok(loaded) => versions::keep(&loaded, version).await,
                Err(rejected) => rejected,
            },
            CommandBody::GoToVersion { project, version } => match self.project(&project) {
                Ok(loaded) => versions::go(&self.service, &loaded, version).await,
                Err(rejected) => rejected,
            },
            CommandBody::Subscribe { project } => match self.project(&project) {
                Ok(loaded) => self.subscribe(loaded).await,
                Err(rejected) => rejected,
            },
            CommandBody::Unsubscribe { project } => {
                if let Some(forwarder) = self.forwarders.remove(&project) {
                    forwarder.abort();
                }
                ReplyResult::Ok(ReplyBody::Done)
            }
            CommandBody::ReadLog {
                project,
                log,
                from,
                max,
            } => match self.project(&project) {
                Ok(loaded) => loaded.read_log(log, from, max).await,
                Err(rejected) => rejected,
            },
            CommandBody::ReadBlob {
                project,
                path,
                offset,
                len,
            } => match self.project(&project) {
                Ok(loaded) => loaded.read_blob(path, offset, len).await,
                Err(rejected) => rejected,
            },
            CommandBody::SetArtwork { project, artwork } => match self.project(&project) {
                Ok(loaded) => loaded.set_artwork(artwork).await,
                Err(rejected) => rejected,
            },
            CommandBody::CheckToolchain => {
                self.service.toolchain.check().await;
                ReplyResult::Ok(ReplyBody::Done)
            }
            CommandBody::InstallToolchain {
                accept_build_tools_licence,
            } => {
                let guard = self.service.work();
                self.service
                    .toolchain
                    .start_install(accept_build_tools_licence, guard)
                    .await
            }
            CommandBody::UseAgent { runtime } => agents::choose(&self.service, &runtime),
            CommandBody::LogIn { runtime } => agents::log_in(&self.service, &runtime),
            CommandBody::SendChat {
                project,
                text,
                note,
            } => match self.project(&project) {
                Ok(loaded) => {
                    producer::send_chat(&self.service, &loaded, &text, note.map(|note| *note))
                }
                Err(rejected) => rejected,
            },
            CommandBody::Decide {
                project,
                decision,
                choice,
            } => match self.project(&project) {
                Ok(loaded) => producer::decide(&self.service, &loaded, decision, choice).await,
                Err(rejected) => rejected,
            },
            CommandBody::AnswerAsk {
                project,
                run,
                ask,
                answer,
            } => match self.project(&project) {
                Ok(loaded) => scheduler::answer_ask(&self.service, &loaded, run, ask, answer).await,
                Err(rejected) => rejected,
            },
            CommandBody::StopRun { project, run } => match self.project(&project) {
                Ok(loaded) => scheduler::stop_run(&loaded, &run),
                Err(rejected) => rejected,
            },
            CommandBody::ResumeRun { project, run } => match self.project(&project) {
                Ok(loaded) => scheduler::resume_run(&self.service, &loaded, run).await,
                Err(rejected) => rejected,
            },
            CommandBody::LeaveOut { project, task } => match self.project(&project) {
                Ok(loaded) => scheduler::leave_out(&self.service, &loaded, task).await,
                Err(rejected) => rejected,
            },
            CommandBody::AnswerRights {
                project,
                media,
                yours,
            } => match self.project(&project) {
                Ok(loaded) => rights::answer(&loaded, media, yours).await,
                Err(rejected) => rejected,
            },
            CommandBody::Rest { rests } => agents::rest(&self.service, rests),
            CommandBody::PauseAll => {
                self.service.pause_all();
                ReplyResult::Ok(ReplyBody::Done)
            }
            CommandBody::Approve { .. } => rejected("reviews come in a later version"),
            CommandBody::JgTools | CommandBody::JgCall { .. } => {
                rejected("only an agent uses the jg tools")
            }
        }
    }

    /// The work that an earlier service, or a quit, left in the game.
    fn go_on(&self, project: &ProjectId) {
        if let Some(project) = self.service.projects.get(project) {
            scheduler::start(&self.service, &project);
            producer::go_on(&self.service, &project);
        }
    }

    fn project(&self, id: &ProjectId) -> Result<Arc<LoadedProject>, ReplyResult> {
        self.service
            .projects
            .get(id)
            .ok_or_else(|| rejected("the project is not open"))
    }

    /// Subscribes to the broadcast first, so no change is lost between the snapshot and the events.
    async fn subscribe(&mut self, project: Arc<LoadedProject>) -> ReplyResult {
        if self.forwarders.contains_key(&project.id) {
            return ReplyResult::Ok(ReplyBody::Done);
        }
        let events = project.events.subscribe();
        // The snapshot in memory does not have the log lines that the service wrote itself.
        project.reload_now().await;
        if self
            .out
            .send(ServiceMessage::Push(project.client_snapshot()))
            .await
            .is_err()
        {
            return rejected("the connection is closed");
        }
        for build in project.builds() {
            if self.out.send(ServiceMessage::Push(build)).await.is_err() {
                return rejected("the connection is closed");
            }
        }
        project.start_replay();
        let forwarder = tokio::spawn(forward(Arc::clone(&project), events, self.out.clone()));
        self.forwarders.insert(project.id.clone(), forwarder);
        ReplyResult::Ok(ReplyBody::Done)
    }
}

/// Sends a project's events to one client. After `Lagged`, a fresh snapshot replaces the lost events.
async fn forward(
    project: Arc<LoadedProject>,
    mut events: broadcast::Receiver<PushEvent>,
    out: mpsc::Sender<ServiceMessage>,
) {
    loop {
        let event = match events.recv().await {
            Ok(event) => event,
            Err(RecvError::Lagged(missed)) => {
                tracing::warn!(
                    missed,
                    project = project.id.as_str(),
                    "client lagged; sending a snapshot"
                );
                for build in project.builds() {
                    if out.send(ServiceMessage::Push(build)).await.is_err() {
                        return;
                    }
                }
                project.reload_now().await;
                project.client_snapshot()
            }
            Err(RecvError::Closed) => return,
        };
        if out.send(ServiceMessage::Push(event)).await.is_err() {
            return;
        }
    }
}

/// Sends the service's own pushes to one client. After `Lagged`, the toolchain status replaces
/// the lost events.
async fn forward_service(
    service: Arc<Service>,
    mut events: broadcast::Receiver<PushEvent>,
    out: mpsc::Sender<ServiceMessage>,
) {
    loop {
        let event = match events.recv().await {
            Ok(event) => event,
            Err(RecvError::Lagged(missed)) => {
                tracing::warn!(missed, "client lagged; sending the toolchain status");
                PushEvent::Toolchain(service.toolchain.status())
            }
            Err(RecvError::Closed) => return,
        };
        if out.send(ServiceMessage::Push(event)).await.is_err() {
            return;
        }
    }
}
