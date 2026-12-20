use super::*;
use crate::{notes::Repository, search};
use std::path::Path;

async fn fixture() -> Result<(tempfile::TempDir, Repository)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
    std::fs::create_dir_all(&root)?;
    let dir = tempfile::tempdir_in(root)?;
    let repo = Repository::open(dir.path(), &url::Url::parse("https://example.com/mcp")?)
        .await?
        .0;
    crate::password::save(&repo, "alice", "test", true)?;
    Ok((dir, repo))
}

fn command(lib: &Library, value: Value) -> Result<Value> {
    lib.execute(serde_json::from_value(value)?)
}

#[tokio::test]
async fn recover_folder_and_enforce_retention() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let a = Library(repo.for_user(1)?);
    let b = Library(repo.for_user(2)?);
    for lib in [&a, &b] {
        lib.0.create("work", Some("title"), "secret")?;
        command(
            lib,
            json!({"op":"create","kind":"drawing","folder":"work","title":"Map"}),
        )?;
    }
    command(&a, json!({"op":"trashFolder","folder":"work"}))?;
    assert!(a.0.read(1, 1, 1).is_err());
    assert!(
        a.0.edit(1, "*** Begin Patch\n@@\n-secret\n+draft\n*** End Patch")
            .is_err()
    );
    assert_eq!(
        search::grep(&a.0, None, vec!["secret".into()])?["lines"],
        json!([])
    );
    assert_eq!(b.snapshot()?["documents"].as_array().unwrap().len(), 2);
    let snapshot = a.snapshot()?;
    let entry = &snapshot["trash"][0];
    assert_eq!(entry["documents"].as_array().unwrap().len(), 2);
    let restore = json!({"op":"restore","id":entry["id"]});
    assert!(command(&b, restore.clone()).is_err());
    a.0.create_folder("work")?;
    command(&a, restore)?;
    assert_eq!(a.0.read(1, 1, 1)?["folder"], "work (2)");
    command(&a, json!({"op":"trash","kind":"note","id":1}))?;
    let id = a.snapshot()?["trash"][0]["id"].clone();
    repo.connect()?
        .execute("UPDATE trash SET deleted_at=unixepoch()-2592000", [])?;
    assert_eq!(a.snapshot()?["trash"], json!([]));
    assert!(command(&a, json!({"op":"restore","id":id})).is_err());
    let mut db = repo.connect()?;
    assert_eq!(super::trash_repository::expire_batch(&mut db)?, 1);
    assert_eq!(super::trash_repository::expire_batch(&mut db)?, 0);
    assert_eq!(b.snapshot()?["documents"].as_array().unwrap().len(), 2);
    Ok(())
}

#[tokio::test]
async fn attachments_follow_owner_and_document_references() -> Result<()> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let (_dir, repo) = fixture().await?;
    let a = Library(repo.for_user(1)?);
    let b = Library(repo.for_user(2)?);
    let bytes=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=")?;
    let image = crate::images::upload(&a.0, bytes, None)?;
    assert_eq!(image["attachment_id"], 1);
    assert!(crate::images::read(&b.0, 1).is_err());
    let db = repo.connect()?;
    let count = || {
        db.query_row("SELECT count(*) FROM note_attachments", [], |r| {
            r.get::<_, i64>(0)
        })
    };
    a.0.create("work", None, "![x](/api/attachments/1)")?;
    assert_eq!(count()?, 1);
    a.0.create("work",None,"![x](https://elsewhere.example/api/attachments/1)\n`![y](/api/attachments/1)`\n![z](/api/attachments/1.png)")?;
    assert_eq!(count()?, 1);
    command(
        &a,
        json!({"op":"create","kind":"drawing","folder":"work","title":"Flow"}),
    )?;
    let scene =
        json!({"elements":[{"type":"image","id":"i","fileId":"abc"}],"attachments":{"abc":1}});
    let save =
        json!({"op":"save","kind":"drawing","id":1,"revision":1,"content":scene.to_string()});
    command(&a, save.clone())?;
    command(
        &b,
        json!({"op":"create","kind":"drawing","folder":"work","title":"Other"}),
    )?;
    let mut other = save;
    other["id"] = json!(2);
    assert!(command(&b, other).is_err());
    a.0.edit(
        1,
        "*** Begin Patch\n@@\n-![x](/api/attachments/1)\n+removed\n*** End Patch",
    )?;
    assert_eq!(count()?, 0);
    assert_eq!(
        db.query_row("SELECT count(*) FROM drawing_attachments", [], |r| r
            .get::<_, i64>(0))?,
        1
    );
    command(&a, json!({"op":"trash","kind":"drawing","id":1}))?;
    let id = a.snapshot()?["trash"][0]["id"].clone();
    assert!(command(&b, json!({"op":"purge","id":id})).is_err());
    command(&a, json!({"op":"purge","id":id}))?;
    assert!(crate::images::read(&a.0, 1).is_ok());
    let mut db = repo.connect()?;
    assert_eq!(crate::images::sweep(&mut db, RETENTION)?, 0);
    db.execute(
        "UPDATE attachments SET unused_since=unixepoch()-2592000",
        [],
    )?;
    assert_eq!(crate::images::sweep(&mut db, RETENTION)?, 1);
    assert!(crate::images::read(&a.0, 1).is_err());
    Ok(())
}

