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
use crate::notes::Repository;
use anyhow::ensure;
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
    /// Revision from read_note, create_note or the last successful edit_note.
    revision: i64,
    patch: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct WorkspaceId {
    /// Numeric ID from list_workspaces.
    workspace_id: i64,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Scoped<T> {
    /// Numeric ID from list_workspaces.
    workspace_id: i64,
    #[serde(flatten)]
    input: T,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Discovery {}

fn tool_meta(scope: &str) -> rmcp::model::MetaObject {
    let mut meta = rmcp::model::MetaObject::new();
    meta.insert(
        "securitySchemes".into(),
        json!([{"type":"oauth2","scopes":[scope]}]),
    );
    meta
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

    #[tool(meta=tool_meta(crate::auth::NOTES),description="List authorized workspaces. Pass a returned workspace_id to every other tool.",annotations(read_only_hint=true))]
    async fn list_workspaces(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(_): Parameters<Discovery>,
    ) -> Result<CallToolResult, String> {
        let access = parts
            .extensions
            .get::<crate::auth::ToolAccess>()
            .ok_or("missing authorization")?
            .clone();
        let db = self.repo.clone();
        tokio::task::spawn_blocking(move || db.discovery(&access))
            .await
            .map_err(|_| "unavailable")?
            .map(CallToolResult::structured)
            .map_err(|_| "unavailable".into())
    }

    #[tool(meta=tool_meta(crate::auth::NOTES),description="Upload base64 PNG, JPEG, GIF or WebP bytes to this notebook. Maximum 8 MiB.")]
    async fn upload_image_as_base64(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(Scoped {
            workspace_id,
            input: p,
        }): Parameters<Scoped<ImageUpload>>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, workspace_id, move |repo| {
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
        Parameters(Scoped {
            workspace_id,
            input: p,
        }): Parameters<Scoped<ImageUrl>>,
    ) -> Result<CallToolResult, String> {
        let access = parts
            .extensions
            .get::<crate::auth::ToolAccess>()
            .ok_or("missing authorization")?;
        let repo = self.repo.tool_notebook(access, workspace_id);
        tokio::task::spawn_blocking(move || repo.check_upload())
            .await
            .map_err(|_| "unavailable")?
            .map_err(|_| "unavailable")?;
        let bytes = crate::images::download(&p.url)
            .await
            .map_err(|_| "could not import image")?;
        self.run(parts, workspace_id, move |repo| {
            crate::images::upload(repo, bytes, None)
        })
        .await
    }
    #[tool(meta=tool_meta(crate::auth::NOTES),description="Read an image from this notebook, including its bytes and authenticated URL.")]
    async fn read_image(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(Scoped {
            workspace_id,
            input: p,
        }): Parameters<Scoped<ImageRead>>,
    ) -> Result<CallToolResult, String> {
        let access = parts
            .extensions
            .get::<crate::auth::ToolAccess>()
            .ok_or("missing authorization")?;
        let db = self.repo.clone();
        let access = access.clone();
        tokio::task::spawn_blocking(move || {
            let repo = db.tool_notebook(&access, workspace_id);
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
        Parameters(Scoped {
            workspace_id,
            input: p,
        }): Parameters<Scoped<drawings::Create>>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, workspace_id, move |repo| drawings::create(repo, p))
            .await
    }
    #[tool(meta=tool_meta(crate::auth::NOTES),description="Read compact visible drawing elements and arrow bindings, or request the structured native scene.")]
    async fn read_drawing(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(Scoped {
            workspace_id,
            input: p,
        }): Parameters<Scoped<drawings::Read>>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, workspace_id, move |repo| drawings::read(repo, p))
            .await
    }
    #[tool(meta=tool_meta(crate::auth::NOTES),description="Edit a drawing at its current revision by upserting or removing elements by ID.")]
    async fn edit_drawing(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(Scoped {
            workspace_id,
            input: p,
        }): Parameters<Scoped<drawings::Edit>>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, workspace_id, move |repo| drawings::edit(repo, p))
            .await
    }
    #[tool(meta=tool_meta(crate::auth::NOTES),description="Search active drawings by title only.")]
    async fn search_drawings(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(Scoped {
            workspace_id,
            input: p,
        }): Parameters<Scoped<drawings::Search>>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, workspace_id, move |repo| drawings::search(repo, p))
            .await
    }
    async fn run(
        &self,
        parts: Parts,
        workspace_id: i64,
        action: impl FnOnce(&crate::notes::Notebook) -> anyhow::Result<Value> + Send + 'static,
    ) -> Result<CallToolResult, String> {
        let access = parts
            .extensions
            .get::<crate::auth::ToolAccess>()
            .ok_or("missing authorization")?;
        let db = self.repo.clone();
        let access = access.clone();
        tokio::task::spawn_blocking(move || {
            let repo = db.tool_notebook(&access, workspace_id);
            let address = repo.address(&repo.tool_read()?)?;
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
        Parameters(Scoped {
            workspace_id,
            input: p,
        }): Parameters<Scoped<CreateFolder>>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, workspace_id, move |repo| {
            repo.create_folder(&p.folder)
        })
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
        Parameters(WorkspaceId { workspace_id }): Parameters<WorkspaceId>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, workspace_id, |repo| {
            Ok(json!({"folders":repo.folders("")?}))
        })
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
        Parameters(Scoped {
            workspace_id,
            input: p,
        }): Parameters<Scoped<Prefix>>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, workspace_id, move |repo| {
            Ok(json!({"folders":repo.folders(&p.folder_prefix)?}))
        })
        .await
    }
    #[tool(
        meta = tool_meta(crate::auth::NOTES),
        description = "Create a note and return its numeric note_id and revision. Folder defaults to general. Titles may repeat.",
        annotations(
            read_only_hint = false,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn create_note(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(Scoped {
            workspace_id,
            input: p,
        }): Parameters<Scoped<Create>>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, workspace_id, move |repo| {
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
        description = "Read a note title, numbered content lines and the revision of the entire Markdown body. Offset starts at 1. Omit limit to read through EOF. Returns createdAt and updatedAt in Unix milliseconds.",
        annotations(
            read_only_hint = true,
            destructive_hint = false,
            open_world_hint = false
        )
    )]
    async fn read_note(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(Scoped {
            workspace_id,
            input: p,
        }): Parameters<Scoped<Read>>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, workspace_id, move |repo| {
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
        Parameters(Scoped {
            workspace_id,
            input: p,
        }): Parameters<Scoped<Grep>>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, workspace_id, move |repo| {
            crate::search::grep(repo, p.folder.as_deref(), p.args)
        })
        .await
    }
    #[tool(
        meta = tool_meta(crate::auth::NOTES),
        description = "Apply a Codex-style *** Begin Patch / @@ / *** End Patch update at the supplied note revision. Returns the resulting revision. On conflict, reread the note and reconsider the patch. Omit the file header. Prefix context with space, removals with -, additions with +. Omit display line numbers. Each hunk must identify one passage.",
        annotations(
            read_only_hint = false,
            destructive_hint = true,
            open_world_hint = false
        )
    )]
    async fn edit_note(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(Scoped {
            workspace_id,
            input: p,
        }): Parameters<Scoped<Edit>>,
    ) -> Result<CallToolResult, String> {
        self.run(parts, workspace_id, move |repo| {
            repo.edit(p.note_id, p.revision, &p.patch)
        })
        .await
    }
}
