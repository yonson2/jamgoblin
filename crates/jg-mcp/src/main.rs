//! `jamgoblin-mcp`: gives an agent CLI the `jg` tools over stdio. It holds no state and knows no
//! tool: it lists what the service has for the run, and forwards each call to the run's socket.

use std::ffi::OsStr;

use anyhow::{Context as _, bail};
use interprocess::local_socket::GenericFilePath;
use interprocess::local_socket::tokio::Stream;
use interprocess::local_socket::tokio::prelude::*;
use jg_protocol::frame::{read_frame, write_frame};
use jg_protocol::{
    BUILD, ClientMessage, CommandBody, PROTOCOL_VERSION, ReplyBody, ReplyResult, ServiceMessage,
};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ListToolsResult,
    PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt as _};
use serde_json::Value;
use tokio::sync::Mutex;

/// The driver sets both for the agent CLI.
const SOCKET: &str = "JAMGOBLIN_SESSION_SOCKET";
const TOKEN: &str = "JAMGOBLIN_SESSION_TOKEN";

/// One command at a time: the lock covers the command and its reply.
struct Shim(Mutex<Stream>);

impl Shim {
    async fn connect(socket: &OsStr, token: String) -> anyhow::Result<Self> {
        let name = socket.to_fs_name::<GenericFilePath>()?;
        let stream = Stream::connect(name)
            .await
            .context("Jam Goblin does not answer")?;
        let hello = ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            client_build: BUILD.to_owned(),
            director_token: None,
            session_token: Some(token),
        };
        write_frame(&mut &stream, &hello).await?;
        match read_frame(&mut &stream).await? {
            Some(ServiceMessage::Welcome { .. }) => Ok(Self(Mutex::new(stream))),
            _ => bail!("Jam Goblin refused the session"),
        }
    }

    async fn ask(&self, body: CommandBody) -> Result<ReplyResult, ErrorData> {
        let lost = |_| ErrorData::internal_error("the run has ended", None);
        let stream = self.0.lock().await;
        let command = ClientMessage::Command { id: 0, body };
        write_frame(&mut &*stream, &command).await.map_err(lost)?;
        match read_frame(&mut &*stream).await.map_err(lost)? {
            Some(ServiceMessage::Reply { result, .. }) => Ok(result),
            _ => Err(ErrorData::internal_error("the run has ended", None)),
        }
    }
}

impl ServerHandler for Shim {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let ReplyResult::Ok(ReplyBody::Tools { tools }) = self.ask(CommandBody::JgTools).await?
        else {
            return Err(ErrorData::internal_error("unexpected reply", None));
        };
        let tools = tools.into_iter().map(|tool| {
            let schema = match tool.input_schema {
                Value::Object(schema) => schema,
                _ => serde_json::Map::new(),
            };
            Tool::new(tool.name, tool.description, schema)
        });
        Ok(ListToolsResult::with_all_items(tools.collect()))
    }

    /// A refusal is a tool error, so the agent reads the reason and can correct its call.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let call = CommandBody::JgCall {
            tool: request.name.into_owned(),
            args: Value::Object(request.arguments.unwrap_or_default()),
        };
        let text = |text: String| vec![ContentBlock::text(text)];
        let result = match self.ask(call).await? {
            ReplyResult::Ok(ReplyBody::Text { text: answer }) => {
                CallToolResult::success(text(answer))
            }
            ReplyResult::Ok(_) => CallToolResult::error(text("unexpected reply".to_owned())),
            ReplyResult::Rejected { reason: why } | ReplyResult::Error { message: why } => {
                CallToolResult::error(text(why))
            }
        };
        Ok(result.into())
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let socket = std::env::var_os(SOCKET).with_context(|| format!("{SOCKET} is not set"))?;
    let token = std::env::var(TOKEN).with_context(|| format!("{TOKEN} is not set"))?;
    let shim = Shim::connect(&socket, token).await?;
    shim.serve(rmcp::transport::stdio())
        .await?
        .waiting()
        .await?;
    Ok(())
}
