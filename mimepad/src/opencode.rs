use anyhow::{Context, Result, bail, ensure};
use reqwest::{Client, Method};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::sync::Mutex;
use url::{Host, Url};

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub service_file: Option<PathBuf>,
}

pub struct OpenCode {
    config: Config,
    client: Client,
    submit: Mutex<()>,
}

#[derive(Deserialize)]
struct Service {
    url: String,
    password: String,
}

struct Api<'a> {
    client: &'a Client,
    url: Url,
    password: String,
}

impl Api<'_> {
    async fn check_model(
        &self,
        directory: &str,
        model: &Value,
        effort: Option<&str>,
    ) -> Result<()> {
        // A newly opened directory can return an empty or partial provider catalog.
        for delay_ms in [0, 100, 250, 500, 1000, 1500] {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
            let catalog = self
                .request(
                    Method::GET,
                    &["model"],
                    &[("location[directory]", directory)],
                    None,
                )
                .await?;
            if let Some(entry) = catalog["data"]
                .as_array()
                .context("invalid OpenCode model list")?
                .iter()
                .find(|entry| {
                    entry["enabled"] == true
                        && entry["providerID"] == model["providerID"]
                        && entry["id"] == model["id"]
                })
            {
                if let Some(level) = effort {
                    ensure!(
                        entry["variants"]
                            .as_array()
                            .is_some_and(|variants| variants.iter().any(|v| v["id"] == level)),
                        "unsupported reasoning_effort {level} for OpenCode model {}",
                        model_name(model).unwrap_or_default()
                    );
                }
                return Ok(());
            }
        }
        bail!(
            "unavailable OpenCode model: {}/{}",
            model["providerID"].as_str().unwrap_or_default(),
            model["id"].as_str().unwrap_or_default()
        );
    }

    async fn request(
        &self,
        method: Method,
        path: &[&str],
        query: &[(&str, &str)],
        body: Option<Value>,
    ) -> Result<Value> {
        let mut url = self.url.clone();
        url.path_segments_mut()
            .expect("validated service URL")
            .clear()
            .push("api")
            .extend(path.iter().copied());
        let mut req = self
            .client
            .request(method, url)
            .basic_auth("opencode", Some(&self.password))
            .query(query);
        if let Some(value) = body {
            req = req.json(&value);
        }
        let response = req.send().await.context("connect to OpenCode service")?;
        let status = response.status();
        if status == reqwest::StatusCode::NO_CONTENT {
            return Ok(Value::Null);
        }
        if !status.is_success() {
            let error = response.json::<Value>().await.unwrap_or_default();
            bail!(
                "OpenCode {status}: {}",
                error["message"].as_str().unwrap_or("request failed")
            );
        }
        response.json().await.context("invalid OpenCode response")
    }
}

fn model_ref(name: &str) -> Result<Value> {
    let (provider, id) = name.split_once('/').unwrap_or(("opencode-go", name));
    ensure!(
        !provider.is_empty()
            && !id.is_empty()
            && !id.split('/').any(str::is_empty)
            && !name.chars().any(char::is_whitespace),
        "expected OpenCode model-name or provider/model-name"
    );
    Ok(json!({"providerID":provider,"id":id}))
}

fn model_name(model: &Value) -> Option<String> {
    Some(format!(
        "{}/{}",
        model["providerID"].as_str()?,
        model["id"].as_str()?
    ))
}

#[derive(Serialize)]
struct Turn {
    id: String,
    items: Vec<Value>,
    status: Option<&'static str>,
}

fn summary(session: &Value) -> Result<Value> {
    let time = &session["time"];
    let busy = time["busy"]
        .as_i64()
        .is_some_and(|busy| time["idle"].as_i64().is_none_or(|idle| busy > idle));
    Ok(json!({
        "thread_id":session["id"].as_str().context("missing OpenCode session ID")?,
        "agent":"opencode", "title":session["title"], "cwd":session["location"]["directory"],
        "model":model_name(&session["model"]), "outcome":session["outcome"],
        "updated_at":time["updated"].as_i64().map(|ms| ms / 1000),
        "status":{"type":if busy {"active"} else {"idle"}}
    }))
}

