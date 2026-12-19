use anyhow::{Context, Result, bail, ensure};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{net::UnixStream, sync::Mutex, time::timeout};
use tokio_tungstenite::{WebSocketStream, client_async, tungstenite::Message};

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub socket: Option<PathBuf>,
    // Keep accepting the legacy TOML key when loading existing configurations.
    #[serde(rename = "cwd")]
    _legacy_cwd: Option<PathBuf>,
}

pub struct Codex {
    config: Config,
    // Serialize the busy check and turn submission across MimePad clients.
    submit: Mutex<()>,
}

struct Connection {
    ws: WebSocketStream<UnixStream>,
    request_id: u64,
}

impl Connection {
    async fn connect(path: &Path) -> Result<Self> {
        let stream = UnixStream::connect(path)
            .await
            .with_context(|| format!("connect to Codex daemon at {}", path.display()))?;
        let (ws, _) = client_async("ws://localhost/", stream).await?;
        let mut conn = Self { ws, request_id: 0 };
        conn.call("initialize", json!({"clientInfo":{"name":"mimepad","version":env!("CARGO_PKG_VERSION")},"capabilities":{"experimentalApi":true}})).await?;
        conn.send(json!({"method":"initialized"})).await?;
        Ok(conn)
    }

    async fn send(&mut self, data: Value) -> Result<()> {
        self.ws.send(Message::Text(data.to_string().into())).await?;
        Ok(())
    }

    async fn receive(&mut self) -> Result<Value> {
        while let Some(frame) = self.ws.next().await {
            match frame? {
                Message::Text(s) => return Ok(serde_json::from_str(&s)?),
                Message::Close(_) => break,
                Message::Ping(_) => self.ws.flush().await?,
                _ => (),
            }
        }
        bail!("Codex daemon disconnected")
    }

    // This client handles conversation turns and cannot grant interactive approvals.
    async fn handle_server_request(&mut self, msg: &Value) -> Result<()> {
        if msg.get("method").is_some()
            && let Some(id) = msg.get("id")
        {
            self.send(json!({"id":id,"error":{"code":-32601,"message":"Interactive request unsupported by MimePad"}})).await?;
        }
        Ok(())
    }

