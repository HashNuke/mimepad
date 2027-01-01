use super::*;
use crate::storage::bind;
use crate::{notes::Repository, search};
use std::path::Path;

pub(super) async fn fixture() -> Result<(tempfile::TempDir, Repository)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
    std::fs::create_dir_all(&root)?;
    let dir = tempfile::tempdir_in(root)?;
    let repo = Repository::open(dir.path(), &url::Url::parse("https://example.com/mcp")?)
        .await?
        .0;
    crate::password::insert(&repo.connect()?, "alice", "test")?;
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
        a.0.edit(1, 1, "*** Begin Patch\n@@\n-secret\n+draft\n*** End Patch")
            .is_err()
    );
    assert_eq!(
        search::grep(&a.0, None, vec!["secret".into()])?["lines"],
        json!([])
    );
    assert_eq!(b.snapshot()?["documents"].as_array().unwrap().len(), 2);
    let snapshot = deleted_page(&a)?;
    let entries = snapshot["trash"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    let entry = entries
        .iter()
        .find(|e| e["documents"][0]["kind"] == "note")
        .unwrap();
    assert_eq!(entry["documents"].as_array().unwrap().len(), 1);
    let restore = json!({"op":"restore","id":entry["id"]});
    assert!(command(&b, restore.clone()).is_err());
    a.0.create_folder("work")?;
    let restored = command(&a, restore)?;
    assert_eq!(restored["url"], "https://example.com/w/personal/notes/1");
    assert_eq!(a.snapshot()?["documents"].as_array().unwrap().len(), 1);
    let sibling = deleted_page(&a)?["trash"][0]["id"].clone();
    assert_eq!(
        command(&a, json!({"op":"restore","id":sibling}))?["folder"],
        "work (2)"
    );
    assert_eq!(a.0.read(1, 1, 1)?["folder"], "work (2)");
    command(&a, json!({"op":"trash","kind":"note","id":1}))?;
    let id = deleted_page(&a)?["trash"][0]["id"].clone();
    repo.connect()?
        .execute("UPDATE trash SET deleted_at=unixepoch()-2592000", [])?;
    assert_eq!(deleted_page(&a)?["trash"][0]["id"], id);
    repo.connect()?
        .execute("UPDATE trash SET deleted_at=unixepoch()-2678400", [])?;
    assert_eq!(deleted_page(&a)?["trash"], json!([]));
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
    let count = || db.one::<i64>("SELECT count(*) FROM note_attachments", []);
    a.0.create("work", None, "![x](/api/attachments/1)")?;
    assert_eq!(count()?, 1);
    // Browser resizes are ordinary Markdown edits. Two occurrences still
    // share one attachment, even after an MCP client removes one of them.
    let first = r#"![x](/api/attachments/1 "Title"){width=360}"#;
    let second = "![x](/api/attachments/1){width=240}";
    command(
        &a,
        json!({"op":"save","kind":"note","id":1,"revision":1,
        "content":format!("{first}\n{second}")}),
    )?;
    assert_eq!(count()?, 1);
    assert_eq!(
        a.0.read(1, 1, 2)?["content"],
        format!("1\t{first}\n2\t{second}\n")
    );
    let patch = format!("*** Begin Patch\n@@\n-{first}\n {second}\n*** End Patch");
    assert!(a.0.edit(1, 1, &patch).unwrap_err().is::<Conflict>());
    a.0.edit(1, 2, &patch)?;
    assert_eq!(a.read("notes", 1)?["content"], second);
    assert!(crate::images::read(&b.0, 1).is_err());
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
    {
        let tx = a.0.connect()?.write()?;
        a.0.authorize(&tx, Permission::Edit)?;
        let store = a.0.store(&tx);
        let note = store.duplicate(Kind::Note, 1, "copy")?;
        let drawing = store.duplicate(Kind::Drawing, 1, "copy")?;
        assert!(tx.exists(
            "SELECT 1 FROM note_attachments WHERE note_id=? AND attachment_id=1",
            bind![note]
        )?);
        assert!(tx.exists("SELECT 1 FROM drawing_attachments WHERE drawing_id=? AND attachment_id=1 AND file_id='abc'",bind![drawing])?);
    }
    command(
        &b,
        json!({"op":"create","kind":"drawing","folder":"work","title":"Other"}),
    )?;
    let mut other = save;
    other["id"] = json!(2);
    assert!(command(&b, other).is_err());
    a.0.edit(
        1,
        3,
        &format!("*** Begin Patch\n@@\n-{second}\n+removed\n*** End Patch"),
    )?;
    assert_eq!(count()?, 0);
    assert_eq!(
        db.one::<i64>("SELECT count(*) FROM drawing_attachments", [])?,
        1
    );
    command(&a, json!({"op":"trash","kind":"drawing","id":1}))?;
    let id = deleted_page(&a)?["trash"][0]["id"].clone();
    assert!(command(&b, json!({"op":"purge","id":id})).is_err());
    command(&a, json!({"op":"purge","id":id}))?;
    assert!(crate::images::read(&a.0, 1).is_ok());
    let mut db = repo.connect()?;
    assert_eq!(crate::images::sweep(&mut db, RETENTION)?, 0);
    db.execute(
        "UPDATE attachments SET unused_since=unixepoch()-2678400",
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
    let (saved, statements) = crate::storage::count_queries(|| {
        edit(
            &a.0,
            serde_json::from_value(
                json!({"drawing_id":board["drawing_id"],"revision":board["revision"],"remove":["a"]}),
            )?,
        )
    });
    assert_eq!(saved?["url"], board["url"]);
    assert!((1..=7).contains(&statements), "drawing edit {statements}");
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
                {"type":"text","id":"card","text":"old body","link":format!("/notes/{id}#details"),"customData":{"noteId":id}},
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
    let full = read(
        &owner.0,
        Read {
            drawing_id: created["drawing_id"].as_i64().unwrap(),
            structured: true,
        },
    )?;
    assert_eq!(
        full["references"][0]["url"],
        format!("https://example.com/w/personal/notes/{id}#details")
    );
    let view = get()?;
    assert_eq!(
        view["elements"][0]["url"],
        format!("https://example.com/w/personal/notes/{id}#details")
    );
    assert_eq!(view["elements"][1]["customData"]["source"], source);
    assert_eq!(
        view["elements"][0]["text"],
        "A customer's order\nupdated body"
    );
    command(&owner, json!({"op":"trash","kind":"note","id":id}))?;
    let hidden = get()?;
    let scene = read(
        &owner.0,
        Read {
            drawing_id: created["drawing_id"].as_i64().unwrap(),
            structured: true,
        },
    )?;
    assert!(scene["scene"]["elements"][0]["link"].is_null());
    assert!(
        !owner.read("drawings", created["drawing_id"].as_i64().unwrap())?["content"]
            .as_str()
            .unwrap()
            .contains("old body")
    );
    assert_eq!(hidden["elements"][0]["unavailable"], true);
    assert!(hidden["elements"][0]["text"].is_null());
    command(
        &owner,
        json!({"op":"restore","id":deleted_page(&owner)?["trash"][0]["id"]}),
    )?;
    command(
        &owner,
        json!({"op":"save","kind":"drawing","id":created["drawing_id"],"revision":scene["revision"],"content":scene["scene"].to_string()}),
    )?;
    assert_eq!(get()?["elements"][0]["note_id"], id);
    assert_eq!(get()?["elements"][0]["text"], view["elements"][0]["text"]);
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
        db.one::<String>(
            "SELECT username FROM users WHERE time_zone='Asia/Kolkata'",
            []
        )?,
        "bob"
    );
    assert!(db.one::<bool>(
        "SELECT time_zone IS NULL FROM users WHERE username='carol'",
        []
    )?);
    Ok(())
}

