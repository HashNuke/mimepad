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
    let a = Library(repo.for_user(1));
    let b = Library(repo.for_user(2));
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
