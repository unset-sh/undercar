//! The five read-only calls over MCP. Each returns the text that the command line prints.
use rmcp::{
    ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, ContentBlock, ServerCapabilities, ServerConfig},
    schemars, tool, tool_handler, tool_router,
    transport::stdio,
};
use undercar::{
    connect,
    find::{self, Filter},
    report,
    snapshot::Snapshot,
};

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Target {
    /// PATH, PATH:START-END, PATH#function or a note's code. OWNER/NAME// in front names a connected repository.
    target: String,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Question {
    /// A question or words to look for.
    question: String,
    /// Only notes of this component, such as 02-03-01, or of a group, such as 02.
    component: Option<String>,
    /// Only this kind: code, document, or a note type such as design or 040.
    kind: Option<String>,
    /// Only notes with this status: current, proposed, historical or superseded.
    status: Option<String>,
    /// Only this repository, as OWNER/NAME.
    repository: Option<String>,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Since {
    /// Report only what is new since this commit or branch, such as origin/main.
    since: Option<String>,
}

#[derive(Clone)]
struct Server {
    router: ToolRouter<Self>,
}

#[tool_handler(router = self.router)]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_instructions(undercar::HABIT)
    }
}

/// Every call reads the files again, so an answer is never older than the last edit.
async fn answer(
    work: impl FnOnce(Snapshot) -> undercar::Result<String> + Send + 'static,
) -> CallToolResult {
    let work = move || {
        let mut files = Snapshot::worktree().map_err(|e| e.to_string())?;
        connect::attach(&mut files).map_err(|e| e.to_string())?;
        work(files).map_err(|e| e.to_string())
    };
    // The agent can only correct an error that it sees, so errors are answers too.
    let done = tokio::task::spawn_blocking(work).await;
    match done.unwrap_or_else(|_| Err("Undercar failed. This is a bug in Undercar".to_owned())) {
        Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
        Err(text) => CallToolResult::error(vec![ContentBlock::text(text)]),
    }
}

#[tool_router]
impl Server {
    /// Lists the topics this repository has notes on, and how many notes are out of date. Call it once, at the start.
    #[tool(annotations(read_only_hint = true, open_world_hint = false))]
    async fn overview(&self) -> CallToolResult {
        answer(|files| find::overview(&files)).await
    }

    /// Finds notes, documents and code about a question. Returns short excerpts. Use read for the full text.
    #[tool(annotations(read_only_hint = true, open_world_hint = false))]
    async fn search(&self, Parameters(q): Parameters<Question>) -> CallToolResult {
        answer(move |files| {
            let filter = Filter {
                component: q.component,
                kind: q.kind,
                status: q.status,
                repository: q.repository,
            };
            find::search(&files, &q.question, &filter)
        })
        .await
    }

    /// Returns a note, file, function or lines, with status and whether its citations still hold. PATH@COMMIT returns an old version.
    #[tool(annotations(read_only_hint = true, open_world_hint = false))]
    async fn read(&self, Parameters(t): Parameters<Target>) -> CallToolResult {
        answer(move |files| find::read(&files, &t.target)).await
    }

    /// Lists the decisions, tests and notes about a file, lines or function, and what it links to. Call it before you change a file.
    #[tool(annotations(read_only_hint = true, open_world_hint = false))]
    async fn links(&self, Parameters(t): Parameters<Target>) -> CallToolResult {
        answer(move |files| report::links(&files, &t.target)).await
    }

    /// Lists notes that your change made out of date, and broken links. Call it before you finish, with since.
    #[tool(annotations(read_only_hint = true, open_world_hint = false))]
    async fn check(&self, Parameters(s): Parameters<Since>) -> CallToolResult {
        answer(move |files| report::check_since(&files, s.since.as_deref()).map(|c| c.text)).await
    }
}

pub fn serve() -> undercar::Result<()> {
    let server = Server {
        router: Server::tool_router(),
    };
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let service = server.serve(stdio()).await?;
            service.waiting().await?;
            Ok(())
        })
}