#[tokio::test]
async fn browser_and_mcp_share_content_revisions() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    repo.connect()?.batch(
        "INSERT INTO workspaces(name,slug) VALUES('Team','team');
         INSERT INTO memberships VALUES(3,1,'admin'),(3,2,'editor');",
    )?;
    let browser = Library(repo.workspace(1, 3));
    let agent = repo.workspace(2, 3);
    let note = agent.create("work", None, "one\ntwo")?;
    let id = note["note_id"].as_i64().unwrap();
    let save = |revision| json!({"op":"save","kind":"note","id":id,"revision":revision,"content":"one\nsecond"});
    let (saved, web_queries) = crate::storage::count_queries(|| command(&browser, save(1)));
    assert_eq!(saved?["revision"], 2);
    let patch = "*** Begin Patch\n@@\n-one\n+first\n*** End Patch";
    assert!(agent.edit(id, 1, patch).unwrap_err().is::<Conflict>());
    assert_eq!(agent.read(id, 1, 2)?["content"], "1\tone\n2\tsecond\n");
    let (edited, tool_queries) = crate::storage::count_queries(|| agent.edit(id, 2, patch));
    assert_eq!(edited?["revision"], 3);
    assert!(
        (1..=7).contains(&web_queries) && (1..=7).contains(&tool_queries),
        "web {web_queries}, tool {tool_queries}"
    );
    assert!(command(&browser, save(2)).unwrap_err().is::<Conflict>());
    assert_eq!(agent.read(id, 1, 2)?["content"], "1\tfirst\n2\tsecond\n");
    Ok(())
}

#[tokio::test]
async fn workspace_access_tracks_membership_and_individual_favorites() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let db = repo.connect()?;
    db.batch(
        "INSERT INTO workspaces(name,slug) VALUES('Team','team');
    INSERT INTO memberships VALUES(3,1,'admin'),(3,2,'viewer');",
    )?;
    let a = Library(repo.workspace(1, 3));
    let b = Library(repo.workspace(2, 3));
    assert!(b.0.create("work", None, "bypass").is_err());
    let new = json!({"op":"create","kind":"note","title":"Test","folder":"work"});
    assert!(command(&b, new.clone()).is_err());
    let created = command(&a, new)?;
    assert_eq!(created["url"], "https://example.com/w/team/notes/1");
    assert_eq!(b.snapshot()?["documents"][0]["url"], created["url"]);
    command(&b, json!({"op":"star","kind":"note","id":1,"starred":true}))?;
    assert_eq!(a.snapshot()?["documents"][0]["starred"], false);
    assert_eq!(b.snapshot()?["documents"][0]["starred"], true);
    db.execute(
        "UPDATE memberships SET role='editor' WHERE user_id=2 AND workspace_id=3",
        [],
    )?;
    let save = json!({"op":"save","kind":"note","id":1,"revision":1,"content":"shared"});
    assert_eq!(command(&b, save.clone())?["url"], created["url"]);
    assert!(command(&a, save).unwrap_err().is::<Conflict>());
    command(&b, json!({"op":"trash","kind":"note","id":1}))?;
    assert!(command(&b, json!({"op":"purge","id":1})).is_err());
    db.execute(
        "DELETE FROM memberships WHERE workspace_id=3 AND user_id=2",
        [],
    )?;
    assert!(b.snapshot().is_err());
    db.execute("INSERT INTO memberships VALUES(3,2,'viewer')", [])?;
    assert_eq!(deleted_page(&b)?["trash"], json!([]));
    command(&a, json!({"op":"restore","id":1}))?;
    assert_eq!(b.snapshot()?["documents"][0]["starred"], false);
    Ok(())
}

#[tokio::test]
async fn viewers_only_read_active_image_references() -> Result<()> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let (_dir, repo) = fixture().await?;
    let db = repo.connect()?;
    db.batch(
        "INSERT INTO workspaces(name,slug) VALUES('Team','team');
    INSERT INTO memberships VALUES(3,1,'admin'),(3,2,'viewer');",
    )?;
    let a = Library(repo.workspace(1, 3));
    let b = repo.workspace(2, 3);
    let bytes=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=")?;
    assert!(crate::images::upload(&b, bytes.clone(), None).is_err());
    let uploaded = crate::images::upload(&a.0, bytes, None)?;
    assert_eq!(uploaded["url"], "https://example.com/api/w/3/attachments/1");
    assert!(crate::images::read(&b, 1).is_err());
    command(
        &a,
        json!({"op":"create","kind":"note","title":"Test","folder":"work"}),
    )?;
    command(
        &a,
        json!({"op":"save","kind":"note","id":1,"revision":1,"content":"![ref](/api/w/3/attachments/1)"}),
    )?;
    assert!(crate::images::read(&b, 1).is_ok());
    command(&a, json!({"op":"trash","kind":"note","id":1}))?;
    assert!(crate::images::read(&b, 1).is_err());
    assert!(crate::images::read(&a.0, 1).is_ok());
    Ok(())
}

