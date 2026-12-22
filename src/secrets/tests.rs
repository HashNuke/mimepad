use super::*;
use crate::{notes::Repository, storage::bind};
use serde_json::json;

async fn fixture() -> Result<(tempfile::TempDir, Repository)> {
    std::fs::create_dir_all("tmp")?;
    let dir = tempfile::tempdir_in("tmp")?;
    let repo = Repository::open(dir.path(), &"https://example.com/mcp".parse()?)
        .await?
        .0;
    let db = repo.connect()?;
    crate::password::insert(&db, "alice", "test")?;
    db.execute(
        "INSERT INTO browser_sessions(hash,user_id,expires) VALUES('session',1,unixepoch()+600)",
        [],
    )?;
    Ok((dir, repo))
}
const F: &str = "11111111-1111-4111-8111-111111111111";
const D: &str = "22222222-2222-4222-8222-222222222222";
const I: &str = "33333333-3333-4333-8333-333333333333";
fn call(repo: &Repository, data: Value) -> Result<Value> {
    execute(
        &repo.for_user(1)?,
        "session",
        serde_json::from_value(data)?,
        false,
    )
}
fn folder() -> Value {
    json!({"op":"createFolder","folder":F,"salt":STANDARD.encode([1;16]),"wrapped":STANDARD.encode([2;92]),"name":"Field journal"})
}
fn save(kind: &str) -> Value {
    json!({"op":"save","folder":F,"uid":D,"kind":kind,"title":"Public heading","revision":0,"payload":STANDARD.encode([6;64]),"files":[],"uploads":[]})
}
#[tokio::test]
async fn secret_files_isolation_and_revisions() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    call(&repo, folder())?;
    let mut q = save("drawing");
    q["files"] = json!([I]);
    assert!(call(&repo, q.clone()).is_err());
    q["uploads"] = json!([{"id":I,"payload":STANDARD.encode([4;72])}]);
    let doc = call(&repo, q.clone())?;
    assert_eq!(doc["revision"], 1);
    let read = json!({"op":"read","folder":F,"uid":D});
    let list = call(&repo, json!({"op":"page","folder":F}))?;
    assert_eq!(list["documents"][0]["title"], "Public heading");
    assert!(list["documents"][0].get("payload").is_none());
    assert!(!list.to_string().contains(&STANDARD.encode([4; 72])));
    assert!(
        execute(
            &repo.workspace(2, 1),
            "session",
            serde_json::from_value(read.clone())?,
            false
        )
        .is_err()
    );
    assert!(
        execute(
            &repo.workspace(1, 2),
            "session",
            serde_json::from_value(read.clone())?,
            false
        )
        .is_err()
    );
    assert!(call(&repo, json!({"op":"read","folder":I,"uid":D})).is_err());
    q["revision"] = json!(1);
    q["uploads"] = json!([]);
    assert_eq!(call(&repo, q.clone())?["revision"], 2);
    assert!(call(&repo, q).unwrap_err().is::<crate::library::Conflict>());
    assert_eq!(
        call(&repo, read.clone())?["files"][0]["payload"],
        STANDARD.encode([4; 72])
    );
    assert!(
        crate::library::Library(repo.for_user(1)?)
            .read("drawings", doc["id"].as_i64().unwrap())
            .is_err()
    );
    call(&repo, json!({"op":"trash","folder":F,"uid":D,"revision":2}))?;
    assert!(call(&repo, read.clone()).is_err());
    let epoch = call(&repo, json!({"op":"page","folder":F,"trash":true}))?["generation"].clone();
    call(
        &repo,
        json!({"op":"restore","folder":F,"uid":D,"generation":epoch}),
    )?;
    call(&repo, json!({"op":"trash","folder":F,"uid":D,"revision":2}))?;
    assert!(
        call(
            &repo,
            json!({"op":"purge","folder":F,"uid":D,"generation":epoch})
        )
        .is_err()
    );
    let epoch = call(&repo, json!({"op":"page","folder":F,"trash":true}))?["generation"].clone();
    call(
        &repo,
        json!({"op":"restore","folder":F,"uid":D,"generation":epoch}),
    )?;
    assert_eq!(call(&repo, read)?["files"][0]["id"], I);
    let db = repo.connect()?;
    assert_eq!(db.one::<i64>("SELECT count(*) FROM document_index", [])?, 0);
    assert_eq!(db.one::<i64>("SELECT count(*) FROM attachments", [])?, 0);
    db.execute(
        "UPDATE secret_documents SET deleted=0 WHERE uid=?",
        bind![D],
    )?;
    crate::secrets::expire(&db)?;
    assert_eq!(db.one::<i64>("SELECT count(*) FROM secret_files", [])?, 0);
    Ok(())
}
#[tokio::test]
async fn secret_pagination_and_removal() -> Result<()> {
    let (dir, repo) = fixture().await?;
    call(&repo, folder())?;
    for i in 0..51 {
        let mut q = save(if i % 2 == 0 { "note" } else { "drawing" });
        q["uid"] = json!(format!("00000000-0000-4000-8000-{i:012}"));
        call(&repo, q)?;
    }
    let repo = Repository::open(dir.path(), &"https://example.com/mcp".parse()?)
        .await?
        .0;
    let first = call(&repo, json!({"op":"page","folder":F}))?;
    assert_eq!(first["documents"].as_array().unwrap().len(), 50);
    let last = call(
        &repo,
        json!({"op":"page","folder":F,"cursor":first["cursor"]}),
    )?;
    assert_eq!(last["documents"].as_array().unwrap().len(), 1);
    assert!(last["cursor"].is_null());
    let scan = call(&repo, json!({"op":"page","folder":F,"scan":true}))?;
    assert_eq!(scan["total"], 51);
    assert!(scan["documents"][0]["payload"].is_string());
    assert!(scan["documents"][1]["payload"].is_null());
    let verify = json!({"op":"verify","folder":F,"password":"test"});
    assert!(call(&repo, verify.clone()).is_err());
    let token = execute(
        &repo.for_user(1)?,
        "session",
        serde_json::from_value(verify)?,
        true,
    )?;
    let mut remove =
        json!({"op":"remove","folder":F,"token":token["token"],"confirmation":"wrong"});
    assert!(call(&repo, remove.clone()).is_err());
    remove["confirmation"] = json!("Field journal");
    repo.connect()?.execute(
        "INSERT INTO browser_sessions(hash,user_id,expires) VALUES('other',1,unixepoch()+600)",
        [],
    )?;
    assert!(
        execute(
            &repo.for_user(1)?,
            "other",
            serde_json::from_value(remove.clone())?,
            false
        )
        .is_err()
    );
    call(&repo, remove.clone())?;
    assert!(call(&repo, remove).is_err());
    assert_eq!(
        repo.connect()?
            .one::<i64>("SELECT count(*) FROM secret_documents", [])?,
        0
    );
    repo.connect()?
        .execute("UPDATE browser_sessions SET expires=0", [])?;
    assert!(call(&repo, json!({"op":"folders"})).is_err());
    Ok(())
}
#[tokio::test]
async fn secret_retry_with_removed_image() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    call(&repo, folder())?;
    let mut q = save("drawing");
    q["revision"] = json!(1);
    assert!(call(&repo, q.clone()).unwrap_err().is::<Denied>());
    q["revision"] = json!(0);
    q["files"] = json!([I]);
    q["uploads"] = json!([{"id":I,"payload":STANDARD.encode([4;72])}]);
    call(&repo, q.clone())?;
    let mut other = save("drawing");
    other["revision"] = json!(1);
    call(&repo, other)?;
    q["revision"] = json!(1);
    assert!(
        call(&repo, q.clone())
            .unwrap_err()
            .is::<crate::library::Conflict>()
    );
    q["revision"] = json!(2);
    assert_eq!(call(&repo, q)?["revision"], 3);
    Ok(())
}
#[tokio::test]
async fn secret_ids_stay_out_of_ordinary_tools() -> Result<()> {
    let (_dir, repo) = fixture().await?;
    let book = repo.for_user(1)?;
    call(&repo, folder())?;
    let private = call(&repo, save("note"))?;
    let id = private["id"].as_i64().unwrap();
    assert!(book.read(id, 1, 100).is_err());
    assert!(book.folders("").unwrap().is_empty());
    let public = book.create("Visible", Some("Ordinary"), "Test")?;
    assert!(public["note_id"].as_i64().unwrap() > id);
    assert!(book.read(id, 1, 100).is_err());
    assert_eq!(book.folders("")?, vec!["Visible"]);
    Ok(())
}
