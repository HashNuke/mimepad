mod approval;
mod logo;
use crate::{auth::endpoint, notes::Repository};
use anyhow::Context;
use anyhow::{Result, ensure};
use axum::{
    Form, Json, Router,
    extract::{DefaultBodyLimit, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use laravel::db;
use reqwest::Client;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::Duration,
};
use tokio::sync::Semaphore;
use url::Url;

#[derive(db::FromRow)]
pub struct Grant {
    pub connection_id: String,
    pub scope: String,
    pub user_id: i64,
}

#[laravel::model::model(table = "users")]
struct Account {
    pub id: i64,
    pub username: String,
    #[serde(skip)]
    pub password_hash: Option<String>,
}

async fn account(name: &str) -> laravel::Result<Option<Account>> {
    let candidates = Account::query()
        .filter(
            Account::password_hash.is_not_null()
                & (Account::username.eq(name) | Account::id.eq(1_i64)),
        )
        .get()
        .await?;
    Ok(candidates
        .into_iter()
        .max_by_key(|user| user.username == name))
}

const ACCESS_LIFETIME: i64 = 3600;
const REFRESH_LIFETIME: i64 = 30 * 24 * 3600;

#[derive(Clone)]
pub struct Issuer {
    repo: Arc<Repository>,
    client: Client,
    origin: String,
    resource: String,
    metadata_url: Option<String>,
    attempts: Arc<std::sync::Mutex<std::collections::VecDeque<std::time::Instant>>>,
    pending: approval::Reviews,
    password_checks: Arc<Semaphore>,
}

pub(crate) fn hash(value: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(value.as_bytes()))
}
pub(crate) fn secret() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("random generator: {e}"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

// Allow public unicast destinations only. Exclude transition ranges that can
// embed another address (including private IPv4) behind an IPv6 literal.
fn public_address(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(a == 0
                || a >= 224
                || ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_documentation()
                || (a == 100 && (64..128).contains(&b))
                || (a == 192 && ((b == 0 && c == 0) || (b == 88 && c == 99)))
                || (a == 198 && (b == 18 || b == 19)))
        }
        IpAddr::V6(ip) => {
            let [a, b, ..] = ip.segments();
            (0x2000..0x4000).contains(&a)
                && a != 0x2002
                && !(a == 0x2001 && (b < 0x200 || b == 0xdb8))
                && !(a == 0x3fff && b < 0x1000)
        }
    }
}

async fn public_metadata_client(id: &str) -> Result<Client> {
    let url = endpoint(id)?;
    ensure!(
        url.scheme() == "https" && url.path() != "/",
        "expected an HTTPS client metadata document URL"
    );
    public_https_client(&url).await
}

pub(crate) async fn public_https_client(url: &url::Url) -> Result<Client> {
    ensure!(
        url.scheme() == "https" && url.username().is_empty() && url.password().is_none(),
        "public HTTPS required"
    );
    let host = url
        .host_str()
        .context("missing host")?
        .trim_matches(['[', ']']);
    let port = url.port_or_known_default().unwrap();
    let timeout = Duration::from_secs(8);
    let addrs: Vec<SocketAddr> = match host.parse::<IpAddr>() {
        Ok(ip) => vec![SocketAddr::new(ip, port)],
        Err(_) => {
            let fqdn = format!("{}.", host.trim_end_matches('.'));
            tokio::time::timeout(timeout, tokio::net::lookup_host((fqdn.as_str(), port)))
                .await??
                .collect()
        }
    };
    ensure!(
        !addrs.is_empty() && addrs.iter().all(|addr| public_address(addr.ip())),
        "destination must be publicly reachable"
    );
    // Pin the checked DNS answers for the actual HTTPS request while keeping TLS
    // hostname verification. A redirect or a proxy would defeat that check.
    Ok(Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .resolve_to_addrs(host, &addrs)
        .timeout(timeout)
        .build()?)
}

