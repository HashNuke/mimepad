use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    extract::{Request, State},
    http::{StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use reqwest::Client;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    env,
    net::IpAddr,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use url::Url;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct OAuth {
    #[serde(default)]
    pub resource: String,
    issuer: Option<String>,
    introspection_url: Option<String>,
    client_id: Option<String>,
    pub(crate) client_metadata_url: Option<String>,
    pub owner_password_hash: Option<String>,
}
#[derive(Clone)]
pub struct Guard {
    resource: String,
    issuer: String,
    backend: Backend,
    metadata_url: String,
}
#[derive(Clone)]
enum Backend {
    Locked,
    Builtin(crate::issuer::Issuer),
    External {
        client: Client,
        secret: String,
        url: String,
        id: String,
    },
}
#[derive(Clone)]
pub struct ToolAccess {
    pub connection_id: Option<String>,
    pub user_id: i64,
}
pub const NOTES: &str = "notes";

pub(crate) fn endpoint(raw: &str) -> Result<Url> {
    let url = Url::parse(raw)?;
    let host = url.host_str().unwrap_or("").trim_matches(['[', ']']);
    let loopback = host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
    ensure!(
        url.scheme() == "https" || (loopback && url.scheme() == "http"),
        "OAuth URLs require HTTPS (HTTP is allowed on loopback)"
    );
    ensure!(
        url.password().is_none()
            && url.username().is_empty()
            && url.fragment().is_none()
            && url.host().is_some(),
        "invalid OAuth URL"
    );
    Ok(url)
}

pub(crate) fn resource_url(raw: &str) -> Result<Url> {
    let resource = endpoint(raw)?;
    ensure!(
        resource.path() == "/mcp" && resource.query().is_none(),
        "resource URL must end in /mcp"
    );
    Ok(resource)
}

impl OAuth {
    pub fn external(&self) -> bool {
        self.issuer.is_some() || self.introspection_url.is_some() || self.client_id.is_some()
    }
    pub fn configure(&mut self, base: Option<&str>) -> Result<()> {
        if let Some(base) = base {
            let url = endpoint(base)?;
            ensure!(
                url.path() == "/" && url.query().is_none(),
                "base_url must be an origin"
            );
            let expected = url.join("/mcp")?;
            if self.resource.is_empty() {
                self.resource = expected.to_string();
            }
            ensure!(
                resource_url(&self.resource)? == expected,
                "base_url conflicts with oauth.resource"
            );
        }
        resource_url(&self.resource)?;
        if self.external() {
            ensure!(
                self.owner_password_hash.is_none() && self.client_metadata_url.is_none(),
                "cannot mix external and built-in OAuth"
            );
            ensure!(
                self.client_id.is_some()
                    && self.issuer.is_some()
                    && self.introspection_url.is_some(),
                "incomplete external OAuth settings"
            );
        }
        if let Some(hash) = &self.owner_password_hash {
            crate::password::validate(hash)?;
        }
        Ok(())
    }
}
impl Guard {
    pub fn new(
        config: OAuth,
        repo: std::sync::Arc<crate::notes::Repository>,
    ) -> Result<(Self, Router)> {
        let resource = resource_url(&config.resource)?;
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(8))
            .build()?;
        let (issuer, backend, routes) =
            match (config.issuer, config.introspection_url, config.client_id) {
                (Some(issuer), Some(url), Some(id)) => {
                    endpoint(&issuer)?;
                    endpoint(&url)?;
                    ensure!(
                        config.client_metadata_url.is_none()
                            && config.owner_password_hash.is_none(),
                        "client_metadata_url and owner_password_hash belong to built-in OAuth"
                    );
                    let secret = env::var("MIMEPAD_INTROSPECTION_SECRET")
                        .context("set MIMEPAD_INTROSPECTION_SECRET")?;
                    ensure!(
                        !secret.is_empty() && !id.is_empty(),
                        "introspection requires client credentials"
                    );
                    (
                        issuer,
                        Backend::External {
                            client,
                            secret,
                            url,
                            id,
                        },
                        Router::new(),
                    )
                }
                (None, None, None) => {
                    let issuer = resource.origin().ascii_serialization();
                    if repo.connect()?.query_row(
                        "SELECT password_hash IS NOT NULL FROM users WHERE id=1",
                        [],
                        |r| r.get::<_, bool>(0),
                    )? {
                        let local = crate::issuer::Issuer::new(
                            repo,
                            client,
                            issuer.clone(),
                            config.resource.clone(),
                            config.client_metadata_url,
                        )?;
                        (issuer, Backend::Builtin(local.clone()), local.routes())
                    } else {
                        let locked = axum::routing::any(async || StatusCode::SERVICE_UNAVAILABLE);
                        let routes = Router::new()
                            .route("/.well-known/oauth-authorization-server", locked.clone())
                            .route("/oauth/{*path}", locked);
                        (issuer, Backend::Locked, routes)
                    }
                }
                _ => anyhow::bail!(
                    "external OAuth requires issuer, introspection_url and client_id together"
                ),
            };
        Ok((
            Self {
                resource: config.resource,
                issuer,
                backend,
                metadata_url: resource
                    .join("/.well-known/oauth-protected-resource/mcp")?
                    .to_string(),
            },
            routes,
        ))
    }
    pub fn metadata(&self) -> Json<Value> {
        Json(
            json!({"resource":self.resource,"authorization_servers":[self.issuer],
            "scopes_supported":[NOTES],"bearer_methods_supported":["header"]}),
        )
    }

    async fn dispatch(
        &self,
        mut req: Request,
        next: Next,
        scope: &str,
        user_id: i64,
        connection_id: Option<String>,
    ) -> Response {
        if !scope.split_ascii_whitespace().any(|s| s == NOTES) {
            return self.challenge(StatusCode::FORBIDDEN, "insufficient_scope");
        }
        req.extensions_mut().insert(ToolAccess {
            user_id,
            connection_id,
        });
        next.run(req).await
    }

    fn challenge(&self, status: StatusCode, error: &str) -> Response {
        let mut challenge = format!(
            "Bearer resource_metadata=\"{}\", scope=\"{NOTES}\"",
            self.metadata_url
        );
        if !error.is_empty() {
            challenge.push_str(&format!(", error=\"{error}\""));
        }
        (status, [(header::WWW_AUTHENTICATE, challenge)]).into_response()
    }
}

