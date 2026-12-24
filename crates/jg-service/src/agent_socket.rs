//! The socket of one run. It takes only the `jg` tools, for that run. The run sandbox denies the
//! service's own socket, so an agent cannot reach the app's commands at all.

use std::io;
use std::path::Path;
use std::sync::Arc;

use interprocess::local_socket::tokio::{Listener, Stream};
use jg_protocol::frame::{read_frame, write_frame};
use jg_protocol::paths::SocketName;
use jg_protocol::{
    BUILD, ClientMessage, CommandBody, PROTOCOL_VERSION, ReplyBody, ReplyResult, ServiceMessage,
};
use tokio::task::JoinSet;

use crate::projects::rejected;
use crate::tools::{self, Run};
use crate::{socket, tokens};

/// Open while the run lives. Dropping it closes every connection, so a call after the end of the
/// run has no effect.
pub struct AgentSocket {
    pub name: SocketName,
    /// Another program of the same user can reach the socket, but does not know this.
    pub token: String,
    server: tokio::task::JoinHandle<()>,
}

impl AgentSocket {
    /// `folder` is a new folder in the run's temp folder, which the run sandbox allows.
    pub fn open(folder: &Path, run: Run) -> io::Result<Self> {
        let token = tokens::random()?;
        let name = if cfg!(windows) {
            SocketName::Pipe(format!(r"\\.\pipe\jamgoblin-run-{}", tokens::random()?))
        } else {
            SocketName::Unix(folder.join("jg.sock"))
        };
        let listener = socket::bind(&name)?;
        let server = tokio::spawn(serve(listener, token.clone(), Arc::new(run)));
        Ok(Self {
            name,
            token,
            server,
        })
    }
}

impl Drop for AgentSocket {
    fn drop(&mut self) {
        self.server.abort();
        socket::cleanup(&self.name);
    }
}

async fn serve(listener: Listener, token: String, run: Arc<Run>) {
    // Aborting this task drops the set, and that ends every connection.
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            accepted = socket::accept(&listener) => match accepted {
                Ok(stream) => {
                    connections.spawn(connection(stream, token.clone(), Arc::clone(&run)));
                }
                Err(error) => {
                    tracing::warn!(%error, "an agent socket failed");
                    return;
                }
            },
            Some(_) = connections.join_next() => {}
        }
    }
}

async fn connection(stream: Stream, token: String, run: Arc<Run>) {
    let mut stream = &stream;
    match read_frame(&mut stream).await {
        Ok(Some(ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            session_token: Some(sent),
            ..
        })) if sent == token => {}
        _ => {
            tracing::warn!("a bad Hello on an agent socket; closing");
            return;
        }
    }
    let welcome = ServiceMessage::Welcome {
        protocol_version: PROTOCOL_VERSION,
        service_build: BUILD.to_owned(),
    };
    if write_frame(&mut stream, &welcome).await.is_err() {
        return;
    }
    while let Ok(Some(ClientMessage::Command { id, body })) = read_frame(&mut stream).await {
        let result = answer(body, &run).await;
        let reply = ServiceMessage::Reply { id, result };
        if write_frame(&mut stream, &reply).await.is_err() {
            return;
        }
    }
}

async fn answer(body: CommandBody, run: &Arc<Run>) -> ReplyResult {
    match body {
        CommandBody::JgTools => ReplyResult::Ok(ReplyBody::Tools {
            tools: tools::list(run.role, run.project.draft),
        }),
        CommandBody::JgCall { tool, args } => {
            let run = Arc::clone(run);
            let called = tokio::task::spawn_blocking(move || tools::call(&run, &tool, args));
            called.await.unwrap_or_else(|error| ReplyResult::Error {
                message: error.to_string(),
            })
        }
        _ => rejected("an agent can only use the jg tools"),
    }
}

#[cfg(test)]
mod tests {
    use interprocess::local_socket::tokio::prelude::*;
    use interprocess::local_socket::{GenericFilePath, Name};
    use jg_domain::common::DecisionId;
    use jg_domain::event::Role;
    use serde_json::json;

    use super::*;

    async fn connect(socket: &SocketName, token: &str) -> Stream {
        let name: Name<'_> = match socket {
            SocketName::Unix(path) => path.as_os_str().to_fs_name::<GenericFilePath>(),
            SocketName::Pipe(pipe) => pipe.as_str().to_fs_name::<GenericFilePath>(),
        }
        .unwrap();
        let stream = Stream::connect(name).await.unwrap();
        let hello = ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            client_build: BUILD.to_owned(),
            director_token: None,
            session_token: Some(token.to_owned()),
        };
        write_frame(&mut &stream, &hello).await.unwrap();
        stream
    }

    async fn ask(stream: &Stream, body: CommandBody) -> ReplyResult {
        let command = ClientMessage::Command { id: 7, body };
        write_frame(&mut &*stream, &command).await.unwrap();
        match read_frame(&mut &*stream).await.unwrap() {
            Some(ServiceMessage::Reply { id: 7, result }) => result,
            other => panic!("{other:?}"),
        }
    }

    #[tokio::test]
    async fn an_agent_gets_its_tools_and_nothing_else() {
        let rig = tools::tests::rig(Role::Producer).await;
        let project = rig.run.project.id.clone();
        let folder = tempfile::tempdir().unwrap();
        let socket = AgentSocket::open(&folder.path().join("jg"), rig.run).unwrap();

        let stranger = connect(&socket.name, "wrong").await;
        let closed = read_frame::<_, ServiceMessage>(&mut &stranger).await;
        assert!(matches!(closed, Ok(None) | Err(_)), "{closed:?}");

        let agent = connect(&socket.name, &socket.token).await;
        let welcome = read_frame(&mut &agent).await.unwrap();
        assert!(matches!(welcome, Some(ServiceMessage::Welcome { .. })));
        let ReplyResult::Ok(ReplyBody::Tools { tools }) = ask(&agent, CommandBody::JgTools).await
        else {
            panic!("no tools");
        };
        assert!(tools.iter().any(|tool| tool.name == "propose_decision"));

        let call = CommandBody::JgCall {
            tool: "close_task".into(),
            args: json!({ "task": "0009", "reason": "x" }),
        };
        let reply = ask(&agent, call).await;
        assert!(
            matches!(&reply, ReplyResult::Rejected { reason } if reason.contains("no task 0009")),
            "{reply:?}"
        );
        let decide = CommandBody::Decide {
            project,
            decision: DecisionId(1),
            choice: "Mine".into(),
        };
        let reply = ask(&agent, decide).await;
        assert!(matches!(reply, ReplyResult::Rejected { .. }), "{reply:?}");

        drop(socket);
        let ended = read_frame::<_, ServiceMessage>(&mut &agent).await;
        assert!(matches!(ended, Ok(None) | Err(_)), "{ended:?}");
    }
}
