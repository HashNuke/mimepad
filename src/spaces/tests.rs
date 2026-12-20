use super::*;
use crate::storage::bind;
use serde_json::json;

#[tokio::test]
async fn roles_links_and_personal_isolation() -> Result<()> {
    std::fs::create_dir_all("tmp")?;
    let dir = tempfile::tempdir_in("tmp")?;
    let repo = Repository::open(dir.path(), &url::Url::parse("https://notes.example/mcp")?)
        .await?
        .0;
    for name in ["alice", "bob"] {
        crate::password::insert(&repo.connect()?, name, "test")?;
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
        .execute("DELETE FROM invitations WHERE token=?", bind![&link])?;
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

#[tokio::test]
async fn invitation_expiry_races_and_concurrent_slug_claims() -> Result<()> {
    std::fs::create_dir_all("tmp")?;
    let dir = tempfile::tempdir_in("tmp")?;
    let repo = Repository::open(dir.path(), &url::Url::parse("https://notes.example/mcp")?)
        .await?
        .0;
    crate::password::insert(&repo.connect()?, "alice", "test")?;
    let owner = Spaces(&repo, 1);
    let id = owner.apply(
        1,
        Action::Create {
            value: "新".into()
        },
    )?["id"]
        .as_i64()
        .unwrap();
    let issue = || -> Result<String> {
        Ok(owner.apply(
            id,
            Action::Link {
                role: "admin".into(),
            },
        )?["token"]
            .as_str()
            .unwrap()
            .to_owned())
    };
    let token = issue()?;
    repo.connect()?
        .execute("INSERT OR REPLACE INTO invitations(token,workspace_id,sender,role,created) SELECT token,workspace_id,sender,role,unixepoch()-604800 FROM invitations", [])?;
    assert!(preview(&repo, &token).is_err());
    assert!(matches!(
        owner
            .apply(
                id,
                Action::Revoke {
                    value: "missing".into()
                }
            )
            .unwrap_err()
            .downcast_ref::<crate::storage::Error>(),
        Some(crate::storage::Error::Missing)
    ));
    let accept = |value| Spaces(&repo, 2).apply(0, Action::Accept { value });
    assert!(accept(token).is_err());
    assert!(
        serde_json::from_value::<Action>(json!({"kind":"accept","value":"x","role":"admin"}))
            .is_err()
    );
    let token = issue()?;
    std::thread::scope(|s| {
        let first = s.spawn(|| accept(token.clone()));
        let second = s.spawn(|| {
            owner.apply(
                id,
                Action::Revoke {
                    value: token.clone(),
                },
            )
        });
        assert!(matches!(
            race_error([first.join().unwrap(), second.join().unwrap()]),
            crate::storage::Error::Missing
        ));
    });
    if Spaces(&repo, 2).details(id).is_err() {
        accept(issue()?)?;
    }
    std::thread::scope(|s| {
        let first = s.spawn(|| owner.apply(id, Action::Leave));
        let second = s.spawn(|| Spaces(&repo, 2).apply(id, Action::Leave));
        assert_eq!(
            race_error([first.join().unwrap(), second.join().unwrap()]).to_string(),
            "last admin"
        );
    });
    let claim = |user, slug: &str| {
        Spaces(&repo, user).apply(
            user,
            Action::General {
                name: "Personal".into(),
                slug: slug.into(),
            },
        )
    };
    std::thread::scope(|s| {
        let first = s.spawn(|| claim(1, "Team"));
        let second = s.spawn(|| claim(2, "team"));
        assert_eq!(
            race_error([first.join().unwrap(), second.join().unwrap()]).to_string(),
            "UNIQUE constraint failed: workspaces.slug"
        );
    });
    assert!(claim(1, "personal-2").is_err());
    Ok(())
}

fn race_error(outcomes: [Result<Value>; 2]) -> crate::storage::Error {
    assert_eq!(outcomes.iter().filter(|x| x.is_ok()).count(), 1);
    outcomes
        .into_iter()
        .find_map(Result::err)
        .unwrap()
        .downcast::<crate::storage::Error>()
        .unwrap()
}

#[tokio::test]
async fn workspace_invitations_load_in_one_batch() -> Result<()> {
    use super::repository::Workspace;
    std::fs::create_dir_all("tmp")?;
    let dir = tempfile::tempdir_in("tmp")?;
    let repo = Repository::open(dir.path(), &url::Url::parse("https://notes.example/mcp")?)
        .await?
        .0;
    let db = repo.connect()?;
    let tx = db.write()?;
    for name in ["one", "two"] {
        let id = Store(&tx, 1, 0).create(name, name)?;
        let store = Store(&tx, 1, id);
        assert!(invite(&store, Some("bad/name"), "editor").is_err());
        let link = invite(&store, None, "editor")?;
        let named = invite(&store, Some("future"), "viewer")?;
        let details = store.details(true)?;
        let pending = &details["pending"];
        assert_eq!(
            pending[0],
            json!({"id":named,"role":"viewer","username":"future"})
        );
        assert_eq!(pending[1]["id"], link);
        assert!(pending[1]["createdAt"].is_i64());
    }
    let (spaces, queries) = crate::storage::count_queries(|| {
        tx.orm(async {
            Workspace::query()
                .filter(Workspace::personal_owner.is_null())
                .with(Workspace::invitations)
                .get()
                .await
        })
    });
    let spaces = spaces?;
    assert_eq!(spaces.len(), 2);
    for space in spaces {
        assert_eq!(space.invitations.len(), 2);
        assert_eq!(space.invitations[0].workspace_id, space.id);
    }
    assert_eq!(queries, 2);
    Ok(())
}
