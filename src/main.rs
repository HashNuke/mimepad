mod auth;
mod codex;
mod init;
mod issuer;
mod notes;
mod opencode;
mod password;
mod patch;
mod search;
mod tools;

use anyhow::{Context, Result};
use axum::{Router, middleware, routing::get};
use clap::Parser;
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
};
use serde::Deserialize;
use std::{env, fs, net::SocketAddr, path::PathBuf, sync::Arc};

#[derive(Parser)]
#[command(version, about = "Serve a SQLite notes database over MCP")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// Override the XDG configuration file.
    #[arg(long, global = true)]
    config: Option<PathBuf>,
}

#[derive(clap::Subcommand)]
enum Command {
    /// Create a starter configuration and walk through the basic settings.
    Init,
    /// Prompt for an owner password and save its hash in the configuration file.
    Password,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Config {
    repository_path: Option<PathBuf>,
    listen: Option<SocketAddr>,
    #[serde(default)]
    codex: codex::Config,
    #[serde(default)]
    opencode: opencode::Config,
    projects_dir: Option<PathBuf>,
    oauth: Option<auth::OAuth>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let home = || {
        env::var_os("HOME")
            .map(PathBuf::from)
            .context("set HOME or configure explicit paths")
    };
    let explicit = cli.config.is_some();
    let config_file = match cli.config {
        Some(path) => path,
        None => {
            let base = match env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
            {
                Some(path) => path,
                None => home()?.join(".config"),
            };
            base.join("mimepad/config.toml")
        }
    };
    match cli.command {
        Some(Command::Init) => return init::run(&config_file),
        Some(Command::Password) => return password::prompt(&config_file),
        None => {}
    }
    let config: Config = match fs::read_to_string(&config_file) {
        Ok(source) => {
            toml::from_str(&source).with_context(|| format!("parse {}", config_file.display()))?
        }
        Err(e) if !explicit && e.kind() == std::io::ErrorKind::NotFound => Config::default(),
        Err(e) => return Err(e).with_context(|| format!("read {}", config_file.display())),
    };
    let oauth = config
        .oauth
        .context("configure [oauth] before serving notes")?;
    let resource = url::Url::parse(&oauth.resource)?;
    let repository_path = match config.repository_path {
        Some(path) => path,
        None => notes::default_directory(&home()?)?,
    };
    let repo = Arc::new(notes::Repository::open(&repository_path)?);
    let (guard, issuer_routes) = auth::Guard::new(oauth, repo.clone())?;
    let listener = tokio::net::TcpListener::bind(
        config
            .listen
            .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 8467))),
    )
    .await?;
    let local_address = listener.local_addr()?;
    let mut allowed_hosts =
        vec![resource[url::Position::BeforeHost..url::Position::AfterPort].to_owned()];
    if local_address.ip().is_loopback() {
        allowed_hosts.push(local_address.to_string());
    }
    let codex = Arc::new(codex::Codex::new(config.codex));
    let opencode = Arc::new(opencode::OpenCode::new(config.opencode)?);
    let server = StreamableHttpService::new(
        move || {
            Ok(tools::NotesServer::new(
                repo.clone(),
                codex.clone(),
                opencode.clone(),
                config.projects_dir.clone(),
            ))
        },
        Arc::new(LocalSessionManager::default()),
        StreamableHttpServerConfig::default()
            .with_allowed_hosts(allowed_hosts)
            .with_allowed_origins([resource.origin().ascii_serialization()])
            .with_legacy_session_mode(false)
            .with_json_response(true),
    );
    let guard_metadata = guard.clone();
    let metadata = get(async move || guard_metadata.metadata());
    let app = Router::new()
        .route_service("/mcp", server)
        .route_layer(middleware::from_fn_with_state(guard, auth::authorize))
        .route(
            "/.well-known/oauth-protected-resource/mcp",
            metadata.clone(),
        )
        .route("/.well-known/oauth-protected-resource", metadata);
    let app = app.merge(issuer_routes);
    eprintln!("MimePad listening on {}", local_address);
    axum::serve(listener, app).await?;
    Ok(())
}
