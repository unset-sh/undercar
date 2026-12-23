//! The three read-only calls over MCP. Each returns the text that the command line prints.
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
    graph::{self, Tags},
    report,
    snapshot::Snapshot,
};

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Target {
    /// PATH, PATH:START-END, PATH#function or a note's code. OWNER/NAME// in front names a connected repository.
    target: String,
    /// Another place. Shows the shortest way from the target to it, through calls and citations.
    to: Option<String>,
    /// Shows a small graph in DOT instead, with the calls around the target.
    #[serde(default)]
    dot: bool,
    /// Only links with these tags: a kind such as calls, tests or cites, a source such as note, or current, outdated or unchecked.
    #[serde(default)]
    tags: Vec<String>,
}

fn links(files: &Snapshot, t: &Target) -> undercar::Result<String> {
    let tags = Tags::parse(&t.tags)?;
    match (&t.to, t.dot) {
        (Some(to), _) => graph::way(files, &t.target, to, &tags),
        (None, true) => graph::near(files, &t.target, 1, &tags),
        (None, false) => report::links(files, &t.target, &tags),
    }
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
    call: &'static str,
    target: String,
    work: impl FnOnce(Snapshot) -> undercar::Result<String> + Send + 'static,
) -> CallToolResult {
    let start = std::time::Instant::now();
    let work = move || {
        let mut files = Snapshot::worktree().map_err(|e| e.to_string())?;
        connect::attach(&mut files).map_err(|e| e.to_string())?;
        work(files).map_err(|e| e.to_string())
    };
    // The agent can only correct an error that it sees, so errors are answers too.
    let done = tokio::task::spawn_blocking(work).await;
    let done =
        done.unwrap_or_else(|_| Err("Undercar failed. This is a bug in Undercar".to_owned()));
    // A reason can quote the question, which stays out of the log.
    let why = |why: &String| {
        if call == "search" {
            String::new()
        } else {
            why.clone()
        }
    };
    let result = done.as_ref().map(|_| true).map_err(why);
    undercar::log::call(
        call,
        &target,
        start,
        result.as_ref().copied().map_err(|w| &**w),
    );
    match done {
        Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
        Err(text) => CallToolResult::error(vec![ContentBlock::text(text)]),
    }
}

#[tool_router]
impl Server {
    /// Finds notes, documents and code about a question. Returns short excerpts with their paths. The command undercar read prints a file of a connected repository.
    #[tool(annotations(read_only_hint = true, open_world_hint = false))]
    async fn search(&self, Parameters(q): Parameters<Question>) -> CallToolResult {
        answer("search", String::new(), move |files| {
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

    /// Lists the decisions, tests and notes about a file, lines or function, what it links to, its last changes, and which tests run it or fail in it, and what lint or security tools found. Call it before you change a file.
    #[tool(annotations(read_only_hint = true, open_world_hint = false))]
    async fn links(&self, Parameters(t): Parameters<Target>) -> CallToolResult {
        answer("links", t.target.clone(), move |files| links(&files, &t)).await
    }

    /// Lists notes that your change made out of date, and broken links. Call it before you finish, with since.
    #[tool(annotations(read_only_hint = true, open_world_hint = false))]
    async fn check(&self, Parameters(s): Parameters<Since>) -> CallToolResult {
        answer("check", String::new(), move |files| {
            report::check_since(&files, s.since.as_deref()).map(|c| c.text)
        })
        .await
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
