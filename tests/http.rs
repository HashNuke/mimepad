// Each integration binary uses a subset of the shared database operations.
#[allow(dead_code)]
#[path = "../src/storage.rs"]
mod storage;
use anyhow::{Result, bail};
use axum::{Form, Json, Router, http::HeaderMap, routing::post};
use rmcp::{
    Peer, RoleClient, ServiceExt,
    model::{CallToolRequestParams, ClientConfig},
    transport::{
        StreamableHttpClientTransport, streamable_http_client::StreamableHttpClientTransportConfig,
    },
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
};
use storage::{Session, bind};

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

async fn call(client: &Peer<RoleClient>, name: &'static str, mut args: Value) -> Result<Value> {
    if name != "list_workspaces" && args.get("workspace_id").is_none() {
        args["workspace_id"] = json!(1);
    }
    let result = client
        .call_tool(CallToolRequestParams::new(name).with_arguments(serde_json::from_value(args)?))
        .await?;
    if result.is_error == Some(true) {
        bail!("{name}: {}", serde_json::to_string(&result.content)?);
    }
    Ok(result.structured_content.expect("structured tool result"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn authenticated_note_workflow() -> Result<()> {
    laravel_core::tls::install_crypto_provider();
    let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
    fs::create_dir_all(&scratch)?;
    let isolated = tempfile::Builder::new()
        .prefix("notes-test-")
        .tempdir_in(scratch)?;
    let checkout = isolated.path().join("notes");
    fs::create_dir_all(checkout.join("work"))?;
    let source = format!(
        "{}## Friday\n\n- Draft the agenda\n- Review open issues\n\tindented\n",
        "filler\n".repeat(39)
    );
    let note = checkout.join("work/meetings.md");
    fs::write(&note, &source)?;
    // A local introspection fixture keeps tokens and notes within the test environment.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let issuer = format!("http://{}", listener.local_addr()?);
    let public_resource = "https://mimepad.example/mcp";
    let provider = Router::new().route(
        "/introspect",
        post(
            async move |headers: HeaderMap, Form(fields): Form<HashMap<String, String>>| {
                assert_eq!(headers["authorization"], "Basic dGVzdDpzZWNyZXQ=");
                let claims = match fields["token"].as_str() {
                    "coding" => {
                        json!({"active":true,"aud":[public_resource],"scope":"agents"})
                    }
                    "valid" => json!({"active":true,"aud":[public_resource],"scope":"notes"}),
                    "expired" => {
                        json!({"active":true,"aud":public_resource,"scope":"notes","exp":1})
                    }
                    "other" => json!({"active":true,"aud":"other","scope":"notes"}),
                    "limited" => json!({"active":true,"aud":public_resource,"scope":"other"}),
                    _ => json!({"active":false}),
                };
                Json(claims)
            },
        ),
    );
    tokio::spawn(async move { axum::serve(listener, provider).await.unwrap() });
    let config_dir = isolated.path().join("config/mimepad");
    fs::create_dir_all(&config_dir)?;
    let service_file = isolated.path().join("service.json");
    let codex_socket = isolated.path().join("codex.sock");
    fs::write(
        config_dir.join("config.toml"),
        format!(
            "repository_path = {:?}\nlisten = '127.0.0.1:0'\nprojects_dir='never'\n[opencode]\nservice_file={service_file:?}\n[codex]\nsocket={codex_socket:?}\n[oauth]\nresource = '{public_resource}'\nissuer = '{issuer}'\nintrospection_url = '{issuer}/introspect'\nclient_id = 'test'\n",
            checkout
        ),
    )?;
    let mut server = Server(
        Command::new(env!("CARGO_BIN_EXE_mimepad"))
            .env("MIMEPAD_DISABLE_UPDATE_CHECK", "1")
            .env("XDG_CONFIG_HOME", config_dir.parent().unwrap())
            .env("MIMEPAD_INTROSPECTION_SECRET", "secret")
            .stderr(Stdio::piped())
            .spawn()?,
    );
    let mut output = String::new();
    BufReader::new(server.0.stderr.take().unwrap()).read_line(&mut output)?;
    let addr = output
        .trim()
        .strip_prefix("MimePad listening on ")
        .expect(&output);
    let url = format!("http://{addr}/mcp");
    let http = reqwest::Client::new();
    let challenge = http.post(&url).send().await?;
    assert_eq!(challenge.status(), 401);
    assert!(
        challenge.headers()["www-authenticate"]
            .to_str()?
            .contains("scope=\"notes\"")
    );
    assert!(
        challenge.headers()["www-authenticate"]
            .to_str()?
            .contains("/.well-known/oauth-protected-resource/mcp")
    );
    let metadata: Value = http
        .get(format!(
            "http://{addr}/.well-known/oauth-protected-resource/mcp"
        ))
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(metadata["resource"], public_resource);
    assert_eq!(metadata["scopes_supported"], json!(["notes"]));
    assert_eq!(metadata["authorization_servers"], json!([issuer]));
    for (token, status) in [
        ("expired", 401),
        ("other", 401),
        ("inactive", 401),
        ("limited", 403),
        ("coding", 403),
    ] {
        assert_eq!(
            http.post(&url).bearer_auth(token).send().await?.status(),
            status
        );
    }
    let tunnel_config =
        StreamableHttpClientTransportConfig::with_uri(url.clone()).auth_header("valid");
    let tunnel = ClientConfig::default()
        .serve(StreamableHttpClientTransport::from_config(tunnel_config))
        .await?;
    assert_eq!(tunnel.list_all_tools().await?.len(), 15);
    let config = StreamableHttpClientTransportConfig::with_uri(url.clone())
        .auth_header("valid")
        .custom_headers([(axum::http::header::HOST, "mimepad.example".parse()?)].into());
    let client = ClientConfig::default()
        .serve(StreamableHttpClientTransport::from_config(config))
        .await?;
    for tool in client.list_all_tools().await? {
        if tool.name != "list_workspaces" {
            assert!(
                tool.input_schema["required"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("workspace_id")),
                "{}",
                tool.name
            );
        }
    }
    assert_eq!(
        call(&client, "list_workspaces", json!({})).await?["workspaces"],
        json!([{"workspace_id":1,"name":"Personal","slug":"personal"}])
    );
    for bad in [
        json!({}),
        json!({"workspace_id":0}),
        json!({"workspace_id":999}),
        json!({"workspace_id":1,"user_id":2}),
    ] {
        let response = client
            .call_tool(
                CallToolRequestParams::new("list_folders")
                    .with_arguments(serde_json::from_value(bad)?),
            )
            .await;
        assert!(response.is_err() || response?.is_error == Some(true));
    }
    let mut tools: Vec<_> = client
        .list_all_tools()
        .await?
        .into_iter()
        .map(|t| t.name.to_string())
        .collect();
    tools.sort();
    assert_eq!(
        tools,
        [
            "create_drawing",
            "create_folder",
            "create_note",
            "edit_drawing",
            "edit_note",
            "grep_notes",
            "list_folders",
            "list_workspaces",
            "read_drawing",
            "read_image",
            "read_note",
            "search_drawings",
            "search_folders",
            "upload_image_as_base64",
            "upload_image_from_url"
        ]
    );
    assert_eq!(
        call(&client, "list_folders", json!({})).await?["folders"],
        json!([])
    );
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
    let payload = json!({"mime_type":"image/png","data_base64":png});
    let image = call(&client, "upload_image_as_base64", payload.clone()).await?;
    // Exercise both request limits with a real, incompressible image.
    {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        use image::ImageEncoder;
        let mut pixels = vec![0u8; 1024 * 1024 * 4];
        getrandom::fill(&mut pixels).unwrap();
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut bytes).write_image(
            &pixels,
            1024,
            1024,
            image::ExtendedColorType::Rgba8,
        )?;
        let encoded = STANDARD.encode(&bytes);
        assert!(encoded.len() > 4 * 1024 * 1024);
        let stored = call(
            &client,
            "upload_image_as_base64",
            json!({"mime_type":"image/png","data_base64":encoded}),
        )
        .await?;
        assert_eq!(stored["size_bytes"], bytes.len());
    }
    assert_eq!(
        image,
        call(&client, "upload_image_as_base64", payload).await?
    );
    assert_eq!(
        image["url"],
        "https://mimepad.example/api/w/1/attachments/1"
    );
    assert_eq!(
        call(&client, "read_image", json!({"attachment_id":1})).await?["url"],
        image["url"]
    );
    assert!(
        call(
            &client,
            "upload_image_as_base64",
            json!({"mime_type":"image/jpeg","data_base64":png})
        )
        .await
        .is_err()
    );
    assert!(
        call(
            &client,
            "upload_image_from_url",
            json!({"url":"https://127.0.0.1/image.png"})
        )
        .await
        .is_err()
    );
    let meeting = call(
        &client,
        "create_note",
        json!({"folder":"work","title":"Friday planning","content":source}),
    )
    .await?;
    call(
        &client,
        "create_note",
        json!({"folder":"weekend","title":"list.md","content":"- Draft the agenda\n"}),
    )
    .await?;
    let folder = json!({"folder": "workshop"});
    assert_eq!(
        call(&client, "create_folder", folder.clone()).await?,
        folder
    );
    assert!(
        call(&client, "create_folder", folder)
            .await
            .unwrap_err()
            .to_string()
            .contains("already_exists")
    );
    assert!(
        call(&client, "create_folder", json!({"folder": "work/nested"}))
            .await
            .is_err()
    );
    assert_eq!(
        call(&client, "list_folders", json!({})).await?["folders"],
        json!(["weekend", "work", "workshop"])
    );
    assert_eq!(
        call(&client, "search_folders", json!({"folderPrefix":"wo"})).await?["folders"],
        json!(["work", "workshop"])
    );
    let create = json!({"title":"Ideas","content":"one\n\n\ttwo\n"});
    let created = call(&client, "create_note", create.clone()).await?;
    assert_eq!(created["revision"], 1);
    assert_eq!(created["folder"], "general");
    let duplicate = call(&client, "create_note", create).await?;
    assert_ne!(created["note_id"], duplicate["note_id"]);
    assert_eq!(
        call(&client, "read_note", json!({"note_id":created["note_id"]})).await?["content"],
        "1\tone\n2\t\n3\t\ttwo\n"
    );
    let id = meeting["note_id"].as_i64().unwrap();
    let read = |offset, limit| json!({"note_id":id,"offset":offset,"limit":limit});
    let patch = |revision: i64, body: &str| json!({"note_id":id,"revision":revision,"patch":format!("*** Begin Patch\n{body}\n*** End Patch")});
    assert_eq!(
        call(&client, "read_note", read(42, 1)).await?["content"],
        "42\t- Draft the agenda\n"
    );
    assert_eq!(
        call(&client, "read_note", read(44, 100)).await?["content"],
        "44\t\tindented\n"
    );
    assert_eq!(
        call(&client, "read_note", read(9, 2)).await?["content"],
        "9\tfiller\n10\tfiller\n"
    );
    let past = call(&client, "read_note", read(45, 1)).await?;
    assert_eq!(past["revision"], 1);
    assert_eq!(past["content"], "");
    assert_eq!(past["totalLines"], 44);
    assert!(past["startLine"].is_null());
    assert!(call(&client, "read_note", read(0, 1)).await.is_err());
    let hits = call(
        &client,
        "grep_notes",
        json!({"args":["-iF","DRAFT THE AGENDA"]}),
    )
    .await?;
    let hits = hits["lines"].as_array().unwrap();
    assert_eq!(hits.len(), 4);
    assert_eq!(hits[0]["folder"], "weekend");
    assert_eq!(hits[1]["kind"], "context");
    assert_eq!(hits[2]["lineNumber"], 42);
    assert_eq!(hits[2]["text"], "- Draft the agenda");
    for row in &hits[1..] {
        assert_eq!(row["note_id"], meeting["note_id"]);
    }
    let retrieved = call(
        &client,
        "read_note",
        json!({"note_id":hits[2]["note_id"],"offset":42,"limit":1}),
    )
    .await?;
    assert_eq!(retrieved["title"], "Friday planning");
    assert_eq!(retrieved["content"], "42\t- Draft the agenda\n");
    assert!(
        call(&client, "read_note", json!({"note_id":999999}))
            .await
            .is_err()
    );
    let grep = |args: Value| json!({"folder":"work","args":args});
    assert_eq!(hits[2]["title"], "Friday planning");
    assert_eq!(hits[0]["title"], "list.md");
    assert_eq!(past["title"], "Friday planning");
    let title_only = call(&client, "grep_notes", grep(json!(["-iF", "PLANNING"]))).await?;
    assert_eq!(
        title_only["lines"],
        json!([{"url":format!("https://mimepad.example/w/personal/notes/{id}"),"folder":"work","note_id":id,"title":"Friday planning","kind":"title","lineNumber":null,"text":"Friday planning"}])
    );
    let both = call(&client, "grep_notes", grep(json!(["-C0", "Friday"]))).await?;
    assert_eq!(both["lines"].as_array().unwrap().len(), 2);
    assert_eq!(both["lines"][0]["kind"], "title");
    assert_eq!(both["lines"][1]["lineNumber"], 40);
    assert_eq!(both["lines"][1]["text"], "## Friday");
    let overlapping = call(&client, "grep_notes", grep(json!(["Draft|Review"]))).await?;
    assert_eq!(overlapping["lines"].as_array().unwrap().len(), 4);
    assert_eq!(overlapping["lines"][2]["kind"], "match");
    for (args, len) in [
        (json!(["-A2", "Draft"]), 3),
        (json!(["-B1", "Draft"]), 2),
        (json!(["-C0", "Draft", id.to_string()]), 1),
        (json!(["-g", "*.txt", "Draft"]), 0),
        (json!(["-F", "Dra.t"]), 0),
    ] {
        assert_eq!(
            call(&client, "grep_notes", grep(args)).await?["lines"]
                .as_array()
                .unwrap()
                .len(),
            len
        );
    }
    assert_eq!(
        call(&client, "read_note", read(40, 4)).await?["content"],
        "40\t## Friday\n41\t\n42\t- Draft the agenda\n43\t- Review open issues\n"
    );
    let db = Session::open(checkout.join("mimepad.sqlite3"))?;
    db.execute(
        "UPDATE notes SET content=?,revision=revision+1 WHERE id=?2",
        bind![format!("new line\n{source}"), id],
    )?;
    let stored = || db.one::<String>("SELECT content FROM notes WHERE id=?1", bind![id]);

    let update = |revision| {
        patch(
            revision,
            "@@\n ## Friday\n-\n@@\n - Draft the agenda\n-- Review open issues\n+- Review outstanding issues\n+- Send the agenda",
        )
    };
    // The target passage still matches, but the document has changed elsewhere.
    let before = stored()?;
    let mut missing = update(2);
    missing.as_object_mut().unwrap().remove("revision");
    assert!(call(&client, "edit_note", missing).await.is_err());
    let stale = call(&client, "edit_note", update(1)).await.unwrap_err();
    assert!(stale.to_string().contains("document revision changed"));
    assert_eq!(stored()?, before);
    let latest = call(&client, "read_note", read(41, 4)).await?;
    assert_eq!(latest["revision"], 2);
    let edited = call(
        &client,
        "edit_note",
        update(latest["revision"].as_i64().unwrap()),
    )
    .await?;
    assert_eq!(edited["revision"], 3);
    assert_eq!(
        call(&client, "read_note", read(43, 2)).await?["content"],
        "43\t- Review outstanding issues\n44\t- Send the agenda\n"
    );
    let saved = stored()?;
    for (body, message) in [
        (
            "@@\n-new line\n+changed\n@@\n-not here",
            "match string missing",
        ),
        (
            "@@\n-filler\n+changed",
            "Match string has multiple instances",
        ),
    ] {
        assert!(
            call(&client, "edit_note", patch(3, body))
                .await
                .unwrap_err()
                .to_string()
                .contains(message)
        );
        assert_eq!(stored()?, saved);
    }
    call(
        &client,
        "edit_note",
        patch(3, "@@\n new line\n-filler\n+unique"),
    )
    .await?;
    assert!(stored()?.starts_with("new line\nunique\nfiller\n"));
    // Competing edits of the same original passage must never silently overwrite one another.
    let (a, b) = tokio::join!(
        call(&client, "edit_note", patch(4, "@@\n-unique\n+first writer")),
        call(
            &client,
            "edit_note",
            patch(4, "@@\n-unique\n+second writer")
        )
    );
    assert_ne!(a.is_ok(), b.is_ok());
    assert!(
        a.err()
            .or(b.err())
            .unwrap()
            .to_string()
            .contains("document revision changed")
    );
    let saved = stored()?;
    assert_ne!(
        saved.contains("first writer"),
        saved.contains("second writer")
    );
    let outside = isolated.path().join("outside");
    fs::create_dir(&outside)?;
    fs::write(outside.join("secret.md"), "outside-only")?;
    std::os::unix::fs::symlink(&outside, checkout.join("work/link"))?;
    for path in ["../weekend/list.md", "/absolute", ".git/config"] {
        assert!(
            call(
                &client,
                "read_note",
                json!({"folder":"work","notePath":path})
            )
            .await
            .is_err()
        );
        assert!(
            call(
                &client,
                "create_note",
                json!({"folder":"work","notePath":path,"content":"bad"})
            )
            .await
            .is_err()
        );
        assert!(call(&client,"edit_note",json!({"folder":"work","patch":format!("*** Begin Patch\n*** Update File: {path}\n@@\n+bad\n*** End Patch")})).await.is_err());
        assert!(
            call(&client, "grep_notes", grep(json!(["secret", path])))
                .await
                .is_err()
        );
    }
    assert_eq!(
        call(&client, "grep_notes", grep(json!(["outside-only"]))).await?["lines"],
        json!([])
    );
    assert_eq!(
        fs::read_to_string(outside.join("secret.md"))?,
        "outside-only"
    );
    assert_eq!(fs::read_to_string(&note)?, source);
    assert!(!checkout.join("general/ideas/one.md").exists());
    let scene = json!({"elements":[
 {"type":"text","id":"a","text":"Local only","x":10,"y":12,"groupIds":["group"]},
 {"type":"arrow","id":"arrow","startBinding":{"elementId":"a"},"endBinding":null},
 {"type":"image","id":"pic","fileId":"file"}
 ],"attachments":{"file":1}});
    let created = call(
        &client,
        "create_drawing",
        json!({"folder":"work","title":"Topology","scene":scene}),
    )
    .await?;
    let board = created["drawing_id"].as_i64().unwrap();
    assert_eq!(
        created["url"],
        format!("https://mimepad.example/w/personal/drawings/{board}")
    );
    let read = call(&client, "read_drawing", json!({"drawing_id":board})).await?;
    assert_eq!(read["elements"][1]["from"], "a");
    assert!(read["elements"][1]["to"].is_null());
    assert_eq!(read["elements"][2]["attachment_id"], 1);
    let edit = json!({"drawing_id":board,"revision":read["revision"],"upsert":[{"type":"text","id":"a","text":"changed","x":1,"y":2}]});
    call(&client, "edit_drawing", edit.clone()).await?;
    assert!(call(&client, "edit_drawing", edit).await.is_err());
    let read = call(
        &client,
        "read_drawing",
        json!({"drawing_id":board,"structured":true}),
    )
    .await?;
    assert_eq!(read["scene"]["elements"][0]["text"], "changed");
    assert_eq!(read["scene"]["elements"][1], scene["elements"][1]);
    for (q, n) in [("topo", 1), ("changed", 0)] {
        let result = call(&client, "search_drawings", json!({"query":q})).await?;
        assert_eq!(result["drawings"].as_array().unwrap().len(), n);
    }
    // Even an authenticated client with the entire Personal workspace cannot
    // enumerate, open or rewrite encrypted records via the ordinary tools.
    db.execute("INSERT INTO secret_folders(workspace,folder,salt,wrapped,name) VALUES(1,'vault','salt','wrapped','Private folder')",[])?;
    db.execute("INSERT INTO secret_documents(id,workspace,folder,uid,kind,title,payload) VALUES(9001,1,'vault','a','note','PrivateTitleProbe','sealed'),(9002,1,'vault','b','drawing','PrivateTitleProbe','sealed')",[])?;
    let mut edit = patch(1, "@@\n-sealed\n+changed");
    edit["note_id"] = json!(9001);
    for (name, args) in [
        ("read_note", json!({"note_id":9001})),
        ("edit_note", edit),
        ("read_drawing", json!({"drawing_id":9002})),
        (
            "edit_drawing",
            json!({"drawing_id":9002,"revision":1,"upsert":[{"type":"text","id":"a","text":"changed","x":1,"y":2}]}),
        ),
    ] {
        let error = call(&client, name, args).await.unwrap_err().to_string();
        assert!(!error.contains("PrivateTitleProbe") && !error.contains("sealed"));
    }
    assert_eq!(
        call(&client, "grep_notes", json!({"args":["PrivateTitleProbe"]})).await?["lines"],
        json!([])
    );
    assert_eq!(
        call(
            &client,
            "search_drawings",
            json!({"query":"PrivateTitleProbe"})
        )
        .await?["drawings"],
        json!([])
    );
    assert!(
        !call(&client, "list_folders", json!({}))
            .await?
            .to_string()
            .contains("Private folder")
    );
    assert_eq!(
        db.one::<i64>(
            "SELECT count(*) FROM secret_documents WHERE revision=1 AND payload='sealed'",
            []
        )?,
        2
    );
    client.cancel().await?;
    Ok(())
}