impl Issuer {
    pub fn new(
        repo: Arc<Repository>,
        client: Client,
        origin: String,
        resource: String,
        metadata_url: Option<String>,
    ) -> Result<Self> {
        if let Some(configured) = &metadata_url {
            let url = endpoint(configured)?;
            ensure!(url.path() != "/", "client metadata URL requires a path");
            ensure!(
                url.scheme() == "https" || origin.starts_with("http://"),
                "public server requires HTTPS client metadata"
            );
        }

        Ok(Self {
            repo,
            client,
            origin,
            resource,
            metadata_url,
            attempts: Default::default(),
            pending: Default::default(),
            password_checks: Arc::new(Semaphore::new(2)),
        })
    }
    pub fn routes(self) -> Router {
        Router::new()
            .route("/.well-known/oauth-authorization-server", get(discovery))
            .route("/oauth/token", post(token))
            .route("/oauth/revoke", post(revoke))
            .layer(DefaultBodyLimit::max(32 * 1024))
            .route(
                "/oauth/authorize",
                get(authorize)
                    .post(consent)
                    .layer(DefaultBodyLimit::max(2 * 1024 * 1024)),
            )
            .with_state(self)
    }
    async fn database<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let repo = self.repo.clone();
        tokio::task::spawn_blocking(move || f(&mut repo.connect()?)).await?
    }
    pub async fn accepts(&self, token: &str) -> laravel::Result<Option<Grant>> {
        let resource = &self.resource;
        let client = self.metadata_url.as_deref();
        let digest = hash(token);
        db::query!(
            "SELECT g.scope,g.user_id,g.connection_id FROM oauth_tokens t
                 JOIN oauth_grants g ON g.id=t.grant_id
                 WHERE t.hash={digest} AND t.kind='access' AND t.expires>unixepoch()
                   AND g.resource={resource} AND ({client} IS NULL OR g.client={client})"
        )
        .select_one_as()
        .await
    }
}

async fn discovery(State(s): State<Issuer>) -> Json<Value> {
    Json(
        json!({"issuer":s.origin,"authorization_endpoint":format!("{}/oauth/authorize",s.origin),
        "token_endpoint":format!("{}/oauth/token",s.origin),"revocation_endpoint":format!("{}/oauth/revoke",s.origin),
        "token_endpoint_auth_methods_supported":["none"],"revocation_endpoint_auth_methods_supported":["none"],
        "client_id_metadata_document_supported":true,"authorization_response_iss_parameter_supported":true,
        "response_types_supported":["code"],"grant_types_supported":["authorization_code","refresh_token"],
        "code_challenge_methods_supported":["S256"],"scopes_supported":["notes"]}),
    )
}

#[derive(Deserialize, PartialEq)]
struct Request {
    client_id: String,
    redirect_uri: String,
    resource: String,
    response_type: String,
    code_challenge_method: String,
    code_challenge: String,
    scope: Option<String>,
    state: Option<String>,
}
#[derive(Deserialize)]
struct ClientDocument {
    application_type: Option<String>,
    logo_uri: Option<String>,
    client_id: String,
    redirect_uris: Vec<String>,
    token_endpoint_auth_method: Option<String>,
    token_endpoint_auth_methods_supported: Option<Vec<String>>,
}
impl Issuer {
    async fn valid_request(&self, q: &Request) -> Result<Option<String>> {
        ensure!(
            self.metadata_url
                .as_ref()
                .is_none_or(|id| id == &q.client_id)
                && q.resource == self.resource,
            "unknown client or resource"
        );
        ensure!(
            q.response_type == "code"
                && q.code_challenge_method == "S256"
                && URL_SAFE_NO_PAD
                    .decode(&q.code_challenge)
                    .is_ok_and(|v| v.len() == 32),
            "expected code flow with S256"
        );
        ensure!(grant_scope(q.scope.as_deref()).is_some(), "unknown scope");
        let mut callback = endpoint(&q.redirect_uri)?;
        // Native clients bind a free loopback port after registration.
        let native = callback.scheme() == "http"
            && callback.port().is_some()
            && callback.set_port(None).is_ok();
        let client = match &self.metadata_url {
            Some(_) => self.client.clone(),
            None => public_metadata_client(&q.client_id).await?,
        };
        let mut response = client.get(&q.client_id).send().await?.error_for_status()?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(
                bytes.len() + chunk.len() <= 65536,
                "client document too large"
            );
            bytes.extend_from_slice(&chunk);
        }
        let doc: ClientDocument = serde_json::from_slice(&bytes)?;
        ensure!(
            doc.client_id == q.client_id
                && (doc.redirect_uris.contains(&q.redirect_uri)
                    || (native
                        && doc.application_type.as_deref() == Some("native")
                        && doc.redirect_uris.iter().any(|uri| uri == callback.as_str()))),
            "unregistered redirect URI"
        );
        let public = match doc.token_endpoint_auth_methods_supported {
            Some(methods) => methods.iter().any(|m| m == "none"),
            None => doc.token_endpoint_auth_method.as_deref() == Some("none"),
        };
        ensure!(public, "public client authentication unavailable");
        Ok(doc.logo_uri)
    }
}

