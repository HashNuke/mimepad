mod access;
mod accounts;
mod app;
mod auth;
mod images;
mod init;
mod issuer;
mod library;
mod notes;
mod password;
mod patch;
mod search;
mod secrets;
mod spaces;
mod storage;
mod tools;
mod web;

use anyhow::{Context, Result};
use axum::{Extension, Router, middleware};
use clap::{CommandFactory, Parser};
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
};
use serde::Deserialize;
use std::{env, fs, net::SocketAddr, path::PathBuf, sync::Arc};

#[derive(Parser)]
#[command(
    version,
    disable_help_subcommand = true,
    about = "Serve the MimePad web app and MCP server"
)]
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
    /// Set a local user's password and revoke their existing grants.
    Password {
        /// Account whose password to reset.
        username: String,
    },
    /// Create a private notebook account and set its password.
    #[command(name = "adduser", visible_alias = "add-user")]
    AddUser {
        /// New account name (1–64 ASCII letters, digits, dots, underscores or hyphens).
        username: String,
        /// Read one password from a pipe or file instead of prompting twice.
        #[arg(long)]
        password_stdin: bool,
    },
    /// Show help for MimePad or a specific command.
    Help {
        /// Command to describe.
        command: Option<String>,
    },
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Config {
    #[serde(default)]
    secret_notes: LockTimes,
    repository_path: Option<PathBuf>,
    base_url: Option<String>,
    listen: Option<SocketAddr>,
    // Accept retired configuration keys on upgrade without reading their paths.
    #[serde(rename = "codex")]
    _codex: Option<serde::de::IgnoredAny>,
    #[serde(rename = "opencode")]
    _opencode: Option<serde::de::IgnoredAny>,
    #[serde(rename = "projects_dir")]
    _projects: Option<serde::de::IgnoredAny>,
    oauth: Option<auth::OAuth>,
}

#[derive(Deserialize, serde::Serialize, Clone, Copy)]
#[serde(deny_unknown_fields, default)]
struct LockTimes {
    idle_minutes: std::num::NonZeroU16,
    hidden_minutes: std::num::NonZeroU16,
}
impl Default for LockTimes {
    fn default() -> Self {
        Self {
            idle_minutes: std::num::NonZeroU16::new(15).unwrap(),
            hidden_minutes: std::num::NonZeroU16::new(15).unwrap(),
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    if let Some(Command::Help { command }) = &cli.command {
        let mut root = Cli::command();
        root.build();
        let topic = match command {
            Some(name) => root
                .find_subcommand_mut(name)
                .with_context(|| format!("unknown command {name}, see mimepad --help"))?,
            None => &mut root,
        };
        topic.print_help()?;
        return Ok(());
    }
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
    if matches!(cli.command, Some(Command::Init)) {
        return init::run(&config_file);
    }
    let config: Config = match fs::read_to_string(&config_file) {
        Ok(source) => {
            toml::from_str(&source).with_context(|| format!("parse {}", config_file.display()))?
        }
        Err(e) if !explicit && e.kind() == std::io::ErrorKind::NotFound => Config::default(),
        Err(e) => return Err(e).with_context(|| format!("read {}", config_file.display())),
    };
    let mut oauth = config.oauth.unwrap_or_default();
    anyhow::ensure!(
        !oauth.resource.is_empty() || config.base_url.is_some(),
        "configure base_url or oauth.resource before serving notes"
    );
    oauth.configure(config.base_url.as_deref())?;
    let resource = url::Url::parse(&oauth.resource)?;
    let repository_path = match config.repository_path {
        Some(path) => path,
        None => notes::default_directory(&home()?)?,
    };
    let (repo, app) = notes::Repository::open_configured(
        &repository_path,
        &resource,
        oauth.external() || oauth.owner_password_hash.is_some(),
    )
    .await?;
    if let Some(hash) = oauth.owner_password_hash.take() {
        password::import(&config_file, &repo, &hash)?;
    }
    if let Some(command) = cli.command {
        anyhow::ensure!(!oauth.external(), "passwords apply only to built-in OAuth");
        return match command {
            Command::AddUser {
                username,
                password_stdin,
            } => password::add(&repo, &username, password_stdin),
            Command::Password { username } => password::reset(&repo, &username),
            Command::Init | Command::Help { .. } => unreachable!(),
        };
    }
    let repo = Arc::new(repo);
    if std::env::var("MIMEPAD_DISABLE_UPDATE_CHECK").as_deref() != Ok("1") {
        tokio::spawn(web::releases::maintain((*repo).clone()));
    }
    tokio::spawn(library::maintain(repo.clone()));
    let browser = web::router(repo.clone(), &resource, &oauth, config.secret_notes);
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
    let server = StreamableHttpService::new(
        move || Ok(tools::NotesServer::new(repo.clone())),
        Arc::new(LocalSessionManager::default()),
        StreamableHttpServerConfig::default()
            .with_max_request_body_bytes(images::MCP_BODY_LIMIT)
            .with_allowed_hosts(allowed_hosts)
            .with_allowed_origins([resource.origin().ascii_serialization()])
            .with_legacy_session_mode(false)
            .with_json_response(true),
    );
    let protocol = Router::new()
        .route_service("/mcp", server)
        .route_layer(middleware::from_fn_with_state(
            guard.clone(),
            auth::authorize,
        ))
        .merge(issuer_routes);
    let app = app
        .into_router()
        .layer(Extension(guard))
        .layer(Extension(protocol));
    eprintln!("MimePad listening on {}", local_address);
    axum::serve(listener, browser.fallback_service(app)).await?;
    Ok(())
}

#[test]
fn secret_timer_defaults_and_overrides() {
    let config: Config = toml::from_str("").unwrap();
    assert_eq!(config.secret_notes.idle_minutes.get(), 15);
    assert_eq!(config.secret_notes.hidden_minutes.get(), 15);
    let config: Config = toml::from_str("[secret_notes]\nhidden_minutes=3").unwrap();
    assert_eq!(config.secret_notes.idle_minutes.get(), 15);
    assert_eq!(config.secret_notes.hidden_minutes.get(), 3);
    assert!(toml::from_str::<Config>("[secret_notes]\nidle_minutes=0").is_err());
}
