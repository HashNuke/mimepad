use super::call;
use anyhow::Result;
use axum::{
    Json, Router,
    extract::Query,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use rmcp::{Peer, RoleClient};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    path::Path,
    sync::{Arc, Mutex},
};

pub async fn exercise(
    service_file: &Path,
    project: &Path,
    client: &Peer<RoleClient>,
) -> Result<()> {
    let dir = project.to_str().unwrap().to_owned();
    let session = json!({"id":"ses_sample","title":"Sample","location":{"directory":dir},"time":{"updated":8000},"model":{"providerID":"opencode-go","id":"fixture"}});
    let received = Arc::new(Mutex::new(Vec::new()));
    let list_session = session.clone();
    let mut read_session = session.clone();
    read_session["model"] = json!({"providerID":"other","id":"acme/model"});
    let create_session = session.clone();
    let model_dir = dir.clone();
    let messages = received.clone();
    let router=Router::new().route("/api/model",get(async move |Query(q):Query<HashMap<String,String>>| {
        assert_eq!(q["location[directory]"],model_dir);
        Json(json!({"data":[{"enabled":true,"providerID":"opencode-go","id":"fixture","variants":[{"id":"high"}]},{"enabled":true,"providerID":"other","id":"acme/model","variants":[{"id":"low"}]}]}))
    })).route("/api/model/default",get(async ||Json(json!({"data":{"id":"fixture","providerID":"opencode-go"}})))).route("/api/session",post(async move |headers:HeaderMap,Json(body):Json<Value>|{
        assert_eq!(headers["authorization"],"Basic b3BlbmNvZGU6ZGVtbw==");
        assert_eq!(body["location"]["directory"],dir);
        assert_eq!(body["model"],json!({"providerID":"opencode-go","id":"fixture","variant":"high"}));
        Json(json!({"data":create_session}))
    }).get(async move |Query(q):Query<HashMap<String,String>>| {
        if q.contains_key("cursor") { assert_eq!(q["cursor"],"opaque"); assert_eq!(q["directory"],list_session["location"]["directory"].as_str().unwrap()); } else { assert!(!q.contains_key("directory")); }
        Json(json!({"data":[list_session],"cursor":{"next":"next-page"}}))
    })).route("/api/session/ses_sample",get(async move ||Json(json!({"data":read_session}))))
    .route("/api/session/active",get(async ||Json(json!({"data":{}}))))
    .route("/api/session/ses_sample/model",post(async |Json(body):Json<Value>|{
        assert_eq!(body["model"],json!({"providerID":"other","id":"acme/model","variant":"low"})); StatusCode::NO_CONTENT
    })).route("/api/session/ses_sample/prompt",post(async move |Json(body):Json<Value>|{
        assert_eq!(body["delivery"], if body["text"] == "later" { "queue" } else { "steer" });
        messages.lock().unwrap().push(body["text"].as_str().unwrap().to_owned());
        Json(json!({"data":{"id":"msg_a"}}))
    })).route("/api/session/ses_sample/message",get(async |Query(q):Query<HashMap<String,String>>|{
        if q.contains_key("cursor") {
            assert_eq!(q["cursor"],"p2");
            assert!(!q.contains_key("order"));
            Json(json!({"data":[{"id":"msg_b","type":"assistant","content":[{"type":"text","text":"reply"}]}],"cursor":{}}))
        }else{
            assert_eq!(q["order"],"asc");
            Json(json!({"data":[{"id":"msg_a","type":"user","text":"first"}],"cursor":{"next":"p2"}}))
        }
    }));
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        service_file,
        json!({"url":format!("http://{}",socket.local_addr()?),"password":"demo"}).to_string(),
    )?;
    let task = tokio::spawn(async move { axum::serve(socket, router).await.unwrap() });
    let args = json!({"agent":"opencode","project":"sample","model":"fixture","reasoning_effort":"high","message":"first"});
    for project in [
        "../sample",
        "/tmp",
        ".",
        "..",
        "missing",
        "outside",
        "sample/",
    ] {
        let mut bad = args.clone();
        bad["project"] = json!(project);
        assert!(
            call(client, "create_thread", bad).await.is_err(),
            "{project}"
        );
    }
    for model in ["fixture/", "/fixture", "a//b", " "] {
        let mut bad = args.clone();
        bad["model"] = json!(model);
        assert!(call(client, "create_thread", bad).await.is_err(), "{model}");
    }
    assert!(
        call(
            client,
            "create_thread",
            json!({"agent":"opencode","message":"missing project"})
        )
        .await
        .is_err()
    );
    let mut invalid = args.clone();
    invalid["reasoning_effort"] = json!("invalid");
    assert!(
        call(client, "create_thread", invalid)
            .await
            .unwrap_err()
            .to_string()
            .contains("unsupported reasoning_effort")
    );
    let mut default_model = args.clone();
    default_model.as_object_mut().unwrap().remove("model");
    default_model["message"] = json!("default");
    call(client, "create_thread", default_model).await?;
    let created = call(client, "create_thread", args).await?;
    assert_eq!(created["thread_id"], "ses_sample");
    assert_eq!(created["model"], "opencode-go/fixture");
    let list = call(
        client,
        "list_threads",
        json!({"agent":"opencode","cursor":"opaque","project":"sample"}),
    )
    .await?;
    assert_eq!(list["next_cursor"], "next-page");
    assert_eq!(list["threads"][0]["cwd"], project.to_str().unwrap());
    call(client, "list_threads", json!({"agent":"opencode"})).await?;
    assert!(
        call(
            client,
            "read_thread",
            json!({"agent":"opencode","thread_id":"ses_sample"})
        )
        .await
        .is_err()
    );
    fs::create_dir(project.parent().unwrap().join("other"))?;
    assert!(
        call(
            client,
            "read_thread",
            json!({"agent":"opencode","thread_id":"ses_sample","project":"other"})
        )
        .await
        .unwrap_err()
        .to_string()
        .contains("does not belong")
    );
    let read = call(
        client,
        "read_thread",
        json!({"agent":"opencode","thread_id":"ses_sample","project":"sample"}),
    )
    .await?;
    assert_eq!(read["turns"][0]["items"][1]["content"][0]["text"], "reply");
    let posted=call(client,"send_to_thread",json!({"agent":"opencode","thread_id":"ses_sample","model":"other/acme/model","reasoning_effort":"low","message":"second"})).await?;
    assert_eq!(posted["model"], "other/acme/model");
    let effort_only = call(client, "send_to_thread", json!({"agent":"opencode","thread_id":"ses_sample","reasoning_effort":"low","message":"third"})).await?;
    assert_eq!(effort_only["model"], "other/acme/model");
    call(
        client,
        "send_to_thread",
        json!({"agent":"opencode","thread_id":"ses_sample","message":"later","queue":true}),
    )
    .await?;
    assert_eq!(
        *received.lock().unwrap(),
        ["default", "first", "second", "third", "later"]
    );
    task.abort();
    Ok(())
}