    async fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.request_id += 1;
        let id = self.request_id;
        timeout(Duration::from_secs(30), async {
            self.send(json!({"id":id,"method":method,"params":params}))
                .await?;
            loop {
                let v = self.receive().await?;
                if v.get("method").is_none() && v["id"].as_u64() == Some(id) {
                    if let Some(err) = v.get("error") {
                        bail!(
                            "{method}: {}",
                            err["message"].as_str().unwrap_or("Codex RPC error")
                        );
                    }
                    return v.get("result").cloned().context("missing Codex result");
                }
                self.handle_server_request(&v).await?;
            }
        })
        .await
        .with_context(|| format!("timed out waiting for {method}"))?
    }

    async fn read_thread(&mut self, id: &str, include_turns: bool) -> Result<Value> {
        let params = json!({"threadId": id, "includeTurns": include_turns});
        // On the first turn, Codex may accept work before its history store is ready.
        for delay_ms in [50, 100, 200, 400, 800] {
            match self.call("thread/read", params.clone()).await {
                Err(err) => {
                    let message = err.to_string();
                    let empty_rollout =
                        message.contains("rollout") && message.ends_with("is empty");
                    if !empty_rollout && !message.ends_with("list_turns is not supported yet") {
                        return Err(err);
                    }
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                }
                Ok(result) => return Ok(result),
            }
        }
        self.call("thread/read", params).await
    }

    async fn enqueue(&mut self, id: &str, message: &str) -> Result<Value> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes)
            .map_err(|e| anyhow::anyhow!("generate queue message ID: {e}"))?;
        let nonce = u128::from_be_bytes(bytes);
        let reply = self
            .call(
                "thread/queue/add",
                json!({
                    "threadId":id, "clientUserMessageId":format!("mimepad-{nonce:032x}"),
                    "input":[{"type":"text","text":message}]
                }),
            )
            .await?;
        let submission = reply["queuedSubmission"]["id"]
            .as_str()
            .context("missing Codex queue submission ID")?;
        Ok(json!({"agent":"codex","thread_id":id,"queue_id":submission,"status":"queued"}))
    }

    async fn send_while_active(
        &mut self,
        id: &str,
        message: &str,
        queue: bool,
        overrides: bool,
    ) -> Result<Value> {
        ensure!(
            !overrides,
            "Codex cannot change model or reasoning effort for an active turn or queued submission. Omit those options or send them after the turn finishes."
        );
        if queue {
            return self.enqueue(id, message).await;
        }
        let history = self.read_thread(id, true).await?;
        let turn = history["thread"]["turns"]
            .as_array()
            .and_then(|turns| turns.last())
            .filter(|turn| turn["status"] == "inProgress")
            .and_then(|turn| turn["id"].as_str())
            .context("Codex active turn changed before steering. Retry send_to_thread.")?;
        let reply = self.call("turn/steer", json!({"threadId":id, "expectedTurnId":turn, "input":[{"type":"text","text":message}]})).await?;
        Ok(
            json!({"agent":"codex","thread_id":id,"turn_id":reply["turnId"].as_str().context("missing Codex steered turn ID")?,"status":"steered"}),
        )
    }

    async fn resolve_model(
        &mut self,
        model: &str,
        provider: Option<&str>,
        effort: Option<&str>,
    ) -> Result<String> {
        let mut cursor = Value::Null;
        loop {
            let page = self
                .call(
                    "model/list",
                    json!({"cursor":cursor,"includeHidden":true,"modelProvider":provider}),
                )
                .await?;
            if let Some(entry) = data(&page)?
                .iter()
                .find(|entry| entry["id"] == model || entry["model"] == model)
            {
                if let Some(level) = effort {
                    ensure!(
                        entry["supportedReasoningEfforts"]
                            .as_array()
                            .is_some_and(|levels| levels
                                .iter()
                                .any(|v| v["reasoningEffort"] == level)),
                        "unsupported reasoning_effort {level} for Codex model {model}"
                    );
                }
                return Ok(entry["model"]
                    .as_str()
                    .context("missing Codex model name")?
                    .to_owned());
            }
            cursor = page["nextCursor"].clone();
            ensure!(!cursor.is_null(), "unsupported Codex model: {model}");
        }
    }

    async fn follow_turn(mut self, turn_id: &str) -> Result<()> {
        loop {
            let msg = self.receive().await?;
            if msg["method"] == "turn/completed" && msg["params"]["turn"]["id"] == turn_id {
                return Ok(());
            }
            self.handle_server_request(&msg).await?;
        }
    }
}

fn data(page: &Value) -> Result<&Vec<Value>> {
    page["data"].as_array().context("invalid Codex page")
}

fn summary(thread: &Value) -> Result<Value> {
    Ok(
        json!({"thread_id":thread["id"].as_str().context("missing Codex thread ID")?,
        "agent":"codex","title":thread["name"],"preview":thread["preview"],
        "status":thread["status"],"model":thread["model"],"cwd":thread["cwd"],
        "updated_at":thread["updatedAt"]}),
    )
}