#[tokio::test]
async fn drawing_links_and_endpoints_only_resolve_active_targets() -> Result<()> {
    use super::drawings::*;
    let (_dir, repo) = fixture().await?;
    let a = Library(repo.for_user(1)?);
    repo.for_user(2)?.create("work", None, "private")?;
    a.0.create("work", None, "own")?;
    let new = |note| {
        serde_json::from_value(json!({"folder":"work","title":"Flow","scene":{"elements":[
 {"type":"text","id":"a","text":"a"},
 {"type":"arrow","id":"b","startBinding":{"elementId":"a"}},
 {"type":"rectangle","id":"c","link":format!("/notes/{note}"),"boundElements":[{"id":"a","type":"text"}]}
 ]}})).unwrap()
    };
    assert!(create(&a.0, new(1)).is_err());
    let mut deleted: Create = new(1);
    deleted.scene.as_mut().unwrap()["elements"][2]["isDeleted"] = json!(true);
    let hidden = create(&a.0, deleted)?;
    let revive = json!({"drawing_id":hidden["drawing_id"],"revision":hidden["revision"],
      "upsert":[{"type":"rectangle","id":"c","link":"/notes/1"}]});
    assert!(edit(&a.0, serde_json::from_value(revive)?).is_err());
    let board = create(&a.0, new(2))?;
    let get = |structured| {
        read(
            &a.0,
            serde_json::from_value(
                json!({"drawing_id":board["drawing_id"],"structured":structured}),
            )
            .unwrap(),
        )
    };
    assert_eq!(get(false)?["elements"][2]["note_id"], 2);
    command(&a, json!({"op":"trash","kind":"note","id":2}))?;
    edit(
        &a.0,
        serde_json::from_value(
            json!({"drawing_id":board["drawing_id"],"revision":board["revision"],"remove":["a"]}),
        )?,
    )?;
    let result = get(false)?;
    assert!(result["elements"][0]["from"].is_null());
    assert!(result["elements"][1]["note_id"].is_null());
    assert_eq!(
        get(true)?["scene"]["elements"][1]["boundElements"],
        json!([])
    );
    Ok(())
}

#[tokio::test]
async fn compact_cards_follow_the_current_note_and_keep_render_sources_literal() -> Result<()> {
    use super::drawings::*;
    let (_dir, repo) = fixture().await?;
    let owner = Library(repo.for_user(1)?);
    repo.for_user(2)?
        .create("private", None, "another user's note")?;
    let folder = "Owner's 100%_notes";
    let note = owner
        .0
        .create(folder, Some("A customer's order"), "updated body")?;
    let id = note["note_id"].as_i64().unwrap();
    let source = "Item,Quantity\nO'Reilly,001";
    let created = create(
        &owner.0,
        serde_json::from_value(json!({
            "folder":folder,"title":"Q1's plans","scene":{"elements":[
                {"type":"text","id":"card","text":"old body","link":format!("/notes/{id}"),"customData":{"noteId":id}},
                {"type":"text","id":"csv","text":"table","customData":{"format":"CSV","source":source}}
            ]}
        }))?,
    )?;
    let get = || {
        read(
            &owner.0,
            Read {
                drawing_id: created["drawing_id"].as_i64().unwrap(),
                structured: false,
            },
        )
    };
    let view = get()?;
    assert_eq!(view["elements"][1]["customData"]["source"], source);
    assert_eq!(
        view["elements"][0]["text"],
        "A customer's order\nupdated body"
    );
    command(&owner, json!({"op":"trash","kind":"note","id":id}))?;
    let hidden = get()?;
    assert_eq!(hidden["elements"][0]["unavailable"], true);
    assert!(hidden["elements"][0]["text"].is_null());
    Ok(())
}

#[tokio::test]
async fn account_settings_follow_the_actor() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let db = repo.connect()?;
    db.execute(
        "INSERT INTO workspaces(name,slug) VALUES('Team','team')",
        [],
    )?;
    db.execute("INSERT INTO users(username) VALUES('bob'),('carol')", [])?;
    let bob = Library(repo.for_user(3)?);
    assert_eq!(bob.0.workspace_id, 4);
    command(&bob, json!({"op":"timeZone","zone":"Asia/Kolkata"}))?;
    assert_eq!(
        db.query_row(
            "SELECT username FROM users WHERE time_zone='Asia/Kolkata'",
            [],
            |r| r.get::<_, String>(0)
        )?,
        "bob"
    );
    assert!(db.query_row(
        "SELECT time_zone IS NULL FROM users WHERE username='carol'",
        [],
        |r| r.get::<_, bool>(0)
    )?);
    Ok(())
}
