use anyhow::{Context, Result};
use axum::{Extension, Router, extract::Request, response::Response};
use tower::ServiceExt;

use laravel::{
    Application,
    config::{Env, database::ConnectionConfig},
    db::{self, DatabaseManager},
};
use laravel_database::db::migrations::Migrator;
use std::path::Path;

db::migrations!(fn migrations = "database/migrations");

// Keep the MCP streaming body and OAuth response headers intact across Laravel's HTTP kernel.
async fn protocol(Extension(service): Extension<Router>, request: Request) -> Response {
    match service.oneshot(request).await {
        Ok(response) => response,
        Err(never) => match never {},
    }
}

async fn discovery(
    Extension(guard): Extension<crate::auth::Guard>,
) -> laravel::http::Json<serde_json::Value> {
    laravel::http::Json(guard.metadata().0)
}

pub async fn boot(path: &Path, resource: &url::Url) -> Result<Application> {
    let file = url::Url::from_file_path(path)
        .ok()
        .context("invalid SQLite file path")?;
    let database = format!("sqlite://{}?mode=rw", file.path());
    let host = resource.host_str().context("missing MCP host")?.to_owned();
    let origin = resource.origin().ascii_serialization();
    let app = Application::configure()
        .replace_env(Env::from_iter([
            ("APP_ENV", "production"),
            ("APP_URL", origin.as_str()),
        ]))
        .with_config(move |config, _| {
            config.database.default = "mimepad".into();
            let mut connection =
                ConnectionConfig::new(database).initialize("PRAGMA foreign_keys=ON");
            connection.max_connections = 1;
            config
                .database
                .connections
                .insert("mimepad".into(), connection);
        })
        .with_middleware(move |middleware, _| {
            middleware.trust_hosts([host, "127.0.0.1".into(), "localhost".into(), "[::1]".into()]);
        })
        .with_migrations(migrations())
        .with_routing(|routes, _| {
            routes.routes(|router| {
                router.any("/mcp", protocol).middleware(
                    laravel::http::middleware::LimitBody::bytes(crate::images::MCP_BODY_LIMIT),
                );
                router.get("/.well-known/oauth-authorization-server", protocol);
                router.get("/oauth/authorize", protocol);
                router.post("/oauth/authorize", protocol);
                router.post("/oauth/token", protocol);
                router.post("/oauth/revoke", protocol);
                router.get("/.well-known/oauth-protected-resource/mcp", discovery);
                router.get("/.well-known/oauth-protected-resource", discovery);
            });
        })
        .try_create()?;
    app.boot().await.map_err(|e| anyhow::anyhow!("{e}"))?;
    let connection = app
        .resolve::<DatabaseManager>()
        .await
        .default_connection()
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    let steps = migrations();
    app.scope(async || {
        Migrator {
            connection,
            migrations: &steps,
        }
        .migrate(|_| {})
        .await
    })
    .await
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(app)
}