#[tokio::test]
async fn recover_earlier_deletions_using_latest_folder_identity() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let a = Library(repo.for_user(1)?);
    a.0.create("work", None, "first")?;
    a.0.create("work", None, "second")?;
    command(&a, json!({"op":"trash","kind":"note","id":1}))?;
    command(
        &a,
        json!({"op":"renameFolder","folder":"work","name":"plans"}),
    )?;
    let page = deleted_page(&a)?;
    assert!(page["folders"][0]["identity"].is_string());
    assert_eq!(
        page["folders"][0]["identity"],
        page["trash"][0]["originalFolderId"]
    );
    command(&a, json!({"op":"color","folder":"plans","color":"teal"}))?;
    command(&a, json!({"op":"trashFolder","folder":"plans"}))?;
    a.0.create_folder("plans")?;
    let first = command(&a, json!({"op":"restore","id":1}))?;
    assert_eq!(first["folder"], "plans (2)");
    assert_eq!(a.snapshot()?["folders"][1]["color"], "teal");
    command(
        &a,
        json!({"op":"renameFolder","folder":"plans (2)","name":"updated"}),
    )?;
    assert_eq!(
        command(&a, json!({"op":"restore","id":2}))?["folder"],
        "updated"
    );
    Ok(())
}

#[tokio::test]
async fn stable_pages_and_literal_workspace_search() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let a = Library(repo.for_user(1)?);
    a.0.create_folder("inbox")?;
    let db = repo.connect()?;
    db.batch("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<2000)
 INSERT INTO notes(workspace_id,title,folder,content,updated_at)
 SELECT 1,'same','inbox',CASE WHEN i=1 THEN replace(printf('%0500d',0),'0','İ')||'50%_hello' ELSE 'other' END,10 FROM n")?;
    let page = |offset, query: &str| {
        a.page(Page {
            offset,
            query: query.into(),
            ..Default::default()
        })
    };
    let first = page(0, "")?;
    assert_eq!(first["documents"].as_array().unwrap().len(), 50);
    assert_eq!(first["documents"][0]["id"], 2000);
    assert!(first["documents"][0].get("content").is_none());
    assert_eq!(page(50, "")?["documents"][0]["id"], 1950);
    assert_eq!(page(1950, "")?["more"], false);
    assert_eq!(first["trashCount"], 0);
    assert!(first["documents"][0].get("revision").is_none());
    assert!(first["documents"][0].get("created").is_none());
    assert_eq!(page(2000, "")?["documents"], json!([]));
    let hit = page(0, "%_HELLO")?;
    assert_eq!(hit["documents"][0]["id"], 1);
    assert!(
        hit["documents"][0]["snippet"]
            .as_str()
            .unwrap()
            .contains("%_hello")
    );
    assert_eq!(
        Library(repo.for_user(2)?).page(Page::default())?["documents"],
        json!([])
    );
    command(&a, json!({"op":"trashFolder","folder":"inbox"}))?;
    let deleted = a.page(Page {
        collection: "Trash".into(),
        query: "%_HELLO".into(),
        ..Default::default()
    })?;
    assert_eq!(deleted["trashCount"], 2000);
    assert_eq!(a.snapshot()?["trash"], json!([]));
    assert_eq!(deleted["trash"].as_array().unwrap().len(), 1);
    assert!(
        deleted["trash"][0]["documents"][0]["snippet"]
            .as_str()
            .unwrap()
            .contains("%_hello")
    );
    assert_eq!(deleted_page(&a)?["trash"].as_array().unwrap().len(), 50);
    Ok(())
}

#[tokio::test]
async fn resolve_internal_links_without_rewriting_markdown() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let a = Library(repo.for_user(1)?);
    a.0.create("work", None, "target")?;
    let body = "[one](/notes/1) [anchor](/w/personal/notes/1?q=x#title) [two](https://example.com/w/personal/notes/1) [three](https://other.invalid/notes/1) `[code](/notes/2)`";
    a.0.create("work", None, body)?;
    repo.connect()?
        .execute("UPDATE workspaces SET slug='mine' WHERE id=1", [])?;
    let doc = a.read("notes", 2)?;
    assert_eq!(doc["content"], body);
    assert_eq!(
        doc["links"]["/notes/1"],
        "https://example.com/w/mine/notes/1"
    );
    assert_eq!(
        doc["links"]["https://example.com/w/personal/notes/1"],
        "https://example.com/w/mine/notes/1"
    );
    assert_eq!(
        doc["links"]["/w/personal/notes/1?q=x#title"],
        "https://example.com/w/mine/notes/1?q=x#title"
    );
    assert_eq!(doc["links"].as_object().unwrap().len(), 3);
    Ok(())
}

fn deleted_page(a: &Library) -> Result<Value> {
    a.page(Page {
        collection: "Trash".into(),
        ..Default::default()
    })
}

#[tokio::test]
async fn restore_races_with_purge_and_other_siblings() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let lib = Library(repo.for_user(1)?);
    for title in ["first", "second", "third"] {
        lib.0.create("folder", Some(title), "text")?;
    }
    command(&lib, json!({"op":"trashFolder","folder":"folder"}))?;
    lib.0.create_folder("folder")?;
    let rows = deleted_page(&lib)?;
    let run = |at: usize, op: &str| command(&lib, json!({"op":op,"id":rows["trash"][at]["id"]}));
    std::thread::scope(|s| {
        let first = s.spawn(|| run(0, "restore"));
        let second = s.spawn(|| run(1, "restore"));
        for task in [first, second] {
            assert_eq!(task.join().unwrap().unwrap()["folder"], "folder (2)");
        }
        let restore = s.spawn(|| run(2, "restore"));
        let purge = s.spawn(|| run(2, "purge"));
        let outcomes = [restore.join().unwrap(), purge.join().unwrap()];
        assert_eq!(outcomes.iter().filter(|x| x.is_ok()).count(), 1);
        let error = outcomes.into_iter().find_map(Result::err).unwrap();
        assert!(matches!(
            error.downcast_ref::<crate::storage::Error>(),
            Some(crate::storage::Error::Missing)
        ));
    });
    assert_eq!(lib.snapshot()?["trashCount"], 0);
    Ok(())
}

