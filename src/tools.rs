use crate::library::drawings;
use base64::{Engine as _, engine::general_purpose::STANDARD};
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ImageUpload {
    data_base64: String,
    mime_type: String,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ImageUrl {
    url: String,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ImageRead {
    attachment_id: i64,
}
use crate::{codex::Codex, notes::Repository, opencode::OpenCode};
use anyhow::{Context, ensure};
use axum::http::request::Parts;
use rmcp::handler::server::tool::Extension;
use rmcp::{
    ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, Implementation, ServerCapabilities, ServerConfig},
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Clone)]
pub struct NotesServer {
    repo: Arc<Repository>,
    tool_router: ToolRouter<Self>,
    codex: Arc<Codex>,
    opencode: Arc<OpenCode>,
    projects_dir: Option<PathBuf>,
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
    /// Display title. Defaults to Untitled.
    title: Option<String>,
    content: String,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Read {
    note_id: i64,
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
    note_id: i64,
    patch: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ListThreads {
    agent: String,
    /// Limit results to this project path relative to projects_dir.
    project: Option<String>,
    cursor: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ReadThread {
    agent: String,
    /// Project path relative to projects_dir matching the thread's working directory.
    project: String,
    thread_id: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct CreateThread {
    agent: String,
    /// Existing project path relative to projects_dir, e.g. team/my-app. Required for every coding agent.
    project: String,
    message: String,
    /// OpenCode accepts provider/model-name or a bare OpenCode Go model name. Codex accepts a model ID.
    model: Option<String>,
    /// Reasoning level supported by the selected model, e.g. high. Omit for the backend default.
    reasoning_effort: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SendToThread {
    /// Wait for current work to finish before delivery. Defaults to steering an active turn.
    #[serde(default)]
    queue: bool,
    agent: String,
    thread_id: String,
    message: String,
    /// OpenCode accepts provider/model-name or a bare OpenCode Go model name. Codex accepts a model ID.
    model: Option<String>,
    /// Reasoning level for this follow-up, supported by the selected or current model.
    reasoning_effort: Option<String>,
}

enum Agent {
    Codex,
    OpenCode,
}

fn project_directory(root: Option<&Path>, project: &str) -> anyhow::Result<PathBuf> {
    let components = project.split('/');
    ensure!(
        !project.trim().is_empty()
            && !project.contains('\\')
            && components
                .clone()
                .all(|component| !matches!(component, "" | "." | "..")),
        "project must be a relative directory path with no empty, '.' or '..' components"
    );
    let root = root.context("configure projects_dir in MimePad to select a project")?;
    ensure!(root.is_absolute(), "projects_dir must be an absolute path");
    let root = root.canonicalize().context("resolve projects_dir")?;
    let mut dir = root.clone();
    for component in components {
        dir = dir
            .join(component)
            .canonicalize()
            .with_context(|| format!("resolve project {project}"))?;
        ensure!(
            dir.starts_with(&root),
            "expected an existing project directory inside projects_dir"
        );
    }
    ensure!(
        dir != root && dir.is_dir(),
        "expected an existing project directory inside projects_dir"
    );
    Ok(dir)
}

fn tool_meta(scope: &str) -> rmcp::model::MetaObject {
    let mut meta = rmcp::model::MetaObject::new();
    meta.insert(
        "securitySchemes".into(),
        json!([{"type":"oauth2","scopes":[scope]}]),
    );
    meta
}

fn permission_error(parts: &Parts, scope: &str) -> Result<Option<CallToolResult>, String> {
    use rmcp::model::{ContentBlock, MetaObject};
    let access = parts
        .extensions
        .get::<crate::auth::ToolAccess>()
        .ok_or("missing authorization")?;
    if (scope == crate::auth::AGENTS && access.agents)
        || (scope == crate::auth::NOTES && access.notes)
    {
        return Ok(None);
    }
    let mut result = CallToolResult::error(vec![ContentBlock::text(format!(
        "insufficient_scope: authorize MimePad with {scope}"
    ))]);
    let mut meta = MetaObject::new();
    let challenge = format!(
        r#"Bearer resource_metadata="{}", scope="{scope}", error="insufficient_scope""#,
        access.metadata_url
    );
    meta.insert("mcp/www_authenticate".into(), json!([challenge]));
    result.meta = Some(meta);
    Ok(Some(result))
}

async fn thread_result<F: Future<Output = anyhow::Result<Value>>>(
    parts: Parts,
    agent: &str,
    action: impl FnOnce(Agent) -> F,
) -> Result<CallToolResult, String> {
    if let Some(error) = permission_error(&parts, crate::auth::AGENTS)? {
        return Ok(error);
    }
    let backend = match agent {
        "codex" => Agent::Codex,
        "opencode" => Agent::OpenCode,
        _ => return Err(format!("unsupported coding agent: {agent}")),
    };
    action(backend)
        .await
        .map(CallToolResult::structured)
        .map_err(|e| format!("{e:#}"))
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
    pub fn new(
        repo: Arc<Repository>,
        codex: Arc<Codex>,
        opencode: Arc<OpenCode>,
        projects_dir: Option<PathBuf>,
    ) -> Self {
        Self {
            repo,
            codex,
            opencode,
            projects_dir,
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        meta = tool_meta(crate::auth::AGENTS),
        description = "List local coding-agent threads. Use agent codex or opencode and optionally a cursor returned by the previous page.",
        annotations(read_only_hint = true)
    )]
    async fn list_threads(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<ListThreads>,
    ) -> Result<CallToolResult, String> {
        thread_result(parts, &p.agent, |agent| async move {
            let cwd = p
                .project
                .as_deref()
                .map(|name| project_directory(self.projects_dir.as_deref(), name))
                .transpose()?;
            match agent {
                Agent::Codex => self.codex.list(p.cursor, cwd.as_deref()).await,
                Agent::OpenCode => self.opencode.list(p.cursor, cwd.as_deref()).await,
            }
        })
        .await
    }

    #[tool(
        meta = tool_meta(crate::auth::AGENTS),
        description = "Read a coding-agent thread with its turns and items in chronological order.",
        annotations(read_only_hint = true)
    )]
    async fn read_thread(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<ReadThread>,
    ) -> Result<CallToolResult, String> {
        thread_result(parts, &p.agent, |agent| async move {
            let cwd = project_directory(self.projects_dir.as_deref(), &p.project)?;
            match agent {
                Agent::Codex => self.codex.read(&p.thread_id, &cwd).await,
                Agent::OpenCode => self.opencode.read(&p.thread_id, &cwd).await,
            }
        })
        .await
    }

    #[tool(
        meta = tool_meta(crate::auth::AGENTS),
        description = "Start a coding-agent thread in a project under projects_dir with an initial message and an optional model. Returns when the first turn is accepted."
    )]
    async fn create_thread(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<CreateThread>,
    ) -> Result<CallToolResult, String> {
        thread_result(parts, &p.agent, |agent| async move {
            let cwd = project_directory(self.projects_dir.as_deref(), &p.project)?;
            ensure!(
                p.reasoning_effort
                    .as_deref()
                    .is_none_or(|v| !v.trim().is_empty()),
                "reasoning_effort cannot be blank"
            );
            match agent {
                Agent::Codex => {
                    self.codex
                        .start(
                            None,
                            Some(&cwd),
                            p.message,
                            p.model,
                            p.reasoning_effort.as_deref(),
                            false,
                        )
                        .await
                }
                Agent::OpenCode => {
                    self.opencode
                        .start(
                            None,
                            Some(&cwd),
                            &p.message,
                            p.model.as_deref(),
                            p.reasoning_effort.as_deref(),
                            false,
                        )
                        .await
                }
            }
        })
        .await
    }

    #[tool(
        meta = tool_meta(crate::auth::AGENTS),
        description = "Send a follow-up. By default steer active work. Set queue to true to deliver after current work. Model and reasoning effort can be changed on idle threads."
    )]
    async fn send_to_thread(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<SendToThread>,
    ) -> Result<CallToolResult, String> {
        thread_result(parts, &p.agent, |agent| async move {
            match agent {
                Agent::Codex => {
                    self.codex
                        .start(
                            Some(p.thread_id),
                            None,
                            p.message,
                            p.model,
                            p.reasoning_effort.as_deref(),
                            p.queue,
                        )
                        .await
                }
                Agent::OpenCode => {
                    self.opencode
                        .start(
                            Some(&p.thread_id),
                            None,
                            &p.message,
                            p.model.as_deref(),
                            p.reasoning_effort.as_deref(),
                            p.queue,
                        )
                        .await
                }
            }
        })
        .await
    }

    #[tool(meta=tool_meta(crate::auth::NOTES),description="Upload base64 PNG, JPEG, GIF or WebP bytes to this notebook. Maximum 8 MiB.")]
    async fn upload_image_as_base64(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<ImageUpload>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, move |repo| {
            ensure!(
                p.data_base64.len() <= crate::images::MAX_BYTES.div_ceil(3) * 4,
                "image too large"
            );
            crate::images::upload(repo, STANDARD.decode(p.data_base64)?, Some(&p.mime_type))
        })
        .await
    }
    #[tool(meta=tool_meta(crate::auth::NOTES),description="Import a public HTTPS image as a local attachment. Redirects are not followed.")]
    async fn upload_image_from_url(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<ImageUrl>,
    ) -> Result<CallToolResult, String> {
        if let Some(error) = permission_error(&parts, crate::auth::NOTES)? {
            return Ok(error);
        }
        let bytes = crate::images::download(&p.url)
            .await
            .map_err(|_| "could not import image")?;
        self.run(parts, move |repo| crate::images::upload(repo, bytes, None))
            .await
    }
    #[tool(meta=tool_meta(crate::auth::NOTES),description="Read an image from this notebook, including its bytes and authenticated URL.")]
    async fn read_image(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<ImageRead>,
    ) -> Result<CallToolResult, String> {
        if let Some(error) = permission_error(&parts, crate::auth::NOTES)? {
            return Ok(error);
        }
        let access = parts
            .extensions
            .get::<crate::auth::ToolAccess>()
            .ok_or("missing authorization")?;
        let db = self.repo.clone();
        let user = access.user_id;
        tokio::task::spawn_blocking(move || {
            let repo = db.for_user(user).map_err(|_| "image unavailable")?;
            let (mime, bytes) =
                crate::images::read(&repo, p.attachment_id).map_err(|_| "image unavailable")?;
            let mut result = CallToolResult::structured(crate::images::metadata(
                &repo,
                p.attachment_id,
                &mime,
                bytes.len(),
            ));
            result.content.push(rmcp::model::ContentBlock::image(
                STANDARD.encode(bytes),
                mime,
            ));
            Ok(result)
        })
        .await
        .map_err(|_| "image read failed")?
    }
    #[tool(meta=tool_meta(crate::auth::NOTES),description="Create a native Excalidraw drawing. Use attachment IDs from image uploads.")]
    async fn create_drawing(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<drawings::Create>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, move |repo| drawings::create(repo, p)).await
    }
    #[tool(meta=tool_meta(crate::auth::NOTES),description="Read compact visible drawing elements and arrow bindings, or request the structured native scene.")]
    async fn read_drawing(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<drawings::Read>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, move |repo| drawings::read(repo, p)).await
    }
    #[tool(meta=tool_meta(crate::auth::NOTES),description="Edit a drawing at its current revision by upserting or removing elements by ID.")]
    async fn edit_drawing(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<drawings::Edit>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, move |repo| drawings::edit(repo, p)).await
    }
    #[tool(meta=tool_meta(crate::auth::NOTES),description="Search active drawings by title only.")]
    async fn search_drawings(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<drawings::Search>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, move |repo| drawings::search(repo, p)).await
    }
    async fn run(
        &self,
        parts: Parts,
        action: impl FnOnce(&crate::notes::Notebook) -> anyhow::Result<Value> + Send + 'static,
    ) -> Result<CallToolResult, String> {
        if let Some(error) = permission_error(&parts, crate::auth::NOTES)? {
            return Ok(error);
        }
        let access = parts
            .extensions
            .get::<crate::auth::ToolAccess>()
            .ok_or("missing authorization")?;
        let db = self.repo.clone();
        let user = access.user_id;
        tokio::task::spawn_blocking(move || {
            let repo = db.for_user(user)?;
            let address = repo.address(&repo.connect()?)?;
            let mut value = action(&repo)?;
            let link = |v: &mut Value| {
                if let Some(id) = v["note_id"].as_i64()
                    && v.get("url").is_none()
                {
                    v["url"] = json!(format!("{address}/notes/{id}"));
                }
            };
            link(&mut value);
            if let Some(hits) = value.get_mut("lines").and_then(Value::as_array_mut) {
                for hit in hits {
                    link(hit);
                }
            }
            Ok::<Value, anyhow::Error>(value)
        })
        .await
        .map_err(|e| e.to_string())?
        .map(CallToolResult::structured)
        .map_err(|e| format!("{e:#}"))
    }

    #[tool(
        meta = tool_meta(crate::auth::NOTES),
        description = "Create an empty top-level folder. An existing name returns already_exists.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn create_folder(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<CreateFolder>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, move |repo| repo.create_folder(&p.folder))
            .await
    }

    #[tool(
        meta = tool_meta(crate::auth::NOTES),
        description = "List top-level note folders.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn list_folders(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, |repo| Ok(json!({"folders":repo.folders("")?})))
            .await
    }
    #[tool(
        meta = tool_meta(crate::auth::NOTES),
        description = "List folders whose names begin with the supplied prefix.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn search_folders(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<Prefix>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, move |repo| {
            Ok(json!({"folders":repo.folders(&p.folder_prefix)?}))
        })
        .await
    }
    #[tool(
        meta = tool_meta(crate::auth::NOTES),
        description = "Create a note and return its numeric note_id. Folder defaults to general. Titles may repeat.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn create_note(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<Create>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, move |repo| {
            repo.create(
                p.folder.as_deref().unwrap_or("general"),
                p.title.as_deref(),
                &p.content,
            )
        })
        .await
    }
    #[tool(
        meta = tool_meta(crate::auth::NOTES),
        description = "Read a note title and numbered content lines. Offset starts at 1. Omit limit to read through EOF. Returns createdAt and updatedAt in Unix milliseconds.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn read_note(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<Read>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, move |repo| {
            repo.read(
                p.note_id,
                p.offset.unwrap_or(1),
                p.limit.unwrap_or(usize::MAX),
            )
        })
        .await
    }
    #[tool(
        meta = tool_meta(crate::auth::NOTES),
        description = "Search titles and content. Every result includes the title. Title hits have kind=title and a null lineNumber. Search using rg syntax: [OPTIONS] PATTERN [NOTE_ID...]. Supports -F, -i, -g (title glob), -A, -B and -C. Defaults to one context line on each side. Omit folder to search all folders.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn grep_notes(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<Grep>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, move |repo| {
            crate::search::grep(repo, p.folder.as_deref(), p.args)
        })
        .await
    }
    #[tool(
        meta = tool_meta(crate::auth::NOTES),
        description = "Apply a Codex-style *** Begin Patch / @@ / *** End Patch update to the supplied note_id. Omit the file header. Prefix context with space, removals with -, additions with +. Omit display line numbers. Each hunk must identify one passage.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            open_world_hint = false
        )
    )]
    async fn edit_note(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(p): Parameters<Edit>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, move |repo| repo.edit(p.note_id, &p.patch))
            .await
    }
}
