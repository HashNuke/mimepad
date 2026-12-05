use crate::notes::Repository;
use rmcp::{
    ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, Implementation, ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

#[derive(Clone)]
pub struct NotesServer {
    repo: Arc<Repository>,
    tool_router: ToolRouter<Self>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct CreateFolder {
    folder: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Prefix {
    folder_prefix: String,
}
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Create {
    folder: Option<String>,
    note_path: String,
    /// Display title. Defaults to the last component of notePath, including its extension.
    title: Option<String>,
    content: String,
}
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Read {
    folder: String,
    note_path: String,
    /// First line to return, starting at 1.
    offset: Option<usize>,
    /// Maximum number of lines, default through EOF.
    limit: Option<usize>,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Grep {
    folder: Option<String>,
    args: Vec<String>,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Edit {
    folder: String,
    patch: String,
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for NotesServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("mimepad", env!("CARGO_PKG_VERSION")))
    }
}

#[tool_router]
impl NotesServer {
    pub fn new(repo: Arc<Repository>) -> Self {
        Self {
            repo,
            tool_router: Self::tool_router(),
        }
    }

    async fn run(
        &self,
        action: impl FnOnce(&Repository) -> anyhow::Result<Value> + Send + 'static,
    ) -> Result<CallToolResult, String> {
        let repo = self.repo.clone();
        tokio::task::spawn_blocking(move || action(&repo))
            .await
            .map_err(|e| e.to_string())?
            .map(CallToolResult::structured)
            .map_err(|e| format!("{e:#}"))
    }

    #[tool(
        description = "Create an empty top-level folder. An existing name returns already_exists.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn create_folder(
        &self,
        Parameters(p): Parameters<CreateFolder>,
    ) -> Result<CallToolResult, String> {
        self.run(move |repo| repo.create_folder(&p.folder)).await
    }

    #[tool(
        description = "List top-level note folders.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn list_folders(&self) -> Result<CallToolResult, String> {
        self.run(|repo| Ok(json!({"folders":repo.folders("")?})))
            .await
    }
    #[tool(
        description = "List folders whose names begin with the supplied prefix.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn search_folders(
        &self,
        Parameters(p): Parameters<Prefix>,
    ) -> Result<CallToolResult, String> {
        self.run(move |repo| Ok(json!({"folders":repo.folders(&p.folder_prefix)?})))
            .await
    }
    #[tool(
        description = "Create a UTF-8 note at a folder-relative path. Folder defaults to general. An existing note returns already_exists.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn create_note(
        &self,
        Parameters(p): Parameters<Create>,
    ) -> Result<CallToolResult, String> {
        self.run(move |repo| {
            repo.create(
                p.folder.as_deref().unwrap_or("general"),
                &p.note_path,
                p.title.as_deref(),
                &p.content,
            )
        })
        .await
    }
    #[tool(
        description = "Read a note title and numbered content lines. Offset starts at 1. Omit limit to read through EOF. Returns createdAt and updatedAt in Unix milliseconds.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn read_note(&self, Parameters(p): Parameters<Read>) -> Result<CallToolResult, String> {
        self.run(move |repo| {
            repo.read(
                &p.folder,
                &p.note_path,
                p.offset.unwrap_or(1),
                p.limit.unwrap_or(usize::MAX),
            )
        })
        .await
    }
    #[tool(
        description = "Search titles and content. Every result includes the title. Title hits have kind=title and a null lineNumber. Search using rg syntax: [OPTIONS] PATTERN [PATH...]. Supports -F, -i, -g, -A, -B and -C. Defaults to one context line on each side. Omit folder to search all folders.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn grep_notes(&self, Parameters(p): Parameters<Grep>) -> Result<CallToolResult, String> {
        self.run(move |repo| crate::search::grep(repo, p.folder.as_deref(), p.args))
            .await
    }
    #[tool(
        description = "Apply a Codex-style *** Begin Patch / *** Update File: path / @@ / *** End Patch update to one note. Prefix context with space, removals with -, additions with +. Omit display line numbers. Each hunk must identify one passage.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            open_world_hint = false
        )
    )]
    async fn edit_note(&self, Parameters(p): Parameters<Edit>) -> Result<CallToolResult, String> {
        self.run(move |repo| repo.edit(&p.folder, &p.patch)).await
    }
}