fn failure(status: StatusCode, code: &str) -> Response {
    (
        status,
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"error":code})),
    )
        .into_response()
}
fn bad(code: &str) -> Response {
    failure(StatusCode::BAD_REQUEST, code)
}
fn unavailable() -> Response {
    failure(StatusCode::SERVICE_UNAVAILABLE, "temporarily_unavailable")
}
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn grant_scope(scope: Option<&str>) -> Option<&'static str> {
    (scope.unwrap_or("notes").trim() == "notes").then_some("notes")
}

async fn authorize(
    State(s): State<Issuer>,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
) -> Response {
    match uri.query() {
        Some("asset=script") => return crate::web::consent_asset("consent/authorize.js"),
        Some("asset=style") => return crate::web::consent_asset("consent/authorize.css"),
        _ => (),
    }
    let Ok(Query(q)) = Query::<Request>::try_from_uri(&uri) else {
        return bad("invalid_request");
    };
    let Ok(icon) = s.valid_request(&q).await else {
        return bad("invalid_request");
    };
    let logo = logo::load(icon)
        .await
        .map(|bytes| {
            format!(
                "data:image/png;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes)
            )
        })
        .unwrap_or_default();
    let html = format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>MimePad access</title><link rel="stylesheet" href="/oauth/authorize?asset=style"></head>
<body><div id="root" data-client="{}" data-endpoint="{}" data-logo="{}"></div>
<script type="module" src="/oauth/authorize?asset=script"></script></body></html>"#,
        escape(&q.client_id),
        escape(&q.resource),
        logo
    );
    let status = StatusCode::OK;
    (
        status,
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::REFERRER_POLICY, "same-origin"),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; frame-ancestors 'none'; base-uri 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src data:; img-src data: 'self'; connect-src 'self'; form-action 'self'",
            ),
        ],
        Html(html),
    )
        .into_response()
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    username: Option<String>,
    decision: String,
    password: Option<String>,
    ticket: Option<String>,
    choice: Option<String>,
}
fn review_response(
    pending: &approval::Reviews,
    review: approval::Review,
    workspaces: Vec<Value>,
    status: StatusCode,
) -> Response {
    let Ok(ticket) = secret() else {
        return unavailable();
    };
    let user = review.username.clone();
    if !pending.insert(ticket.clone(), review) {
        return unavailable();
    }
    (
        status,
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({"ticket":ticket,"user":user,"workspaces":workspaces})),
    )
        .into_response()
}
async fn consent(
    State(s): State<Issuer>,
    headers: HeaderMap,
    Query(q): Query<Request>,
    Form(form): Form<Decision>,
) -> Response {
    if headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) != Some(s.origin.as_str()) {
        return failure(StatusCode::FORBIDDEN, "access_denied");
    }
    let Ok(icon) = s.valid_request(&q).await else {
        return bad("invalid_request");
    };
    let pending = match form.ticket.as_deref() {
        Some(key) => match s.pending.consume(key, &q) {
            Some(r) => Some(r),
            None => return failure(StatusCode::GONE, "expired"),
        },
        None => None,
    };
    let mut redirect = Url::parse(&q.redirect_uri).expect("validated redirect");
    redirect.query_pairs_mut().append_pair("iss", &s.origin);
    if let Some(state) = &q.state {
        redirect.query_pairs_mut().append_pair("state", state);
    }
    match form.decision.as_str() {
        "deny" => {
            redirect
                .query_pairs_mut()
                .append_pair("error", "access_denied");
        }
        "signin" if pending.is_none() => {
            let Ok(permit) = s.password_checks.clone().try_acquire_owned() else {
                return failure(StatusCode::TOO_MANY_REQUESTS, "temporarily_unavailable");
            };
            {
                let mut attempts = s.attempts.lock().unwrap();
                attempts.retain(|t| t.elapsed() < Duration::from_secs(60));
                if attempts.len() >= 30 {
                    return failure(StatusCode::TOO_MANY_REQUESTS, "temporarily_unavailable");
                }
                attempts.push_back(std::time::Instant::now());
            }
            // Check a real hash even for an unknown username, without allowing fallback login.
            let name = form.username.as_deref().unwrap_or_default();
            let Ok(Some(Account {
                id: user_id,
                username,
                password_hash: Some(encoded),
                ..
            })) = account(name).await
            else {
                return unavailable();
            };
            let known = username == name;
            let verified = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                let valid = crate::password::matches(&encoded, &form.password.unwrap_or_default());
                (valid && known).then_some(encoded)
            })
            .await;
            let encoded = match verified {
                Ok(Some(hash)) => hash,
                Ok(None) => return failure(StatusCode::FORBIDDEN, "access_denied"),
                Err(_) => return unavailable(),
            };
            let Ok(workspaces) = s
                .database(move |db| approval::workspaces(db, user_id))
                .await
            else {
                return unavailable();
            };
            let review = approval::Review {
                request: q,
                username,
                user: user_id,
                credential: hash(&encoded),
                snapshot: hash(&serde_json::to_string(&workspaces).unwrap()),
                started: std::time::Instant::now(),
            };
            return review_response(&s.pending, review, workspaces, StatusCode::OK);
        }
        "allow" => {
            let Some(r) = pending else {
                return failure(StatusCode::GONE, "expired");
            };
            let Ok(choice) = serde_json::from_str(form.choice.as_deref().unwrap_or_default())
            else {
                return bad("invalid_choice");
            };
            let logo = logo::load(icon).await;
            let code = match s
                .database(move |db| approval::issue(db, r, choice, logo))
                .await
            {
                Ok(approval::Outcome::Granted(code)) => code,
                Ok(approval::Outcome::Changed(review, spaces)) => {
                    return review_response(&s.pending, *review, spaces, StatusCode::CONFLICT);
                }
                Ok(approval::Outcome::Expired) => return failure(StatusCode::GONE, "expired"),
                Ok(approval::Outcome::Invalid) => return bad("invalid_choice"),
                Err(_) => return unavailable(),
            };
            redirect.query_pairs_mut().append_pair("code", &code);
        }
        _ => return bad("invalid_request"),
    }
    if headers
        .get(header::ACCEPT)
        .is_some_and(|v| v == "application/json")
    {
        return (
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({"redirect":redirect.as_str()})),
        )
            .into_response();
    }
    (
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::REFERRER_POLICY, "no-referrer"),
        ],
        Redirect::to(redirect.as_str()),
    )
        .into_response()
}