impl OpenCode {
    pub fn new(config: Config) -> Result<Self> {
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(30))
            .build()?;
        Ok(Self {
            config,
            client,
            submit: Mutex::new(()),
        })
    }

    fn api(&self) -> Result<Api<'_>> {
        let path = match &self.config.service_file {
            Some(path) => path.clone(),
            None => {
                let state = env::var_os("XDG_STATE_HOME")
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
                    .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
                    .context("configure opencode.service_file")?;
                state.join("opencode/service.json")
            }
        };
        let service: Service = serde_json::from_slice(&fs::read(&path).with_context(|| {
            format!(
                "read OpenCode service file {} (is the service running?)",
                path.display()
            )
        })?)?;
        let url = Url::parse(&service.url)?;
        let local = match url.host() {
            Some(Host::Ipv4(ip)) => ip.is_loopback(),
            Some(Host::Ipv6(ip)) => ip.is_loopback(),
            Some(Host::Domain("localhost")) => true,
            _ => false,
        };
        ensure!(
            local
                && matches!(url.scheme(), "http" | "https")
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none(),
            "expected a local OpenCode service URL"
        );
        Ok(Api {
            client: &self.client,
            url,
            password: service.password,
        })
    }

    pub async fn list(&self, cursor: Option<String>, cwd: Option<&Path>) -> Result<Value> {
        let mut query = vec![("limit", "50")];
        if let Some(dir) = cwd {
            query.push((
                "directory",
                dir.to_str().context("project directory must be UTF-8")?,
            ));
        }
        if let Some(c) = &cursor {
            query.push(("cursor", c));
        }
        let page = self
            .api()?
            .request(Method::GET, &["session"], &query, None)
            .await?;
        let threads = page["data"]
            .as_array()
            .context("invalid OpenCode session list")?
            .iter()
            .map(summary)
            .collect::<Result<Vec<_>>>()?;
        Ok(json!({"threads":threads,"next_cursor":page["cursor"]["next"]}))
    }

    pub async fn read(&self, id: &str, cwd: &Path) -> Result<Value> {
        validate_id(id)?;
        let api = self.api()?;
        let session = api
            .request(Method::GET, &["session", id], &[], None)
            .await?;
        let mut result = summary(&session["data"])?;
        ensure!(
            result["cwd"].as_str().map(Path::new) == Some(cwd),
            "thread does not belong to the requested project"
        );
        let mut turns = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let position = cursor
                .as_deref()
                .map_or(("order", "asc"), |c| ("cursor", c));
            let page = api
                .request(
                    Method::GET,
                    &["session", id, "message"],
                    &[("limit", "100"), position],
                    None,
                )
                .await?;
            for msg in page["data"]
                .as_array()
                .context("invalid OpenCode message list")?
            {
                if msg["type"] == "user" || turns.is_empty() {
                    turns.push(Turn {
                        id: msg["id"]
                            .as_str()
                            .context("missing OpenCode message ID")?
                            .to_owned(),
                        items: Vec::new(),
                        status: None,
                    });
                }
                let turn = turns.last_mut().expect("started a turn for this message");
                if msg["type"] == "idle" {
                    turn.status = match msg["outcome"].as_str() {
                        Some("succeeded") => Some("completed"),
                        Some("failed") => Some("failed"),
                        Some("interrupted") => Some("interrupted"),
                        _ => None,
                    };
                }
                turn.items.push(msg.clone());
            }
            cursor = page["cursor"]["next"].as_str().map(str::to_owned);
            if cursor.is_none() {
                break;
            }
        }
        result["turns"] = serde_json::to_value(turns)?;
        Ok(result)
    }

    pub async fn start(
        &self,
        thread: Option<&str>,
        cwd: Option<&Path>,
        message: &str,
        model: Option<&str>,
        effort: Option<&str>,
        queue: bool,
    ) -> Result<Value> {
        ensure!(
            !message.trim().is_empty(),
            "message must contain non-whitespace text"
        );
        let mut model = model.map(model_ref).transpose()?;
        let api = self.api()?;
        let _submit = self.submit.lock().await;
        let mut session = if let Some(id) = thread {
            validate_id(id)?;
            let info = api
                .request(Method::GET, &["session", id], &[], None)
                .await?;
            if model.is_some() || effort.is_some() {
                let active = api
                    .request(Method::GET, &["session", "active"], &[], None)
                    .await?;
                ensure!(
                    active["data"]
                        .as_object()
                        .context("invalid OpenCode activity response")?
                        .get(id)
                        .is_none(),
                    "OpenCode changes model and reasoning effort session-wide. Omit those options while the thread is active or send them after it finishes."
                );
            }
            info["data"].clone()
        } else {
            json!({"location":{"directory":cwd.context("OpenCode creation requires a project")?}})
        };
        if effort.is_some() && model.is_none() && !session["model"].is_null() {
            let name = model_name(&session["model"]).context("invalid OpenCode session model")?;
            model = Some(model_ref(&name)?);
        }
        if effort.is_some() && model.is_none() {
            let dir = session["location"]["directory"]
                .as_str()
                .context("missing OpenCode project directory")?;
            let default = api
                .request(
                    Method::GET,
                    &["model", "default"],
                    &[("location[directory]", dir)],
                    None,
                )
                .await?;
            let name = model_name(&default["data"])
                .context("no default OpenCode model for reasoning_effort")?;
            model = Some(model_ref(&name)?);
        }
        if let Some(model) = &mut model {
            let dir = session["location"]["directory"]
                .as_str()
                .context("missing OpenCode project directory")?;
            api.check_model(dir, model, effort).await?;
            if let Some(level) = effort {
                model["variant"] = json!(level);
            }
            if let Some(id) = thread {
                api.request(
                    Method::POST,
                    &["session", id, "model"],
                    &[],
                    Some(json!({"model":model})),
                )
                .await?;
            }
            session["model"] = model.clone();
        }
        if thread.is_none() {
            session = api
                .request(Method::POST, &["session"], &[], Some(session))
                .await?["data"]
                .take();
        }
        let id = session["id"]
            .as_str()
            .context("missing OpenCode session ID")?;
        let accepted = api
            .request(
                Method::POST,
                &["session", id, "prompt"],
                &[],
                Some(json!({"text":message,"delivery":if queue { "queue" } else { "steer" }})),
            )
            .await
            .with_context(|| format!("submitting message for OpenCode thread {id}"))?;
        Ok(
            json!({"agent":"opencode","thread_id":id,"turn_id":accepted["data"]["id"].as_str().context("missing OpenCode message ID")?,
            "status":"accepted","model":model_name(&session["model"])}),
        )
    }
}

fn validate_id(id: &str) -> Result<()> {
    ensure!(
        id.starts_with("ses_")
            && id.len() > 4
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'),
        "invalid OpenCode session ID"
    );
    Ok(())
}
