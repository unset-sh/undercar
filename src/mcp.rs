use clap::ArgMatches;
use rmcp::{
    ErrorData, ServiceExt, handler::server::wrapper::Parameters, model::CallToolResult, schemars,
    tool, tool_router, transport::stdio,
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

#[derive(Clone)]
struct Server(Arc<ArgMatches>);

#[tool_router(server_handler)]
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
}

impl Server {
    async fn query(
        &self,
        id: Option<String>,
        question: Option<String>,
    ) -> Result<CallToolResult, ErrorData> {
        let args = Arc::clone(&self.0);
        // Git and Tantivy are synchronous. Keep their errors local to the worker.
        let row = tokio::task::spawn_blocking(move || {
            let mut row = None;
            crate::retrieve(&args, id.as_deref(), question.as_deref().into_iter(), |v| {
                row = Some(v)
            })
            .ok()?;
            row
        })
        .await
        .ok()
        .flatten();
        row.map(CallToolResult::structured)
            .ok_or_else(|| ErrorData::internal_error("Retrieval failed", None))
    }
}

pub fn serve(args: ArgMatches) -> crate::Result<()> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let service = Server(Arc::new(args)).serve(stdio()).await?;
            service.waiting().await?;
            Ok(())
        })
}