#[derive(Deserialize)]
struct Exchange {
    grant_type: String,
    client_id: String,
    resource: Option<String>,
    scope: Option<String>,
    code: Option<String>,
    redirect_uri: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
}

fn exchange(db: &mut Connection, form: Exchange, resource: &str) -> Result<Option<Value>> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let grant = if form.grant_type == "authorization_code" {
        let (Some(code), Some(redirect), Some(verifier)) =
            (form.code, form.redirect_uri, form.code_verifier)
        else {
            return Ok(None);
        };
        if !(43..=128).contains(&verifier.len())
            || !verifier
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
        {
            return Ok(None);
        }
        let record: Option<(i64, bool)> = tx
            .query_row(
                "SELECT id,exchanged FROM oauth_grants
             WHERE code_hash=? AND client=? AND resource=? AND redirect=?
               AND challenge=? AND code_exp>unixepoch()",
                params![
                    hash(&code),
                    form.client_id,
                    resource,
                    redirect,
                    hash(&verifier)
                ],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((id, used)) = record else {
            return Ok(None);
        };
        if used {
            tx.execute("DELETE FROM oauth_grants WHERE id=?", [id])?;
            tx.commit()?;
            return Ok(None);
        }
        tx.execute("UPDATE oauth_grants SET exchanged=1 WHERE id=?", [id])?;
        id
    } else {
        let Some(token) = form.refresh_token else {
            return Ok(None);
        };
        let digest = hash(&token);
        let record: Option<(i64, bool)> = tx
            .query_row(
                "SELECT g.id,t.used FROM oauth_tokens t
             JOIN oauth_grants g ON g.id=t.grant_id
             WHERE t.hash=? AND t.kind='refresh' AND t.expires>unixepoch()
               AND g.client=? AND g.resource=?",
                params![digest, form.client_id, resource],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((id, used)) = record else {
            return Ok(None);
        };
        if used {
            tx.execute("DELETE FROM oauth_grants WHERE id=?", [id])?;
            tx.commit()?;
            return Ok(None);
        }
        tx.execute("UPDATE oauth_tokens SET used=1 WHERE hash=?", [digest])?;
        id
    };
    tx.execute(
        "DELETE FROM oauth_tokens WHERE grant_id=? AND expires<=unixepoch()",
        [grant],
    )?;
    let scope: String = tx.query_row(
        "SELECT scope FROM oauth_grants WHERE id=?",
        [grant],
        |row| row.get(0),
    )?;
    // Legacy mixed grants retain only notebook access. Never promote other grants.
    if !scope.split_ascii_whitespace().any(|s| s == "notes") {
        return Ok(None);
    }
    let access = secret()?;
    let refresh = secret()?;
    for (token, kind, ttl) in [
        (&access, "access", ACCESS_LIFETIME),
        (&refresh, "refresh", REFRESH_LIFETIME),
    ] {
        tx.execute(
            "INSERT INTO oauth_tokens(hash,grant_id,kind,expires) VALUES(?,?,?,unixepoch()+?)",
            params![hash(token), grant, kind, ttl],
        )?;
    }
    tx.commit()?;
    Ok(Some(
        json!({"access_token":access,"refresh_token":refresh,"token_type":"Bearer","expires_in":ACCESS_LIFETIME,"scope":"notes"}),
    ))
}
async fn token(State(s): State<Issuer>, Form(form): Form<Exchange>) -> Response {
    if s.metadata_url
        .as_ref()
        .is_some_and(|id| id != &form.client_id)
    {
        return bad("invalid_client");
    }
    if !matches!(
        form.grant_type.as_str(),
        "authorization_code" | "refresh_token"
    ) {
        return bad("unsupported_grant_type");
    }
    if form.resource.as_ref().is_some_and(|r| r != &s.resource) {
        return bad("invalid_target");
    }
    if grant_scope(form.scope.as_deref()).is_none() {
        return bad("invalid_scope");
    }
    let resource = s.resource.clone();
    match s.database(move |db| exchange(db, form, &resource)).await {
        Ok(Some(tokens)) => (
            [
                (header::CACHE_CONTROL, "no-store"),
                (header::PRAGMA, "no-cache"),
            ],
            Json(tokens),
        )
            .into_response(),
        Ok(None) => bad("invalid_grant"),
        Err(_) => unavailable(),
    }
}
#[derive(Deserialize)]
struct Revocation {
    client_id: String,
    token: String,
}
async fn revoke(State(s): State<Issuer>, Form(form): Form<Revocation>) -> Response {
    if s.metadata_url
        .as_ref()
        .is_some_and(|id| id != &form.client_id)
    {
        return bad("invalid_client");
    }
    let resource = s.resource.clone();
    let removed = s
        .database(move |db| {
            db.execute(
                "DELETE FROM oauth_grants WHERE client=? AND resource=?
             AND id IN (SELECT grant_id FROM oauth_tokens WHERE hash=?)",
                params![form.client_id, resource, hash(&form.token)],
            )?;
            Ok(())
        })
        .await;
    match removed {
        Ok(()) => StatusCode::OK.into_response(),
        Err(_) => unavailable(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_metadata_destinations() {
        for addr in [
            "127.0.0.1",
            "10.1.2.3",
            "100.64.0.1",
            "169.254.1.1",
            "::1",
            "::ffff:127.0.0.1",
            "64:ff9b::a00:1",
            "fc00::1",
            "fe80::1",
            "2002::1",
        ] {
            assert!(!public_address(addr.parse().unwrap()), "{addr}");
        }
        for addr in ["1.1.1.1", "2606:4700:4700::1111"] {
            assert!(public_address(addr.parse().unwrap()), "{addr}");
        }
    }
}

#[tokio::test]
async fn account_model_prioritizes_named_users_and_omits_hashes() -> anyhow::Result<()> {
    std::fs::create_dir_all("tmp")?;
    let dir = tempfile::tempdir_in("tmp")?;
    let (repo, app) =
        crate::notes::Repository::open(dir.path(), &Url::parse("https://example.com/mcp")?).await?;
    let db = repo.connect()?;
    db.execute(
        "UPDATE users SET username='owner',password_hash='fallback' WHERE id=1",
        [],
    )?;
    crate::password::insert(&db, "alex", "fixture")?;
    app.scope(async || -> anyhow::Result<()> {
        let user = account("alex").await.unwrap().unwrap();
        assert_eq!(user.username, "alex");
        assert_eq!(user.password_hash.as_deref(), Some("fixture"));
        assert_eq!(
            serde_json::to_value(&user)?,
            serde_json::json!({"id":user.id, "username":"alex"})
        );
        assert_eq!(account("unknown").await.unwrap().unwrap().username, "owner");
        Ok(())
    })
    .await
}