#[tokio::test]
async fn selected_folders_follow_identity_through_trash() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let a = Library(repo.for_user(1)?);
    let db = repo.connect()?;
    a.0.create("work", None, "first")?;
    a.0.create("work", None, "second")?;
    db.batch("INSERT INTO oauth_grants(user_id,client,resource,redirect,challenge,code_hash,code_exp,access_mode)
        VALUES(1,'client','resource','redirect','s256','hash',999,'selected');
        INSERT INTO grant_workspaces VALUES(1,1,0);
        INSERT INTO grant_folders SELECT 1,workspace_id,identity FROM folders WHERE name='work';")?;
    let count = || db.one::<i64>("SELECT count(*) FROM grant_folders", []);
    let live = || {
        db.one::<i64>(
            "SELECT count(*) FROM grant_folders JOIN folders USING(workspace_id,identity)",
            [],
        )
    };
    command(&a, json!({"op":"trashFolder","folder":"work"}))?;
    assert_eq!((count()?, live()?), (1, 0));
    a.0.create_folder("work")?;
    assert_eq!(live()?, 0);
    let entries = deleted_page(&a)?["trash"].clone();
    command(&a, json!({"op":"purge","id":entries[0]["id"]}))?;
    assert_eq!(count()?, 1);
    let folder = command(&a, json!({"op":"restore","id":entries[1]["id"]}))?["folder"].clone();
    assert_eq!(live()?, 1);
    command(&a, json!({"op":"trashFolder","folder":folder}))?;
    db.execute("UPDATE trash SET deleted_at=unixepoch()-2678400", [])?;
    trash_repository::expire_batch(&mut repo.connect()?)?;
    assert_eq!(count()?, 0);
    assert!(!db.one::<bool>("SELECT all_folders FROM grant_workspaces", [])?);
    db.execute("DELETE FROM oauth_grants", [])?;
    assert!(!db.exists("SELECT 1 FROM grant_workspaces", [])?);
    Ok(())
}

