use anyhow::{Context, Result, ensure};
use axum::{Json, Router, routing::get};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{Client, StatusCode};
use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
};
use url::Url;

const OWNER: &str = "a-generated-owner-secret-used-only-in-tests";
struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn start(config: &Path) -> Result<Server> {
    let mut server = Server(
        Command::new(env!("CARGO_BIN_EXE_mimepad"))
            .env("MIMEPAD_DISABLE_UPDATE_CHECK", "1")
            .arg("--config")
            .arg(config)
            .env(
                "MIMEPAD_OWNER_SECRET",
                "this-legacy-env-setting-must-never-unlock-the-server",
            )
            .stderr(Stdio::piped())
            .spawn()?,
    );
    let mut ready = String::new();
    BufReader::new(server.0.stderr.take().unwrap()).read_line(&mut ready)?;
    ensure!(ready.starts_with("MimePad listening on"), "{ready}");
    Ok(server)
}
fn digest(s: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(s.as_bytes()))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owner_consent_and_persistent_grants() -> Result<()> {
    laravel_core::tls::install_crypto_provider();
    let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
    fs::create_dir_all(&scratch)?;
    let temp = tempfile::Builder::new()
        .prefix("oauth-db-")
        .tempdir_in(scratch)?;
    let data = temp.path().join("uncreated");
    let config = temp.path().join("config.toml");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let client_id = format!("http://{}/client.json", listener.local_addr()?);
    let callback = "https://client.example/callback";
    let doc = json!({"client_id":client_id,"redirect_uris":[callback],
        "token_endpoint_auth_method":"private_key_jwt","token_endpoint_auth_methods_supported":["none","private_key_jwt"]});
    tokio::spawn(async move {
        axum::serve(
            listener,
            Router::new().route("/client.json", get(async move || Json(doc))),
        )
        .await
        .unwrap()
    });
    // Reserve a public origin for this fixture before starting the process.
    let socket = std::net::TcpListener::bind("127.0.0.1:0")?;
    let addr = socket.local_addr()?;
    let origin = format!("http://{addr}");
    let resource = format!("{origin}/mcp");
    use argon2::{Argon2, PasswordHasher, password_hash::SaltString};
    let salt = SaltString::encode_b64(b"salt-for-test-only").unwrap();
    let owner_hash = Argon2::default()
        .hash_password(OWNER.as_bytes(), &salt)
        .unwrap()
        .to_string();
    fs::write(
        &config,
        format!(
            "listen='{addr}'\nrepository_path={data:?}\n[oauth]\nresource='{resource}'\nclient_metadata_url='{client_id}'\nowner_password_hash='{owner_hash}'\n"
        ),
    )?;
    drop(socket);
    let first = start(&config)?;
    let http = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let metadata: Value = http
        .get(format!("{origin}/.well-known/oauth-authorization-server"))
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(metadata["issuer"], origin);
    assert_eq!(metadata["scopes_supported"], json!(["notes"]));
    assert_eq!(metadata["client_id_metadata_document_supported"], true);
    let auth = metadata["authorization_endpoint"].as_str().unwrap();
    let token = metadata["token_endpoint"].as_str().unwrap();
    let revoke = metadata["revocation_endpoint"].as_str().unwrap();
    let verifier = "S".repeat(48);
    let challenge = digest(&verifier);
    let mut request = Url::parse(auth)?;
    request.query_pairs_mut().extend_pairs([
        ("client_id", client_id.as_str()),
        ("redirect_uri", callback),
        ("resource", &resource),
        ("response_type", "code"),
        ("code_challenge_method", "S256"),
        ("code_challenge", &challenge),
        ("scope", "notes"),
        ("state", "from-client"),
    ]);
    let invalid = request.as_str().replace("client.example", "wrong.example");
    assert_eq!(http.get(invalid).send().await?.status(), 400);
    assert!(
        http.get(request.clone())
            .send()
            .await?
            .text()
            .await?
            .contains("Allow access")
    );
    assert!(
        !http
            .get(request.clone())
            .send()
            .await?
            .text()
            .await?
            .contains("value=\"owner\"")
    );
    let approve = |decision, owner| {
        http.post(request.clone()).header("origin", &origin).form(&[
            ("decision", decision),
            ("username", "owner"),
            ("owner_secret", owner),
            ("notes", "allow"),
        ])
    };
    assert_eq!(approve("allow", "incorrect").send().await?.status(), 403);
    assert_eq!(
        http.post(request.clone())
            .form(&[("decision", "allow"), ("owner_secret", OWNER)])
            .send()
            .await?
            .status(),
        403
    );
    let denied = approve("deny", "").send().await?;
    assert!(
        denied.headers()["location"]
            .to_str()?
            .contains("error=access_denied")
    );
    let authorize = async || -> Result<String> {
        let response = approve("allow", OWNER).send().await?;
        assert_eq!(response.status(), 303);
        let location = Url::parse(response.headers()["location"].to_str()?)?;
        assert!(location.as_str().starts_with(callback));
        let params: std::collections::HashMap<_, _> = location.query_pairs().collect();
        assert_eq!(params["state"], "from-client");
        assert_eq!(params["iss"], origin);
        Ok(params["code"].to_string())
    };
    let redeem = |code: &str, verifier: &str| {
        http.post(token).form(&[
            ("client_id", &client_id),
            ("grant_type", &"authorization_code".to_owned()),
            ("code", &code.to_owned()),
            ("code_verifier", &verifier.to_owned()),
            ("redirect_uri", &callback.to_owned()),
            ("resource", &resource),
        ])
    };
    let refresh = |key: &str| {
        http.post(token).form(&[
            ("client_id", client_id.as_str()),
            ("grant_type", "refresh_token"),
            ("refresh_token", key),
        ])
    };
    let code = authorize().await?;
    assert_eq!(redeem(&code, &"X".repeat(48)).send().await?.status(), 400);
    let issued: Value = redeem(&code, &verifier)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let access = issued["access_token"].as_str().unwrap();
    let original_refresh = issued["refresh_token"].as_str().unwrap();
    let mcp = |key: &str, method: &str, params: Value| {
        http.post(&resource)
            .bearer_auth(key)
            .header("accept", "application/json, text/event-stream")
            .header("mcp-protocol-version", "2025-11-25")
            .json(&json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}))
    };
    assert_eq!(
        mcp(original_refresh, "ping", json!({}))
            .send()
            .await?
            .status(),
        401
    );
    let create = mcp(
        access,
        "tools/call",
        json!({"name":"create_note","arguments":{"workspace_id":1,"folder":"drafts","content":"persisted"}}),
    )
    .send()
    .await?
    .error_for_status()?
    .json::<Value>()
    .await?;
    assert_eq!(create["result"]["structuredContent"]["folder"], "drafts");
    let db = Connection::open(data.join("mimepad.sqlite3"))?;
    for (raw, kind) in [(access, "access"), (original_refresh, "refresh")] {
        let stored: String =
            db.query_row("SELECT hash FROM oauth_tokens WHERE kind=?", [kind], |r| {
                r.get(0)
            })?;
        assert_eq!(stored, digest(raw));
    }
    assert_eq!(
        db.query_row("SELECT code_hash FROM oauth_grants", [], |r| r
            .get::<_, String>(0))?,
        digest(&code)
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM folders WHERE workspace_id=1",
            [],
            |r| r.get::<_, i64>(0)
        )?,
        1
    );
    db.execute(
        "INSERT INTO users(username,password_hash) VALUES('alice',?)",
        [&owner_hash],
    )?;
    let user_consent = |permission| {
        http.post(request.clone()).header("origin", &origin).form(&[
            ("decision", "allow"),
            ("username", "alice"),
            ("owner_secret", OWNER),
            (permission, "allow"),
        ])
    };
    assert_eq!(user_consent("agents").send().await?.status(), 422);
    let response = user_consent("notes").send().await?;
    let location = Url::parse(response.headers()["location"].to_str()?)?;
    let alice_code = location.query_pairs().find(|(k, _)| k == "code").unwrap().1;
    let issued: Value = redeem(&alice_code, &verifier)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let alice = issued["access_token"].as_str().unwrap();
    let list = mcp(
        alice,
        "tools/call",
        json!({"name":"list_folders","arguments":{"workspace_id":2}}),
    )
    .send()
    .await?
    .json::<Value>()
    .await?;
    assert_eq!(list["result"]["structuredContent"]["folders"], json!([]));
    let created = mcp(
        alice,
        "tools/call",
        json!({"name":"create_note","arguments":{"workspace_id":2,"folder":"drafts","content":"private"}}),
    )
    .send()
    .await?
    .json::<Value>()
    .await?;
    assert_eq!(created["result"]["structuredContent"]["folder"], "drafts");
    let other=mcp(alice,"tools/call",json!({"name":"read_note","arguments":{"workspace_id":2,"note_id":create["result"]["structuredContent"]["note_id"]}})).send().await?.json::<Value>().await?;
    assert!(other.to_string().contains("note does not exist"));
    drop(first);
    // The imported password lives in SQLite. Simulate an unconfigured owner.
    let enabled_config = fs::read_to_string(&config)?;
    assert!(!enabled_config.contains("owner_password_hash"));
    assert_eq!(
        db.query_row("SELECT password_hash FROM users WHERE id=1", [], |r| r
            .get::<_, String>(
            0
        ))?,
        owner_hash
    );
    db.execute("UPDATE users SET password_hash=NULL WHERE id=1", [])?;
    let locked = start(&config)?;
    assert_eq!(http.get(request.clone()).send().await?.status(), 503);
    assert_eq!(approve("allow", OWNER).send().await?.status(), 503);
    assert_eq!(refresh(original_refresh).send().await?.status(), 503);
    assert_eq!(mcp(access, "ping", json!({})).send().await?.status(), 401);
    drop(locked);
    db.execute("UPDATE users SET password_hash=? WHERE id=1", [&owner_hash])?;
    // Existing grants survive switching from pinned to open CIMD. A second
    // client cannot refresh another client's token, even in open mode.
    let open_config = enabled_config
        .lines()
        .filter(|l| !l.starts_with("client_metadata_url="))
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&config, open_config)?;
    let open = start(&config)?;
    assert_eq!(http.get(request.clone()).send().await?.status(), 400); // HTTP loopback metadata
    assert_eq!(mcp(access, "ping", json!({})).send().await?.status(), 200);
    let wrong = http
        .post(token)
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", "https://other.example/client.json"),
            ("refresh_token", original_refresh),
        ])
        .send()
        .await?;
    assert_eq!(wrong.status(), 400);
    assert_eq!(wrong.json::<Value>().await?["error"], "invalid_grant");
    drop(open);
    fs::write(&config, enabled_config)?;
    fs::create_dir(data.join("appeared-later"))?;
    let _second = start(&config)?;
    let read = mcp(
        access,
        "tools/call",
        json!({"name":"read_note","arguments":{"workspace_id":1,"note_id":create["result"]["structuredContent"]["note_id"]}}),
    )
    .send()
    .await?
    .error_for_status()?
    .json::<Value>()
    .await?;
    assert_eq!(
        read["result"]["structuredContent"]["content"],
        "1\tpersisted\n"
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM folders WHERE workspace_id=1",
            [],
            |r| r.get::<_, i64>(0)
        )?,
        1
    );
    db.execute("UPDATE oauth_grants SET scope='agents' WHERE user_id=1", [])?;
    assert_eq!(mcp(access, "ping", json!({})).send().await?.status(), 403);
    assert_eq!(refresh(original_refresh).send().await?.status(), 400);
    db.execute(
        "UPDATE oauth_grants SET scope='notes agents' WHERE user_id=1",
        [],
    )?;
    assert_eq!(mcp(access, "ping", json!({})).send().await?.status(), 200);
    let upgrade = http
        .post(token)
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id.as_str()),
            ("refresh_token", original_refresh),
            ("scope", "notes agents"),
        ])
        .send()
        .await?;
    assert_eq!(upgrade.status(), 400);
    let rotated: Value = refresh(original_refresh)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(rotated["scope"], "notes");
    assert_ne!(issued["refresh_token"], rotated["refresh_token"]);
    assert_eq!(refresh(original_refresh).send().await?.status(), 400);
    assert_eq!(
        mcp(rotated["access_token"].as_str().unwrap(), "ping", json!({}))
            .send()
            .await?
            .status(),
        401
    );
    let fresh = authorize().await?;
    let issued: Value = redeem(&fresh, &verifier)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let access = issued["access_token"]
        .as_str()
        .context("missing access token")?;
    assert_eq!(
        http.post(revoke)
            .form(&[("client_id", client_id.as_str()), ("token", access)])
            .send()
            .await?
            .status(),
        StatusCode::OK
    );
    assert_eq!(mcp(access, "ping", json!({})).send().await?.status(), 401);
    assert_eq!(redeem(&fresh, &verifier).send().await?.status(), 400);
    let mut unscoped = request.clone();
    unscoped.set_query(None);
    unscoped
        .query_pairs_mut()
        .extend_pairs(request.query_pairs().filter(|(k, _)| k != "scope"));
    let combined = Url::parse(
        &request
            .as_str()
            .replace("scope=notes", "scope=notes+agents"),
    )?;
    let html = http.get(request.clone()).send().await?.text().await?;
    assert!(html.contains(r#"name="notes" value="allow"> Notes</label>"#));
    assert!(!html.contains("Agents"));
    for (url, choices, expected) in [
        (request.clone(), vec![], None),
        (request.clone(), vec!["agents"], None),
        (combined, vec!["notes"], None),
        (unscoped.clone(), vec!["notes", "agents"], None),
        (unscoped, vec!["notes"], Some("notes")),
    ] {
        let rejected_status = if choices.contains(&"agents") {
            422
        } else {
            400
        };
        let mut fields = vec![
            ("decision", "allow"),
            ("username", "owner"),
            ("owner_secret", OWNER),
        ];
        fields.extend(choices.into_iter().map(|name| (name, "allow")));
        let response = http
            .post(url)
            .header("origin", &origin)
            .form(&fields)
            .send()
            .await?;
        let Some(expected) = expected else {
            assert_eq!(response.status(), rejected_status);
            assert!(response.headers().get("location").is_none());
            continue;
        };
        let location = Url::parse(response.headers()["location"].to_str()?)?;
        let code = location.query_pairs().find(|(k, _)| k == "code").unwrap().1;
        // A client may repeat its original request at code exchange.
        let tokens = http
            .post(token)
            .form(&[
                ("grant_type", "authorization_code"),
                ("client_id", client_id.as_str()),
                ("code", code.as_ref()),
                ("code_verifier", verifier.as_str()),
                ("redirect_uri", callback),
                ("scope", "notes"),
            ])
            .send()
            .await?
            .error_for_status()?
            .json::<Value>()
            .await?;
        assert_eq!(tokens["scope"], expected);
    }
    Ok(())
}

#[tokio::test]
async fn notebook_browser_sessions() -> Result<()> {
    laravel_core::tls::install_crypto_provider();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
    fs::create_dir_all(&root)?;
    let dir = tempfile::tempdir_in(root)?;
    let socket = std::net::TcpListener::bind("127.0.0.1:0")?;
    let addr = socket.local_addr()?;
    let origin = format!("http://{addr}");
    let config = dir.path().join("config.toml");
    let data = dir.path().join("data");
    fs::write(
        &config,
        format!("listen='{addr}'\nrepository_path={data:?}\nbase_url='{origin}'\n"),
    )?;
    let mut setup = Command::new(env!("CARGO_BIN_EXE_mimepad"))
        .arg("--config")
        .arg(&config)
        .args(["adduser", "alex", "--password-stdin"])
        .stdin(Stdio::piped())
        .spawn()?;
    std::io::Write::write_all(&mut setup.stdin.take().unwrap(), OWNER.as_bytes())?;
    assert!(setup.wait()?.success());
    drop(socket);
    let _server = start(&config)?;
    let client = Client::new();
    for path in [
        "/notes/42",
        "/drawings/12",
        "/w/personal",
        "/w/personal/notes/42",
        "/api/attachments/1",
        "/api/w/1/library",
    ] {
        let missing = client.get(format!("{origin}{path}")).send().await?;
        assert_eq!(missing.status(), 404, "{path}");
        assert_eq!(missing.headers()["cache-control"], "no-store");
        assert!(missing.bytes().await?.is_empty());
    }
    for path in ["/", "/invite"] {
        let page = client
            .get(format!("{origin}{path}"))
            .send()
            .await?
            .error_for_status()?;
        assert!(
            page.headers()["content-security-policy"]
                .to_str()?
                .contains("default-src 'self'")
        );
        let html = page.text().await?;
        assert!(html.contains("<title>MimePad</title>") && !html.contains("storybook"));
        let script = html
            .split("src=\"/assets/")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap();
        let asset = client
            .get(format!("{origin}/assets/{script}"))
            .send()
            .await?
            .error_for_status()?;
        assert!(
            asset.headers()["content-type"]
                .to_str()?
                .contains("javascript")
        );
    }
    let renderer = client
        .get(format!("{origin}/assets/plantuml/index.html"))
        .send()
        .await?
        .error_for_status()?;
    let policy = renderer.headers()["content-security-policy"].to_str()?;
    assert!(
        policy.contains("sandbox allow-scripts")
            && policy.contains("default-src 'none'")
            && !policy.contains("allow-same-origin")
    );
    assert_eq!(renderer.headers()["cache-control"], "no-cache");
    let session = format!("{origin}/api/session");
    let profile = || client.get(&session);
    assert_eq!(
        client
            .post(&session)
            .header("Origin", &origin)
            .json(&json!({"username":"owner","password":OWNER}))
            .send()
            .await?
            .status(),
        401
    );
    let credentials = json!({"username":"alex","password":OWNER});
    assert_eq!(profile().send().await?.status(), 401);
    assert_eq!(
        client
            .post(&session)
            .json(&credentials)
            .send()
            .await?
            .status(),
        403
    );
    let login = client
        .post(&session)
        .header("Origin", &origin)
        .json(&credentials)
        .send()
        .await?;
    assert_eq!(login.status(), 200);
    let cookie = login.headers()["set-cookie"].to_str()?.to_owned();
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Lax"));
    let cookie = cookie.split(';').next().unwrap();
    let current = || profile().header("Cookie", cookie);
    for path in ["/settings", "/settings/mcp"] {
        let response = client.get(format!("{origin}{path}")).send().await?;
        assert_eq!(response.status(), 200);
        assert!(response.text().await?.contains("id=\"root\""));
    }
    let connections = format!("{origin}/api/connections");
    assert_eq!(client.get(&connections).send().await?.status(), 401);
    let list_connections = || client.get(&connections).header("Cookie", cookie).send();
    let cache = Connection::open(data.join("mimepad.sqlite3"))?;
    cache.execute_batch("INSERT INTO oauth_grants(user_id,client,resource,redirect,challenge,code_hash,code_exp,exchanged)
        VALUES(1,'https://client.test/meta','url','callback','challenge','not-for-the-ui',999,1);
        INSERT INTO oauth_tokens VALUES('hidden-refresh',1,'refresh',unixepoch()+3600,0);")?;
    assert_eq!(
        list_connections().await?.json::<Value>().await?["grants"],
        json!([])
    );
    cache.execute(
        "UPDATE oauth_grants SET resource=?",
        [format!("{origin}/mcp")],
    )?;
    let identifier: String =
        cache.query_row("SELECT connection_id FROM oauth_grants", [], |r| r.get(0))?;
    cache.execute("UPDATE oauth_grants SET resource='unavailable'", [])?;
    assert_eq!(
        client
            .delete(format!("{connections}/{identifier}"))
            .header("Cookie", cookie)
            .header("Origin", &origin)
            .send()
            .await?
            .status(),
        404
    );
    cache.execute(
        "UPDATE oauth_grants SET resource=?",
        [format!("{origin}/mcp")],
    )?;
    let data1 = list_connections().await?.json::<Value>().await?;
    assert_eq!(data1["endpoint"], format!("{origin}/mcp"));
    assert_eq!(data1["grants"][0]["spaces"][0]["name"], "Personal");
    assert_eq!(data1["grants"][0]["spaces"][0]["folders"], "all");
    assert!(
        !data1.to_string().contains("hidden-refresh")
            && !data1.to_string().contains("not-for-the-ui")
    );
    let revoke_url = format!(
        "{connections}/{}",
        data1["grants"][0]["id"].as_str().unwrap()
    );
    let revoke = || client.delete(&revoke_url).header("Cookie", cookie);
    assert_eq!(revoke().send().await?.status(), 403);
    assert_eq!(
        revoke().header("Origin", &origin).send().await?.status(),
        204
    );
    assert_eq!(
        list_connections().await?.json::<Value>().await?["grants"],
        json!([])
    );
    assert_eq!(
        cache.query_row("SELECT count(*) FROM oauth_tokens", [], |r| r
            .get::<_, i64>(0))?,
        0
    );
    cache.execute_batch("INSERT INTO oauth_grants(user_id,client,resource,redirect,challenge,code_hash,code_exp,exchanged)
        VALUES(1,'https://client.test/meta','url','callback','challenge','replacement',999,1);")?;
    cache.execute_batch("UPDATE oauth_grants SET access_mode='all'; INSERT INTO oauth_tokens VALUES('second-refresh',1,'refresh',unixepoch()+3600,0);")?;
    cache.execute(
        "UPDATE oauth_grants SET resource=?",
        [format!("{origin}/mcp")],
    )?;
    assert_eq!(
        revoke().header("Origin", &origin).send().await?.status(),
        404
    );
    let future = list_connections().await?.json::<Value>().await?;
    assert_eq!(future["grants"][0]["future"], true);
    assert_eq!(future["grants"][0]["spaces"][0]["name"], "Personal");
    assert!(!cache.prepare("SELECT 1 FROM release_cache")?.exists([])?);
    cache.execute(
        "INSERT INTO release_cache VALUES(1,unixepoch(),?)",
        ["v999.0.0"],
    )?;
    let account = current().send().await?.json::<Value>().await?;
    assert_eq!(account["release"]["current"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        account["release"]["available"],
        json!({"version":"999.0.0","changelog":"https://github.com/HashNuke/mimepad/releases/tag/v999.0.0"})
    );
    cache.execute(
        "UPDATE release_cache SET tag=?",
        [concat!("v", env!("CARGO_PKG_VERSION"))],
    )?;
    assert_eq!(
        current().send().await?.json::<Value>().await?["release"],
        json!({"current":env!("CARGO_PKG_VERSION")})
    );
    assert_eq!(
        current().send().await?.json::<Value>().await?["username"],
        "alex"
    );
    assert_eq!(
        current()
            .header("X-Mimepad-Session", "previous-login")
            .send()
            .await?
            .status(),
        401
    );
    let spaces = format!("{origin}/api/workspaces");
    let list = client.get(&spaces).header("Cookie", cookie).send().await?;
    assert_eq!(list.status(), 200);
    assert_eq!(list.json::<Value>().await?["spaces"][0]["slug"], "personal");
    let send = |id: i64, body: Value| {
        client
            .post(format!("{spaces}/{id}"))
            .header("Cookie", cookie)
            .header("Origin", &origin)
            .json(&body)
            .send()
    };
    let created = send(0, json!({"kind":"create","value":"First team"}))
        .await?
        .json::<Value>()
        .await?;
    let id = created["id"].as_i64().unwrap();
    let updated = list_connections().await?.json::<Value>().await?;
    assert_eq!(updated["grants"][0]["spaces"].as_array().unwrap().len(), 2);
    cache.execute("DELETE FROM oauth_grants", [])?;
    let link = send(id, json!({"kind":"link","role":"editor"}))
        .await?
        .json::<Value>()
        .await?;
    let token = &link["token"];
    let register = client
        .post(format!("{origin}/api/register"))
        .header("Origin", &origin)
        .json(&json!({"token":token,"username":"newcomer","password":"demo-password"}))
        .send()
        .await?;
    assert_eq!(register.status(), 200);
    let account = register.headers()["set-cookie"]
        .to_str()?
        .split(';')
        .next()
        .unwrap();
    for i in 0..2 {
        cache.execute("INSERT INTO oauth_grants(user_id,client,resource,redirect,challenge,code_hash,code_exp,exchanged,access_mode)
       VALUES(1,'https://client.test/meta',?,'callback','challenge',?,999,1,'selected')",rusqlite::params![format!("{origin}/mcp"),format!("grant{i}")])?;
        let grant = cache.last_insert_rowid();
        cache.execute("INSERT INTO grant_workspaces VALUES(?,?,1)", [grant, id])?;
        cache.execute(
            "INSERT INTO oauth_tokens VALUES(?,?,'access',unixepoch()+3600,0)",
            rusqlite::params![format!("token{i}"), grant],
        )?;
    }
    let mine = list_connections().await?.json::<Value>().await?;
    assert_eq!(mine["grants"].as_array().unwrap().len(), 2);
    assert_eq!(mine["grants"][0]["spaces"][0]["name"], "First team");
    assert_eq!(
        client
            .get(&connections)
            .header("Cookie", account)
            .send()
            .await?
            .json::<Value>()
            .await?["grants"],
        json!([])
    );
    let target = format!(
        "{connections}/{}",
        mine["grants"][0]["id"].as_str().unwrap()
    );
    for (actor, expected) in [(account, 404), (cookie, 204)] {
        assert_eq!(
            client
                .delete(&target)
                .header("Cookie", actor)
                .header("Origin", &origin)
                .send()
                .await?
                .status(),
            expected
        );
    }
    assert_eq!(
        list_connections().await?.json::<Value>().await?["grants"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    cache.execute("DELETE FROM oauth_grants", [])?;
    let join = || {
        client
            .post(format!("{spaces}/0"))
            .header("Origin", &origin)
            .header("Cookie", account)
            .json(&json!({"kind":"accept","value":token}))
            .send()
    };
    assert_eq!(join().await?.status(), 200);
    assert_eq!(join().await?.status(), 404);
    assert_eq!(
        send(id, json!({"kind":"remove","value":"newcomer","user_id":1}))
            .await?
            .status(),
        422
    );
    assert_eq!(
        client
            .delete(&session)
            .header("Cookie", account)
            .header("Origin", &origin)
            .send()
            .await?
            .status(),
        204
    );
    library_workflow(&client, &origin, cookie).await?;
    let db = Connection::open(data.join("mimepad.sqlite3"))?;
    db.execute("UPDATE browser_sessions SET expires=unixepoch()-1", [])?;
    assert_eq!(current().send().await?.status(), 401);
    db.execute("UPDATE browser_sessions SET expires=unixepoch()+100", [])?;
    assert_eq!(current().send().await?.status(), 200);
    let logout = || client.delete(&session).header("Cookie", cookie);
    assert_eq!(logout().send().await?.status(), 403);
    assert_eq!(
        logout().header("Origin", &origin).send().await?.status(),
        204
    );
    assert_eq!(current().send().await?.status(), 401);
    let relogin = client
        .post(&session)
        .header("Origin", &origin)
        .json(&credentials)
        .send()
        .await?;
    assert_eq!(relogin.status(), 200);
    db.execute("UPDATE users SET password_hash=NULL WHERE id=1", [])?;
    assert_eq!(
        db.query_row("SELECT count(*) FROM browser_sessions", [], |row| row
            .get::<_, i64>(0))?,
        0
    );
    Ok(())
}

async fn library_workflow(client: &Client, origin: &str, cookie: &str) -> Result<()> {
    let api = format!("{origin}/api/library");
    let get = || client.get(&api).header("Cookie", cookie);
    let send = |body: Value| {
        client
            .post(&api)
            .header("Origin", origin)
            .header("Cookie", cookie)
            .json(&body)
    };
    assert_eq!(client.get(&api).send().await?.status(), 401);
    let empty = get()
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    assert_eq!(empty["documents"], json!([]));
    let folder = "Alice's 100%_notes";
    let title = "O'Reilly & friends";
    let created = send(json!({"op":"create","kind":"note","folder":folder,"title":title}))
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    let id = created["id"].as_i64().unwrap();
    let address = format!("{origin}/w/personal/notes/{id}");
    assert_eq!(created["url"], address);
    let direct = |path: String| client.get(path).header("Cookie", cookie).send();
    assert_eq!(direct(address.clone()).await?.status(), 200);
    assert_eq!(
        direct(format!("{origin}/w/first-team/notes/{id}"))
            .await?
            .status(),
        404
    );
    assert_eq!(
        direct(format!("{origin}/notes/{id}")).await?.url().as_str(),
        address
    );
    for body in [
        json!({"op":"save","kind":"note","id":99999,"revision":1,"content":"gone"}),
        json!({"op":"rename","kind":"note","id":99999,"title":"gone"}),
        json!({"op":"purge","id":99999}),
    ] {
        assert_eq!(send(body).send().await?.status(), 404);
    }
    let save =
        json!({"op":"save","kind":"note","id":id,"revision":1,"content":"# Hi\r\nuser_id\n"});
    assert_eq!(send(save.clone()).send().await?.status(), 200);
    assert_eq!(send(save).send().await?.status(), 409);
    assert_eq!(
        send(json!({"op":"star","kind":"note","id":id,"starred":true}))
            .send()
            .await?
            .status(),
        200
    );
    let snapshot = get().send().await?.json::<Value>().await?;
    assert!(snapshot["documents"][0].get("content").is_none());
    let doc = &direct(format!("{origin}/api/w/1/notes/{id}"))
        .await?
        .json::<Value>()
        .await?;
    assert_eq!(doc["folder"], folder);
    assert_eq!(doc["content"], "# Hi\r\nuser_id\n");
    assert_eq!(doc["title"], title);
    assert_eq!(doc["starred"], true);
    assert_eq!(doc["revision"], 2);
    let unchanged =
        send(json!({"op":"save","kind":"note","id":id,"revision":2,"content":doc["content"]}))
            .send()
            .await?
            .json::<Value>()
            .await?;
    assert_eq!(unchanged["revision"], 2);
    assert_eq!(
        get().send().await?.json::<Value>().await?["documents"][0]["updated"],
        doc["updated"]
    );
    for change in [
        json!({"op":"folder","name":"Reading"}),
        json!({"op":"color","folder":"Reading","color":"teal"}),
        json!({"op":"move","kind":"note","id":id,"folder":"Reading"}),
        json!({"op":"renameFolder","folder":"Reading","name":"Research"}),
        json!({"op":"rename","kind":"note","id":id,"title":"Updated"}),
        json!({"op":"duplicate","kind":"note","id":id,"title":"Copy"}),
    ] {
        send(change).send().await?.error_for_status()?;
    }
    let snapshot = get()
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    let docs = snapshot["documents"].as_array().unwrap();
    assert_eq!(docs.len(), 2);
    assert_ne!(docs[0]["id"], docs[1]["id"]);
    assert!(
        docs.iter()
            .all(|d| d["folder"] == "Research" && d["snippet"] == "# Hi\r\nuser_id\n")
    );
    assert_eq!(
        send(json!({"op":"timeZone","zone":"Asia/Kolkata"}))
            .send()
            .await?
            .status(),
        200
    );
    assert_eq!(
        send(json!({"op":"folder","name":folder,"user_id":2}))
            .send()
            .await?
            .status(),
        422
    );
    Ok(())
}