impl Codex {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            submit: Mutex::new(()),
        }
    }

    async fn connect(&self) -> Result<Connection> {
        let socket = match &self.config.socket {
            Some(path) => path.clone(),
            None => {
                let base = std::env::var_os("CODEX_HOME")
                    .map(PathBuf::from)
                    .or_else(|| {
                        std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".codex"))
                    })
                    .context("set CODEX_HOME or configure codex.socket")?;
                base.join("app-server-control/app-server-control.sock")
            }
        };
        timeout(Duration::from_secs(30), Connection::connect(&socket))
            .await
            .context("Codex daemon connection timed out")?
    }

    pub async fn list(&self, cursor: Option<String>, cwd: Option<&Path>) -> Result<Value> {
        let params = json!({
            "cursor": cursor,
            "cwd": cwd,
            "limit": 50,
            "modelProviders": [],
            "sourceKinds": [
                "cli", "vscode", "exec", "appServer", "subAgent", "subAgentReview",
                "subAgentCompact", "subAgentThreadSpawn", "subAgentOther", "unknown"
            ]
        });
        let page = self.connect().await?.call("thread/list", params).await?;
        let threads = data(&page)?
            .iter()
            .map(summary)
            .collect::<Result<Vec<_>>>()?;
        Ok(json!({"threads":threads,"next_cursor":page["nextCursor"]}))
    }

    pub async fn read(&self, id: &str, cwd: &Path) -> Result<Value> {
        let mut conn = self.connect().await?;
        let meta = conn.read_thread(id, false).await?;
        let mut result = summary(&meta["thread"])?;
        ensure!(
            result["cwd"].as_str().map(Path::new) == Some(cwd),
            "thread does not belong to the requested project"
        );
        let mut turns = Vec::new();
        let mut cursor = Value::Null;
        loop {
            let page = match conn.call(
                "thread/turns/list",
                json!({"threadId": id, "cursor": cursor, "sortDirection":"asc","itemsView":"full","limit":20}),
            ).await {
                Ok(page) => page,
                // Some stores can hydrate the transcript but cannot page live turns.
                Err(e) if e.to_string().contains("not supported") || e.to_string().contains("Method not found") => {
                    let full = conn.read_thread(id, true).await?;
                    result["turns"] = full["thread"]["turns"].as_array().context("missing Codex turn history")?.clone().into();
                    return Ok(result);
                }
                Err(e) => return Err(e),
            };
            turns.extend(data(&page)?.iter().cloned());
            cursor = page["nextCursor"].clone();
            if cursor.is_null() {
                break;
            }
        }
        result["turns"] = Value::Array(turns);
        Ok(result)
    }

    pub async fn start(
        &self,
        thread: Option<String>,
        cwd: Option<&Path>,
        message: String,
        model: Option<String>,
        effort: Option<&str>,
        queue: bool,
    ) -> Result<Value> {
        ensure!(
            !message.trim().is_empty(),
            "message must contain non-whitespace text"
        );
        let mut conn = self.connect().await?;
        let _submit = self.submit.lock().await;
        let provider = if let Some(id) = &thread {
            let meta = conn.read_thread(id, false).await?;
            if meta["thread"]["status"]["type"] == "active" {
                return conn
                    .send_while_active(id, &message, queue, model.is_some() || effort.is_some())
                    .await;
            }
            meta["thread"]["modelProvider"].as_str().map(str::to_owned)
        } else {
            None
        };
        let model = match model {
            Some(name) => Some(
                conn.resolve_model(&name, provider.as_deref(), effort)
                    .await?,
            ),
            None => None,
        };
        let session = if let Some(id) = &thread {
            conn.call("thread/resume", json!({"threadId":id,"excludeTurns":true}))
                .await?
        } else {
            conn.call(
                "thread/start",
                json!({"model":model,"cwd":cwd.context("Codex creation requires a project")?}),
            )
            .await?
        };
        let id = session["thread"]["id"]
            .as_str()
            .context("missing Codex thread ID")?;
        if session["thread"]["status"]["type"] == "active" {
            return conn
                .send_while_active(id, &message, queue, model.is_some() || effort.is_some())
                .await;
        }
        if queue && model.is_none() && effort.is_none() {
            return conn.enqueue(id, &message).await;
        }
        if thread.is_none()
            && let Some(requested) = &model
        {
            ensure!(
                session["model"].as_str() == Some(requested),
                "thread {id}: Codex did not select requested model {requested}"
            );
        }
        let mut params = json!({"threadId":id,"input":[{"type":"text","text":message}]});
        if let Some(name) = &model {
            params["model"] = json!(name);
        }
        if let Some(level) = effort {
            if model.is_none() {
                let name = session["model"]
                    .as_str()
                    .context("missing default Codex model")?;
                conn.resolve_model(name, session["modelProvider"].as_str(), Some(level))
                    .await
                    .with_context(|| format!("selecting effort for thread {id}"))?;
            }
            params["effort"] = json!(level);
        }
        let result = conn
            .call("turn/start", params)
            .await
            .with_context(|| format!("submitting turn for thread {id}"))?;
        let turn = result["turn"]["id"]
            .as_str()
            .context("missing Codex turn ID")?
            .to_owned();
        let response = json!({"agent":"codex","thread_id":id,"turn_id":turn,"status":result["turn"]["status"],
            "model":model.as_deref().or(session["model"].as_str())});
        tokio::spawn(async move {
            if let Err(e) = conn.follow_turn(&turn).await {
                eprintln!("Codex turn {turn}: {e:#}");
            }
        });
        Ok(response)
    }
}