#[tokio::test]
async fn scoped_mcp_intersects_membership_and_live_folder_identity() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let db = repo.connect()?;
    db.batch("INSERT INTO workspaces(name,slug) VALUES('Team','team');
    INSERT INTO memberships VALUES(3,1,'admin'),(3,2,'editor');
    INSERT INTO oauth_grants(user_id,client,resource,redirect,challenge,code_hash,code_exp,access_mode)
        VALUES(2,'client','resource','redirect','s256','hash',999,'selected');
    INSERT INTO grant_workspaces VALUES(1,3,0);
    INSERT INTO folders(workspace_id,name) VALUES(3,'public'),(3,'hidden');
    INSERT INTO grant_folders SELECT 1,workspace_id,identity FROM folders WHERE name='public';
    INSERT INTO notes(workspace_id,folder,title,content) VALUES(3,'hidden','secret','needle');")?;
    let access = crate::auth::ToolAccess {
        user_id: 2,
        connection_id: Some(db.one("SELECT connection_id FROM oauth_grants", [])?),
    };
    let scoped = repo.tool_notebook(&access, 3);
    let restricted = Library(repo.tool_notebook(&access, 3));
    assert!(restricted.read("notes", 1).is_err());
    db.batch("UPDATE folders SET label='Visible',parent=(SELECT identity FROM folders WHERE workspace_id=3 AND name='hidden') WHERE name='public' AND workspace_id=3")?;
    let virtual_roots = restricted.snapshot()?;
    assert_eq!(virtual_roots["folders"][0]["label"], "Visible");
    assert!(!virtual_roots.to_string().contains("hidden"));
    assert!(
        command(
            &restricted,
            json!({"op":"subfolder","name":"leak","parent":"hidden"})
        )
        .is_err()
    );
    db.batch("UPDATE folders SET label=NULL,parent=NULL WHERE name='public' AND workspace_id=3")?;
    assert!(
        command(
            &restricted,
            json!({"op":"duplicate","kind":"note","id":1,"title":"copy"})
        )
        .is_err()
    );
    assert_eq!(
        repo.discovery(&access)?["workspaces"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let missing = repo
        .tool_notebook(&access, 999)
        .folders("")
        .unwrap_err()
        .to_string();
    assert_eq!(
        repo.tool_notebook(&access, 2)
            .folders("")
            .unwrap_err()
            .to_string(),
        missing
    );
    db.batch("INSERT INTO attachments(workspace_id,digest,mime_type,bytes) VALUES(3,X'01','image/png',X'00');
      INSERT INTO note_attachments VALUES(3,1,1);
      INSERT INTO drawings(workspace_id,folder,title,scene) VALUES(3,'hidden','secret',json_object('elements',json_array()));")?;
    assert!(crate::images::read(&scoped, 1).is_err());
    assert!(
        scoped
            .create("public", None, "![x](/api/w/3/attachments/1)")
            .is_err()
    );
    assert!(drawings::create(&scoped,serde_json::from_value(json!({"folder":"public","title":"Test","scene":{"elements":[{"type":"image","id":"a","fileId":"x"}],"attachments":{"x":1}}}))?).is_err());
    assert!(
        drawings::read(
            &scoped,
            drawings::Read {
                drawing_id: 1,
                structured: true
            }
        )
        .is_err()
    );
    assert_eq!(
        drawings::search(
            &scoped,
            drawings::Search {
                query: String::new()
            }
        )?["drawings"],
        json!([])
    );
    assert_eq!(scoped.folders("")?, ["public"]);
    assert!(scoped.read(1, 1, 1).is_err());
    assert!(scoped.create_folder("other").is_err());
    assert!(scoped.create("hidden", None, "blocked").is_err());
    assert_eq!(
        scoped.create("public", None, "needle")?["url"],
        "https://example.com/w/team/notes/2"
    );
    let (note, reads) = crate::storage::count_queries(|| scoped.read(2, 1, 1));
    let (hits, searches) =
        crate::storage::count_queries(|| search::grep(&scoped, None, vec!["needle".into()]));
    let hits = hits?;
    assert_eq!(hits["lines"].as_array().unwrap().len(), 1);
    let url = "https://example.com/w/team/notes/2";
    assert_eq!(note?["url"], url);
    assert_eq!(hits["lines"][0]["url"], url);
    assert!(
        (1..=6).contains(&reads) && (1..=6).contains(&searches),
        "scoped read {reads}, search {searches}"
    );
    db.execute(
        "UPDATE folders SET name='renamed' WHERE workspace_id=3 AND name='public'",
        [],
    )?;
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let png=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=")?;
    let image = crate::images::upload(&scoped, png.clone(), None)?["attachment_id"]
        .as_i64()
        .unwrap();
    assert!(crate::images::read(&scoped, image).is_ok());
    let reference = format!("![x](/api/w/3/attachments/{image})");
    scoped.create("renamed", None, &reference)?;
    db.execute(
        "UPDATE notes SET folder='hidden' WHERE content=?",
        bind![reference],
    )?;
    assert!(crate::images::read(&scoped, image).is_err());
    let repeated = crate::images::upload(&scoped, png, None)?["attachment_id"]
        .as_i64()
        .unwrap();
    assert_ne!(image, repeated);
    assert!(crate::images::read(&scoped, repeated).is_ok());
    db.execute(
        "UPDATE notes SET content='broken ![x](/api/w/3/attachments/1)' WHERE id=2",
        [],
    )?;
    scoped.edit(2,1,"*** Begin Patch\n@@\n-broken ![x](/api/w/3/attachments/1)\n+fixed ![x](/api/w/3/attachments/1)\n*** End Patch")?;
    assert_eq!(
        scoped.read(2, 1, 1)?["content"],
        "1\tfixed ![x](/api/w/3/attachments/1)\n"
    );
    assert!(!db.exists("SELECT 1 FROM note_attachments WHERE note_id=2", [])?);
    assert!(crate::images::read(&scoped, 1).is_err());
    let card = drawings::create(
        &repo.workspace(1, 3),
        serde_json::from_value(
            json!({"folder":"renamed","title":"Test","scene":{"elements":[{"type":"text","id":"a","text":"private body","customData":{"noteId":1},"link":"/w/team/notes/1"}]}}),
        )?,
    )?;
    for structured in [false, true] {
        let v = drawings::read(
            &scoped,
            drawings::Read {
                drawing_id: card["drawing_id"].as_i64().unwrap(),
                structured,
            },
        )?;
        assert!(!v.to_string().contains("noteId"));
        assert!(!v.to_string().contains("private body") && !v.to_string().contains("needle"));
    }
    assert_eq!(scoped.folders("")?, ["renamed"]);
    db.execute(
        "UPDATE memberships SET role='viewer' WHERE workspace_id=3 AND user_id=2",
        [],
    )?;
    assert!(scoped.create("renamed", None, "blocked").is_err());
    assert!(scoped.read(2, 1, 1).is_ok());
    db.execute(
        "DELETE FROM memberships WHERE workspace_id=3 AND user_id=2",
        [],
    )?;
    assert!(scoped.read(2, 1, 1).is_err());
    db.execute("INSERT INTO memberships VALUES(3,2,'editor')", [])?;
    assert_eq!(scoped.folders("")?, ["renamed"]);
    db.execute("DELETE FROM oauth_grants", [])?;
    assert!(scoped.read(2, 1, 1).is_err());
    Ok(())
}

#[tokio::test]
async fn library_query_count_is_independent_of_page_size() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let lib = Library(repo.for_user(1)?);
    let insert = |i| {
        lib.0.create(
            "work",
            Some(&format!("Ångström {i}")),
            "Résumé λ literal %_?",
        )
    };
    insert(0)?;
    let measure = || crate::storage::count_queries(|| lib.snapshot());
    let (page, single) = measure();
    assert_eq!(page?["documents"].as_array().unwrap().len(), 1);
    for i in 1..52 {
        insert(i)?;
    }
    let (page, many) = measure();
    assert_eq!(page?["documents"].as_array().unwrap().len(), 50);
    assert_eq!(single, many);
    assert!(
        (1..=6).contains(&many),
        "expected bounded Laravel queries, got {many}"
    );
    for query in ["ÅNGSTRÖM", "RÉSUMÉ", "Λ literal %_?"] {
        let page = lib.page(Page {
            query: query.into(),
            offset: 50,
            title: true,
            ..Default::default()
        })?;
        assert_eq!(page["documents"].as_array().unwrap().len(), 2);
    }
    Ok(())
}

#[tokio::test]
async fn create_note_preserves_transport_defaults_without_reloading() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let lib = Library(repo.for_user(1)?);
    let (created, statements) =
        crate::storage::count_queries(|| lib.0.create("work", None, "plain"));
    let note = created?;
    assert_eq!(note["revision"], 1);
    assert_eq!(lib.0.read(1, 1, 1)?["title"], "Untitled");
    let browser = command(
        &lib,
        json!({"op":"create","kind":"note","folder":"work","title":""}),
    )?;
    assert_eq!(browser["revision"], 1);
    assert_ne!(browser["url"], note["url"]);
    assert!(
        (1..=7).contains(&statements),
        "plain note creation {statements}"
    );
    Ok(())
}

#[tokio::test]
async fn linked_documents_load_in_batches() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let lib = Library(repo.for_user(1)?);
    let mut elements = vec![];
    let mut markdown = String::new();
    for id in 1..=16 {
        lib.0.create("work", None, "body")?;
        let link = format!("/w/personal/notes/{id}");
        markdown.push_str(&format!("[n]({link})\n"));
        elements.push(
            json!({"type":"text","id":id.to_string(),"link":link,"customData":{"noteId":id}}),
        );
    }
    let note = lib.0.create("work", None, &markdown)?;
    let (board, create) = crate::storage::count_queries(|| {
        drawings::create(
            &lib.0,
            serde_json::from_value(
                json!({"title":"batch","folder":"work","scene":{"elements":elements}}),
            )?,
        )
    });
    let id = board?["drawing_id"].as_i64().unwrap();
    let (page, web) = crate::storage::count_queries(|| lib.read("drawings", id));
    assert_eq!(page?["cards"].as_array().unwrap().len(), 16);
    let (doc, md) =
        crate::storage::count_queries(|| lib.read("notes", note["note_id"].as_i64().unwrap()));
    assert_eq!(doc?["links"].as_object().unwrap().len(), 16);
    let (compact, mcp) = crate::storage::count_queries(|| {
        drawings::read(
            &lib.0,
            drawings::Read {
                drawing_id: id,
                structured: false,
            },
        )
    });
    assert_eq!(compact?["elements"][15]["note_id"], 16);
    assert!(
        create <= 14 && web <= 7 && md <= 7 && mcp <= 7,
        "create {create}, web {web}, markdown {md}, tool {mcp}"
    );
    Ok(())
}

