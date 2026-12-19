use super::call;
use anyhow::{Context, Result};
use futures_util::{SinkExt, StreamExt};
use rmcp::{Peer, RoleClient};
use serde_json::{Value, json};
use std::path::Path;
use tokio::net::UnixListener;
use tokio_tungstenite::{accept_async, tungstenite::Message};

type Step = (&'static str, Value, Value);

// One script per client connection. Check request arguments before replying.
async fn serve(listener: UnixListener, scripts: Vec<Vec<Step>>) -> Result<()> {
    for script in scripts {
        let (socket, _) = listener.accept().await?;
        let mut ws = accept_async(socket).await?;
        let init = (
            "initialize",
            json!({"capabilities":{"experimentalApi":true}}),
            json!({}),
        );
        for (method, args, response) in std::iter::once(init).chain(script) {
            let frame = ws.next().await.context("connection closed early")??;
            let rpc: Value = serde_json::from_str(frame.to_text()?)?;
            assert_eq!(rpc["method"], method);
            for (key, value) in args.as_object().unwrap() {
                assert_eq!(&rpc["params"][key], value, "{method}.{key}");
            }
            let mut reply = json!({"id":rpc["id"]});
            if let Some(error) = response.get("error") {
                reply["error"] = error.clone();
            } else {
                reply["result"] = response;
            }
            ws.send(Message::text(reply.to_string())).await?;
            if method == "initialize" {
                let frame = ws.next().await.unwrap()?;
                assert_eq!(
                    serde_json::from_str::<Value>(frame.to_text()?)?["method"],
                    "initialized"
                );
            }
            if method == "turn/start" {
                ws.send(Message::text(
                    json!({"method":"turn/completed","params":{"turn":{"id":"turn-1"}}})
                        .to_string(),
                ))
                .await?;
            }
        }
    }
    Ok(())
}

pub async fn exercise(
    socket: &Path,
    client: &Peer<RoleClient>,
    project_path: &str,
    project: &Path,
    single_project: &Path,
) -> Result<()> {
    let listener = UnixListener::bind(socket)?;
    let id = "existing";
    let thread = json!({"id":id,"cwd":project,"name":"External thread","status":{"type":"idle"}});
    let meta = json!({"thread":thread,"model":"model-a"});
    let model_list = (
        "model/list",
        json!({}),
        json!({"data":[{"id":"id-a","model":"model-a","supportedReasoningEfforts":[{"reasoningEffort":"high"}]},{"model":"model-b","supportedReasoningEfforts":[{"reasoningEffort":"low"}]}]}),
    );
    let input = |text| json!([{"type":"text","text":text}]);
    let accepted = json!({"turn":{"id":"turn-1","status":"inProgress"}});
    let first = json!({"id":"one","items":[{"type":"userMessage","content":input("first")}]});
    let second = json!({"id":"two","items":[{"type":"agentMessage","text":"second"}]});
    let read = ("thread/read", json!({"threadId":id}), meta.clone());
    let scripts = vec![
        vec![(
            "thread/list",
            json!({"cursor":"page-token","cwd":project}),
            json!({"data":[thread],"nextCursor":"more"}),
        )],
        vec![
            read.clone(),
            (
                "thread/turns/list",
                json!({"cursor":null,"sortDirection":"asc","itemsView":"full"}),
                json!({"data":[first],"nextCursor":"next"}),
            ),
            (
                "thread/turns/list",
                json!({"cursor":"next"}),
                json!({"data":[second]}),
            ),
        ],
        vec![(
            "thread/read",
            json!({"threadId":id}),
            json!({"thread":{"id":id,"cwd":"/different"}}),
        )],
        vec![model_list.clone()],
        vec![model_list.clone()],
        vec![
            model_list.clone(),
            (
                "thread/start",
                json!({"model":"model-a","cwd":project}),
                meta.clone(),
            ),
            (
                "turn/start",
                json!({"threadId":id,"model":"model-a","effort":"high","input":input("initial")}),
                accepted.clone(),
            ),
        ],
        vec![
            (
                "thread/start",
                json!({"model":null,"cwd":single_project}),
                json!({"thread":{"id":"single","cwd":single_project},"model":"model-a"}),
            ),
            (
                "turn/start",
                json!({"threadId":"single","input":input("default")}),
                accepted.clone(),
            ),
        ],
        vec![
            read.clone(),
            model_list,
            ("thread/resume", json!({"threadId":id}), meta.clone()),
            (
                "turn/start",
                json!({"threadId":id,"model":"model-b","effort":"low","input":input("follow")}),
                accepted,
            ),
        ],
        vec![
            (
                "thread/read",
                json!({"includeTurns":false}),
                json!({"thread":{"id":id,"status":{"type":"active"}}}),
            ),
            (
                "thread/read",
                json!({"includeTurns":true}),
                json!({"thread":{"turns":[{"id":"running","status":"inProgress"}]}}),
            ),
            (
                "turn/steer",
                json!({"threadId":id,"expectedTurnId":"running","input":input("busy")}),
                json!({"turnId":"running"}),
            ),
        ],
        vec![
            (
                "thread/read",
                json!({"includeTurns":false}),
                json!({"thread":{"id":id,"status":{"type":"active"}}}),
            ),
            (
                "thread/queue/add",
                json!({"threadId":id,"input":input("later")}),
                json!({"queuedSubmission":{"id":"queued-id"}}),
            ),
        ],
        vec![(
            "thread/read",
            json!({"threadId":"unknown"}),
            json!({"error":{"message":"unknown thread"}}),
        )],
        vec![
            (
                "thread/read",
                json!({"threadId":id}),
                json!({"error":{"message":"rollout file is empty"}}),
            ),
            read,
            (
                "thread/turns/list",
                json!({}),
                json!({"error":{"message":"list_turns is not supported yet"}}),
            ),
            (
                "thread/read",
                json!({"includeTurns":true}),
                json!({"error":{"message":"list_turns is not supported yet"}}),
            ),
            (
                "thread/read",
                json!({"includeTurns":true}),
                json!({"thread":{"id":id,"turns":[first]}}),
            ),
        ],
    ];
    let server = tokio::spawn(serve(listener, scripts));
    let list = call(
        client,
        "list_threads",
        json!({"agent":"codex","cursor":"page-token","project":project_path}),
    )
    .await?;
    assert_eq!(list["threads"][0]["thread_id"], id);
    assert_eq!(list["next_cursor"], "more");
    let existing = json!({"agent":"codex","thread_id":id,"project":project_path});
    assert_eq!(
        call(client, "read_thread", existing.clone()).await?["turns"],
        json!([first, second])
    );
    assert!(
        call(client, "read_thread", existing.clone())
            .await
            .unwrap_err()
            .to_string()
            .contains("does not belong")
    );
    for args in [
        json!({"agent":"codex","project":"sample"}),
        json!({"agent":"codex","project":"sample","message":"  "}),
        json!({"agent":"claude","project":"sample","message":"hello"}),
        json!({"agent":"codex","project":"sample","model":"unknown","message":"hello"}),
        json!({"agent":"codex","project":"sample","model":"id-a","message":"hello","reasoning_effort":"unsupported"}),
    ] {
        assert!(call(client, "create_thread", args).await.is_err());
    }
    let created = call(
        client,
        "create_thread",
        json!({"agent":"codex","model":"id-a","reasoning_effort":"high","message":"initial","project":project_path}),
    )
    .await?;
    assert_eq!(created["thread_id"], id);
    assert_eq!(created["turn_id"], "turn-1");
    assert_eq!(created["model"], "model-a");
    assert_eq!(
        call(
            client,
            "create_thread",
            json!({"agent":"codex","project":"sample","message":"default"})
        )
        .await?["model"],
        "model-a"
    );
    assert_eq!(
        call(
            client,
            "send_to_thread",
            json!({"agent":"codex","thread_id":id,"model":"model-b","reasoning_effort":"low","message":"follow"})
        )
        .await?["model"],
        "model-b"
    );
    let steered = call(
        client,
        "send_to_thread",
        json!({"agent":"codex","thread_id":id,"message":"busy"}),
    )
    .await?;
    assert_eq!(steered["turn_id"], "running");
    assert_eq!(steered["status"], "steered");
    let queued = call(
        client,
        "send_to_thread",
        json!({"agent":"codex","thread_id":id,"message":"later","queue":true}),
    )
    .await?;
    assert_eq!(queued["queue_id"], "queued-id");
    assert_eq!(queued["status"], "queued");
    assert!(
        call(
            client,
            "read_thread",
            json!({"agent":"codex","thread_id":"unknown","project":"sample"})
        )
        .await
        .unwrap_err()
        .to_string()
        .contains("unknown thread")
    );
    assert_eq!(
        call(client, "read_thread", existing).await?["turns"],
        json!([first])
    );
    server.await??;
    assert!(
        call(client, "list_threads", json!({"agent":"codex"}))
            .await
            .unwrap_err()
            .to_string()
            .contains("connect to Codex daemon")
    );
    Ok(())
}
