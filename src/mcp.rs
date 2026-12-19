use crate::notes::refs::{self, Query};
use clap::ArgMatches;
use rmcp::{
    ErrorData, ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::CallToolResult,
    schemars, tool, tool_handler, tool_router,
    transport::stdio,
};
use std::sync::Arc;

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Search {
    question: String,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Read {
    id: String,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Range {
    start: usize,
    end: usize,
}

#[derive(Clone)]
struct Server {
    args: Arc<ArgMatches>,
    router: ToolRouter<Self>,
}

#[tool_handler(router = self.router)]
impl ServerHandler for Server {}

#[tool_router]
impl Server {
    /// Search the approved Git snapshot for evidence about one development question.
    #[tool(annotations(read_only_hint = true))]
    async fn search(
        &self,
        Parameters(input): Parameters<Search>,
    ) -> Result<CallToolResult, ErrorData> {
        if input.question.trim().is_empty() {
            return Err(ErrorData::invalid_params("Expected a question", None));
        }
        self.query(None, Some(input.question)).await
    }

    /// Read a current note by stable ID and include its direct links.
    #[tool(annotations(read_only_hint = true))]
    async fn read(&self, Parameters(input): Parameters<Read>) -> Result<CallToolResult, ErrorData> {
        if !crate::is_id(&input.id) {
            return Err(ErrorData::invalid_params("Expected a note ID", None));
        }
        self.query(Some(input.id), None).await
    }

    /// Use a current note ID to inspect its cited code in the approved file at the annotation commit.
    /// Prefer this over another search when verifying a note’s implementation.
    #[tool(annotations(read_only_hint = true))]
    async fn refs_from(
        &self,
        Parameters(input): Parameters<Read>,
    ) -> Result<CallToolResult, ErrorData> {
        self.references(Query::From(input.id)).await
    }

    /// Find current notes overlapping inclusive one-based lines in the approved file at the annotation commit.
    /// To inspect the code behind a relevant note, pass its ID to refs_from.
    #[tool(annotations(read_only_hint = true))]
    async fn refs_at(
        &self,
        Parameters(input): Parameters<Range>,
    ) -> Result<CallToolResult, ErrorData> {
        self.references(Query::At([input.start, input.end])).await
    }
}

impl Server {
    async fn references(&self, query: Query) -> Result<CallToolResult, ErrorData> {
        self.run(move |args| {
            let path = args.get_one::<String>("refs-code")?;
            refs::lookup(args, path, query).ok()
        })
        .await
    }

    async fn query(
        &self,
        id: Option<String>,
        question: Option<String>,
    ) -> Result<CallToolResult, ErrorData> {
        self.run(move |args| {
            let mut row = None;
            crate::retrieve(args, id.as_deref(), question.as_deref().into_iter(), |v| {
                row = Some(v)
            })
            .ok()?;
            row
        })
        .await
    }

    async fn run(
        &self,
        work: impl FnOnce(&ArgMatches) -> Option<serde_json::Value> + Send + 'static,
    ) -> Result<CallToolResult, ErrorData> {
        let args = Arc::clone(&self.args);
        // Git and Tantivy are synchronous. Keep their errors local to the worker.
        let row = tokio::task::spawn_blocking(move || work(&args))
            .await
            .ok()
            .flatten();
        row.map(CallToolResult::structured)
            .ok_or_else(|| ErrorData::internal_error("Retrieval failed", None))
    }
}

pub fn serve(args: ArgMatches) -> crate::Result<()> {
    let mut router = Server::tool_router();
    if let Some(path) = args.get_one::<String>("refs-code") {
        let pin = args.get_one::<String>("code-commit").unwrap();
        if !crate::valid_commit(pin) || crate::read_blob(pin, path, true).is_err() {
            return Err("invalid MCP reference scope".into());
        }
    } else {
        router.disable_route("refs_from");
        router.disable_route("refs_at");
    }
    let server = Server {
        args: Arc::new(args),
        router,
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