#[tokio::test]
async fn model_queries_share_temporary_scope_and_rollback() -> Result<()> {
    #[laravel::model::model(table = "visible_folders")]
    struct VisibleFolder {
        #[key]
        pub identity: String,
        pub name: String,
        pub workspace_id: i64,
    }
    let (_dir, repo) = fixture().await?;
    let notebook = repo.for_user(1)?;
    let manager = repo
        .application
        .resolve::<laravel::db::DatabaseManager>()
        .await;
    let original = manager.connection_names();
    let tx = notebook.connect()?.write()?;
    notebook.authorize(&tx, Permission::Edit)?;
    tx.execute(
        "INSERT INTO folders(workspace_id,name) VALUES(1,'pending')",
        [],
    )?;
    let (rows, count) = crate::storage::count_queries(|| {
        tx.orm(async {
            VisibleFolder::query()
                .filter(VisibleFolder::workspace_id.eq(1_i64))
                .get()
                .await
        })
    });
    let rows = rows?;
    assert_eq!(count, 1);
    tx.orm(async {
        laravel::db::table("folders")
            .insert(
                laravel::db::Values::new()
                    .set("workspace_id", 1_i64)
                    .set("name", "builder"),
            )
            .await
    })?;
    tx.orm(async {
        repository::Note::create()
            .workspace_id(1_i64)
            .folder("pending")
            .auto_title(false)
            .title("transaction")
            .content("body")
            .await
    })?;
    assert!(rows.iter().any(|row| row.name == "pending"));
    let other = notebook.connect()?;
    assert!(!other.exists(
        "SELECT 1 FROM sqlite_temp_schema WHERE name='visible_folders'",
        []
    )?);
    assert!(!other.exists("SELECT 1 FROM folders WHERE name='pending'", [])?);
    drop(tx);
    assert!(!other.exists(
        "SELECT 1 FROM folders WHERE name IN ('pending','builder')",
        []
    )?);
    assert!(!other.exists("SELECT 1 FROM notes WHERE title='transaction'", [])?);
    drop(other);
    assert_eq!(manager.connection_names(), original);
    Ok(())
}

#[tokio::test]
async fn scoped_models_respect_folder_identity_and_drawing_lifecycle() -> Result<()> {
    use super::repository::{Drawing, Folder};
    let (_dir, repo) = fixture().await?;
    let lib = Library(repo.for_user(1)?);
    let created = command(
        &lib,
        json!({"op":"create","kind":"drawing","folder":"Case_%","title":"Canvas"}),
    )?;
    let id = created["id"].as_i64().unwrap();
    lib.0.create_folder("case_%")?;
    assert_eq!(lib.0.folders("Case_%")?, ["Case_%"]);
    let tx = lib.0.tool_read()?.0;
    let folder = tx
        .orm(async {
            Folder::query()
                .filter(Folder::workspace_id.eq(1_i64) & Folder::name.eq("Case_%"))
                .first()
                .await
        })?
        .unwrap();
    let drawing = tx
        .orm(async { Drawing::active(1).filter(Drawing::id.eq(id)).first().await })?
        .unwrap();
    assert_eq!(drawing.folder, folder.name);
    drop(tx);
    command(
        &lib,
        json!({"op":"renameFolder","folder":"Case_%","name":"Renamed"}),
    )?;
    let second = command(
        &lib,
        json!({"op":"create","kind":"drawing","folder":"Renamed","title":"Next"}),
    )?;
    repo.connect()?.execute(
        "UPDATE drawings SET updated_at=100 WHERE workspace_id=1",
        [],
    )?;
    let tx = lib.0.tool_read()?.0;
    let store = lib.0.store(&tx);
    assert_eq!(
        store.folder_by_id(&folder.identity)?.as_deref(),
        Some("Renamed")
    );
    let titles = store.board_titles()?;
    assert_eq!(titles[0].0, second["id"].as_i64().unwrap());
    assert_eq!(titles[1].0, id);
    drop(tx);
    command(&lib, json!({"op":"trash","kind":"drawing","id":id}))?;
    let tx = lib.0.tool_read()?.0;
    assert!(!tx.orm(async { Drawing::active(1).filter(Drawing::id.eq(id)).exists().await })?);
    Ok(())
}

#[tokio::test]
async fn attachment_associations_batch_without_claiming_unresolved_ids() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let lib = Library(repo.for_user(1)?);
    let db = repo.connect()?;
    db.batch("WITH RECURSIVE seq(id) AS (VALUES(1) UNION ALL SELECT id+1 FROM seq WHERE id<16)
        INSERT INTO attachments(workspace_id,digest,mime_type,bytes) SELECT 1,randomblob(16),'image/png',X'01' FROM seq")?;
    let body = (1..=17)
        .map(|id| format!("![{id}](/api/w/1/attachments/{id})"))
        .collect::<Vec<_>>()
        .join("\n");
    let (created, queries) = crate::storage::count_queries(|| lib.0.create("work", None, &body));
    let id = created?["note_id"].as_i64().unwrap();
    assert_eq!(
        db.one::<i64>(
            "SELECT count(*) FROM note_attachments WHERE note_id=?",
            bind![id]
        )?,
        16
    );
    assert!(
        queries <= 11,
        "association writes took {queries} statements"
    );
    Ok(())
}