#[derive(Deserialize)]
struct Token {
    active: bool,
    token_type: Option<String>,
    aud: Option<Value>,
    scope: Option<String>,
    exp: Option<u64>,
    nbf: Option<u64>,
    iss: Option<String>,
}

pub async fn authorize(State(guard): State<Guard>, req: Request, next: Next) -> Response {
    let bearer = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split_once(' '))
        .filter(|(scheme, token)| {
            scheme.eq_ignore_ascii_case("bearer")
                && !token.is_empty()
                && !token.contains(char::is_whitespace)
        });
    let Some((_, token)) = bearer else {
        return guard.challenge(StatusCode::UNAUTHORIZED, "");
    };
    let (client, url, id, secret) = match &guard.backend {
        Backend::Locked => return guard.challenge(StatusCode::UNAUTHORIZED, "invalid_token"),
        Backend::Builtin(local) => {
            return match local.accepts(token).await {
                Ok(Some(grant)) => {
                    guard
                        .dispatch(
                            req,
                            next,
                            &grant.scope,
                            grant.user_id,
                            Some(grant.connection_id),
                        )
                        .await
                }
                Ok(None) => guard.challenge(StatusCode::UNAUTHORIZED, "invalid_token"),
                Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
            };
        }
        Backend::External {
            client,
            url,
            id,
            secret,
        } => (client, url, id, secret),
    };
    let response = client
        .post(url)
        .basic_auth(id, Some(secret))
        .form(&[("token", token), ("token_type_hint", "access_token")])
        .send()
        .await;
    let Ok(response) = response else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if !response.status().is_success() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    let Ok(info) = response.json::<Token>().await else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let resource = guard.resource.as_str();
    let audience = match info.aud {
        Some(Value::String(aud)) => aud == resource,
        Some(Value::Array(aud)) => aud.iter().any(|a| a.as_str() == Some(resource)),
        _ => false,
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    if info
        .token_type
        .is_some_and(|kind| !kind.eq_ignore_ascii_case("bearer"))
        || !info.active
        || !audience
        || info.exp.is_some_and(|exp| exp <= now)
        || info.nbf.is_some_and(|nbf| nbf > now)
        || info.iss.is_some_and(|iss| iss != guard.issuer)
    {
        return guard.challenge(StatusCode::UNAUTHORIZED, "invalid_token");
    }
    guard
        .dispatch(
            req,
            next,
            info.scope.as_deref().unwrap_or_default(),
            1,
            None,
        )
        .await
}
