use super::*;
use serde_json::json;

#[tokio::test]
async fn roles_links_and_personal_isolation() -> Result<()> {
    std::fs::create_dir_all("tmp")?;
    let dir = tempfile::tempdir_in("tmp")?;
    let repo = Repository::open(dir.path(), &url::Url::parse("https://notes.example/mcp")?)
        .await?
        .0;
    for name in ["alice", "bob"] {
        crate::password::save(&repo, name, "test", true)?;
    }
    let run = |actor, workspace, request| {
        Spaces(&repo, actor).apply(workspace, serde_json::from_value(request)?)
    };
    let link = json!({"kind":"link","role":"editor"});
    assert!(run(1, 1, link.clone()).is_err());
    let create = json!({"kind":"create","value":"  Design Team  "});
    let id = run(2, 2, create.clone())?["id"].as_i64().unwrap();
    assert_eq!(run(3, 3, create)?["slug"], "design-team-2");
    assert!(run(1, id, link.clone()).is_err());
    assert!(run(2, id, json!({"kind":"leave"})).is_err());
    let invite = run(
        2,
        id,
        json!({"kind":"invite","value":"bob","role":"viewer"}),
    )?;
    let accept = json!({"kind":"accept","value":invite["token"]});
    assert!(run(1, 0, accept.clone()).is_err());
    assert!(Spaces(&repo, 3).details(id).is_err());
    run(3, 0, accept.clone())?;
    assert!(run(3, 0, accept).is_err());
    assert!(run(3, id, link.clone()).is_err());
    let token = run(2, id, link.clone())?;
    run(2, id, json!({"kind":"role","value":"bob","role":"admin"}))?;
    run(
        3,
        id,
        json!({"kind":"role","value":"alice","role":"viewer"}),
    )?;
    assert!(run(1, 0, json!({"kind":"accept","value":token["token"]})).is_err());
    assert!(run(2, id, link).is_err());
    assert_eq!(repo.for_user(2)?.workspace_id, 2);
    Ok(())
}

#[tokio::test]
async fn registration_requires_a_live_link_and_acceptance_is_atomic() -> Result<()> {
    std::fs::create_dir_all("tmp")?;
    let dir = tempfile::tempdir_in("tmp")?;
    let repo = Repository::open(dir.path(), &url::Url::parse("https://notes.example/mcp")?)
        .await?
        .0;
    let owner = Spaces(&repo, 1);
    let id = owner.apply(
        1,
        Action::Create {
            value: "新".into()
        },
    )?["id"]
        .as_i64()
        .unwrap();
    let token = owner.apply(
        id,
        Action::Invite {
            value: "alice".into(),
            role: "editor".into(),
        },
    )?["token"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(register(&repo, &token, "bob", "hash").is_err());
    register(&repo, &token, "alice", "hash")?;
    assert!(Spaces(&repo, 2).details(id).is_err());
    assert_eq!(
        Spaces(&repo, 2).list()?["spaces"].as_array().unwrap().len(),
        1
    );
    assert!(register(&repo, &token, "alice", "hash").is_err());
    let accept = || {
        Spaces(&repo, 2)
            .apply(
                0,
                Action::Accept {
                    value: token.clone(),
                },
            )
            .is_ok()
    };
    std::thread::scope(|s| {
        let first = s.spawn(accept);
        let second = s.spawn(accept);
        assert_ne!(first.join().unwrap(), second.join().unwrap());
    });
    let link = owner.apply(
        id,
        Action::Link {
            role: "viewer".into(),
        },
    )?["token"]
        .as_str()
        .unwrap()
        .to_string();
    repo.connect()?
        .execute("DELETE FROM invitations WHERE token=?", [&link])?;
    assert!(register(&repo, &link, "other", "hash").is_err());
    assert!(
        owner
            .apply(
                id,
                Action::General {
                    name: "New".into(),
                    slug: "Personal".into()
                }
            )
            .is_err()
    );
    assert_eq!(owner.list()?["spaces"][1]["slug"], "workspace");
    Ok(())
}

#[tokio::test]
async fn registration_claims_only_one_account_per_link() -> Result<()> {
    std::fs::create_dir_all("tmp")?;
    let dir = tempfile::tempdir_in("tmp")?;
    let repo = Repository::open(dir.path(), &url::Url::parse("https://notes.example/mcp")?)
        .await?
        .0;
    let owner = Spaces(&repo, 1);
    let id = owner.apply(
        1,
        Action::Create {
            value: "Team".into(),
        },
    )?["id"]
        .as_i64()
        .unwrap();
    let value = owner.apply(
        id,
        Action::Link {
            role: "viewer".into(),
        },
    )?;
    let token = value["token"].as_str().unwrap();
    register(&repo, token, "alice", "hash")?;
    assert!(register(&repo, token, "bob", "hash").is_err());
    assert!(preview(&repo, token)?.get("existing").is_none());
    assert!(
        owner
            .apply(
                id,
                Action::Invite {
                    value: "alice".into(),
                    role: "admin".into()
                }
            )
            .is_err()
    );
    assert!(Spaces(&repo, 2).details(id).is_err());
    Spaces(&repo, 2).apply(
        0,
        Action::Accept {
            value: token.into(),
        },
    )?;
    Ok(())
}