#[tokio::test]
async fn nested_folder_page_and_lazy_children() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let lib = Library(repo.for_user(1)?);
    lib.0.create("A", Some("direct"), "text")?;
    lib.0.create("outside", Some("other"), "text")?;
    let child = |parent: &str, name: &str| {
        command(&lib, json!({"op":"subfolder","parent":parent,"name":name}))
    };
    let b = child("A", "B")?["folder"].as_str().unwrap().to_owned();
    let c = child("A", "C")?["folder"].as_str().unwrap().to_owned();
    let d = child(&b, "D")?["folder"].as_str().unwrap().to_owned();
    assert!(child("A", "B").is_err());
    child(&c, "D")?;
    for (folder, title) in [(&b, "child"), (&c, "sibling"), (&d, "deep")] {
        command(
            &lib,
            json!({"op":"create","kind":"drawing","folder":folder,"title":title}),
        )?;
    }
    let page = |args| lib.page(serde_json::from_value(args)?);
    let roots = page(json!({"folder":"A"}))?;
    assert_eq!(roots["folders"].as_array().unwrap().len(), 2);
    assert_eq!(roots["documents"].as_array().unwrap().len(), 4);
    let deep = roots["documents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["title"] == "deep")
        .unwrap();
    assert_eq!(deep["path"], json!(["A", "B", "D"]));
    let children = page(json!({"children":"A"}))?;
    assert_eq!(children["folders"].as_array().unwrap().len(), 2);
    assert_eq!(children["folders"][0]["hasChildren"], true);
    assert!(children.get("documents").is_none());
    assert_eq!(
        page(json!({"folder":b,"query":"sibling","scoped":true}))?["documents"],
        json!([])
    );
    assert!(command(&lib, json!({"op":"moveFolder","folder":"A","parent":d})).is_err());
    Ok(())
}

#[tokio::test]
async fn nested_identity_isolation_and_query_count() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let a = Library(repo.for_user(1)?);
    let b = Library(repo.for_user(2)?);
    a.0.create_folder("A")?;
    b.0.create_folder("private")?;
    assert!(command(&a, json!({"op":"subfolder","name":"B","parent":"private"})).is_err());
    let nested = command(&a, json!({"op":"subfolder","name":"B","parent":"A"}))?;
    let key = nested["folder"].as_str().unwrap();
    a.0.create(key, Some("entry"), "markdown")?;
    command(&a, json!({"op":"renameFolder","folder":key,"name":"B2"}))?;
    assert_eq!(a.0.read(1, 1, 1)?["folder"], key);
    assert!(
        command(
            &b,
            json!({"op":"moveFolder","folder":key,"parent":"private"})
        )
        .is_err()
    );
    let tx = a.0.tool_read()?.0;
    let (page, queries) = crate::storage::count_queries(|| {
        a.0.store(&tx).documents(&Page {
            folder: Some("A".into()),
            ..Page::default()
        })
    });
    assert_eq!(page?[0]["path"], json!(["A", "B2"]));
    assert_eq!(queries, 1);
    drop(tx);
    let moved = command(&a, json!({"op":"moveFolder","folder":key,"parent":null}))?;
    assert_eq!(moved["folder"], "B2");
    assert_eq!(a.0.read(1, 1, 1)?["folder"], "B2");
    assert_eq!(
        a.page(Page {
            folder: Some("A".into()),
            ..Page::default()
        })?["documents"],
        json!([])
    );
    Ok(())
}

#[tokio::test]
async fn nested_restore_tracks_surviving_ancestors_and_collisions() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let lib = Library(repo.for_user(1)?);
    lib.0.create_folder("A")?;
    let child = |parent: &str, name: &str| {
        command(&lib, json!({"op":"subfolder","name":name,"parent":parent}))
    };
    let b = child("A", "B")?["folder"].as_str().unwrap().to_owned();
    let d = child(&b, "D")?["folder"].as_str().unwrap().to_owned();
    lib.0.create(&d, None, "one")?;
    command(
        &lib,
        json!({"op":"create","kind":"drawing","folder":b,"title":"two"}),
    )?;
    command(&lib, json!({"op":"trashFolder","folder":b}))?;
    assert_eq!(lib.snapshot()?["documents"], json!([]));
    let trash = deleted_page(&lib)?["trash"].as_array().unwrap().clone();
    assert_eq!(trash.len(), 2);
    let note = trash
        .iter()
        .find(|e| e["documents"][0]["kind"] == "note")
        .unwrap();
    assert_eq!(note["path"], json!(["A", "B", "D"]));
    command(
        &lib,
        json!({"op":"renameFolder","folder":"A","name":"Root"}),
    )?;
    child("Root", "B")?;
    let preview = deleted_page(&lib)?;
    assert!(
        preview["trash"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["destination"][1] == "B (2)")
    );
    for kind in ["note", "drawing"] {
        let entry = trash
            .iter()
            .find(|e| e["documents"][0]["kind"] == kind)
            .unwrap();
        command(&lib, json!({"op":"restore","id":entry["id"]}))?;
    }
    let docs = lib.snapshot()?["documents"].as_array().unwrap().clone();
    assert_eq!(docs.len(), 2);
    assert!(
        docs.iter()
            .all(|d| d["path"][1] == "B (2)" && d["path"][0] == "Root")
    );
    assert_eq!(lib.read("notes", 1)?["path"], json!(["Root", "B (2)", "D"]));
    Ok(())
}

#[tokio::test]
async fn nested_parent_grant_survives_only_while_recoverable() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let lib = Library(repo.for_user(1)?);
    lib.0.create_folder("A")?;
    let b = command(&lib, json!({"op":"subfolder","name":"B","parent":"A"}))?;
    lib.0.create(b["folder"].as_str().unwrap(), None, "one")?;
    let db = repo.connect()?;
    db.batch("INSERT INTO oauth_grants(user_id,client,resource,redirect,challenge,code_hash,code_exp,access_mode)
        VALUES(1,'client','resource','redirect','s256','hash',999,'selected');
        INSERT INTO grant_workspaces VALUES(1,1,0);
        INSERT INTO grant_folders SELECT 1,workspace_id,identity FROM folders WHERE name='A';")?;
    command(&lib, json!({"op":"trashFolder","folder":"A"}))?;
    assert_eq!(db.one::<i64>("SELECT count(*) FROM grant_folders", [])?, 1);
    assert_eq!(lib.read("notes", 1)?["path"], json!(["A", "B"]));
    command(&lib, json!({"op":"purge","id":1}))?;
    assert_eq!(db.one::<i64>("SELECT count(*) FROM grant_folders", [])?, 0);
    assert_eq!(
        db.one::<i64>("SELECT count(*) FROM removed_folders", [])?,
        0
    );
    Ok(())
}

#[tokio::test]
async fn nested_index_tracks_literal_edits_without_reindexing_moves() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let lib = Library(repo.for_user(1)?);
    lib.0.create("A", Some("Test"), "Résumé İtems world")?;
    lib.0.create_folder("B")?;
    let db = repo.connect()?;
    let hits = |term: &str| {
        db.all::<i64>(
            "SELECT rowid FROM document_grams WHERE document_grams MATCH ? ORDER BY rowid",
            bind![term],
        )
    };
    assert_eq!(hits("rés")?, [1]);
    let query = |term: &str| {
        lib.page(Page {
            query: term.into(),
            ..Page::default()
        })
    };
    assert_eq!(query("RÉSUMÉ")?["documents"][0]["id"], 1);
    assert_eq!(query("i\u{307}te")?["documents"][0]["id"], 1);
    assert_eq!(query("wor")?["documents"][0]["id"], 1);
    command(
        &lib,
        json!({"op":"create","kind":"drawing","folder":"B","title":"World"}),
    )?;
    assert_eq!(hits("wor")?, [-1, 1]);
    let stamp = || db.one::<i64>("SELECT count(*) FROM document_grams_data", []);
    let count = stamp()?;
    command(&lib, json!({"op":"move","kind":"note","id":1,"folder":"B"}))?;
    assert_eq!(stamp()?, count);
    command(
        &lib,
        json!({"op":"save","kind":"note","id":1,"revision":1,"content":"literal \"word\" %_* + ending"}),
    )?;
    assert!(hits("rés")?.is_empty());
    assert_eq!(query("\"word\" %_*")?["documents"][0]["id"], 1);
    command(&lib, json!({"op":"trash","kind":"note","id":1}))?;
    assert_eq!(hits("wor")?, [-1]);
    command(&lib, json!({"op":"restore","id":1}))?;
    assert_eq!(hits("wor")?, [-1, 1]);
    Ok(())
}

#[tokio::test]
async fn nested_cursor_survives_front_insert_and_rejects_other_filters() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let lib = Library(repo.for_user(1)?);
    lib.0.create_folder("A")?;
    let b = command(&lib, json!({"op":"subfolder","name":"B","parent":"A"}))?;
    let name = b["folder"].as_str().unwrap();
    let db = repo.connect()?;
    db.execute("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<60)
        INSERT INTO notes(workspace_id,title,folder,content,updated_at) SELECT 1,'same',?,'example',10 FROM n",bind![name])?;
    let page = |args| lib.page(serde_json::from_value(args)?);
    for title in [false, true] {
        let home = page(json!({}))?;
        assert_eq!(
            page(json!({"collection":"All documents","cursor":home["cursor"]}))?["documents"][0]["id"],
            home["documents"][49]["id"].as_i64().unwrap() - 1
        );
        let first = page(json!({"folder":"A","title":title,"scoped":true,"query":"example"}))?;
        let cursor = &first["cursor"];
        assert!(cursor.is_string());
        assert_eq!(
            first["documents"][0]["pathIds"].as_array().unwrap().len(),
            2
        );
        let expected = first["documents"][49]["id"].as_i64().unwrap() - 1;
        if title {
            command(&lib, json!({"op":"trash","kind":"note","id":expected+1}))?;
        }
        lib.0.create(name, Some("same"), "example")?;
        let next = page(
            json!({"folder":"A","title":title,"scoped":true,"query":"example","cursor":cursor,"navigation":false}),
        )?;
        assert_eq!(next["documents"][0]["id"], expected);
        assert_eq!(next["folders"], json!([]));
        assert!(page(json!({"folder":"A","title":title,"query":"other","cursor":cursor})).is_err());
    }
    Ok(())
}

#[tokio::test]
async fn nested_page_profile() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let lib = Library(repo.for_user(1)?);
    lib.0.create_folder("A")?;
    let db = repo.connect()?;
    let size = std::env::var("MIMEPAD_TEST_ROWS")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(1000);
    db.execute("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<?1/10)
          INSERT INTO folders(workspace_id,name,parent,label) SELECT 1,'k'||i,(SELECT identity FROM folders WHERE name='A' AND workspace_id=1),'F'||i FROM n",bind![size])?;
    db.execute("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<?1)
          INSERT INTO notes(workspace_id,title,folder,content,updated_at)
          SELECT 1,'sample '||i,'k'||(1+i%(?1/10)),CASE WHEN i=1 THEN 'unique needle' ELSE 'example' END,i FROM n",bind![size])?;
    for (folder, query, count) in [
        (None, "", 50),
        (Some("A"), "", 50),
        (Some("k1"), "", 10),
        (None, "needle", 1),
        (None, "example", 50),
        (None, "absent", 0),
    ] {
        let start = std::time::Instant::now();
        let (page, statements) = crate::storage::count_queries(|| {
            lib.page(Page {
                navigation: Some(false),
                folder: folder.map(str::to_owned),
                query: query.to_owned(),
                ..Page::default()
            })
        });
        assert_eq!(page?["documents"].as_array().unwrap().len(), count);
        eprintln!("{folder:?} {query:?} {:?} {statements}", start.elapsed());
    }
    Ok(())
}

#[tokio::test]
async fn nested_cancelled_search_does_not_return_stale_results() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let lib = Library(repo.for_user(1)?);
    lib.0.create("A", Some("doc"), "short")?;
    let mut page = Page {
        query: "sh".into(),
        ..Page::default()
    };
    let guard = page.cancel_on_drop();
    drop(guard);
    assert!(lib.page(page).is_err());
    Ok(())
}
