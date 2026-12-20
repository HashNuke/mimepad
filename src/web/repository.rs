use crate::notes::Repository;
use crate::storage::bind;
use anyhow::Result;

impl Repository {
    pub(super) fn issue_session(&self, id: i64, encoded: &str, digest: &str) -> Result<bool> {
        let db = self.database()?;
        let tx = db.transaction()?;
        tx.execute(
            "DELETE FROM browser_sessions WHERE expires<=unixepoch()",
            [],
        )?;
        let issued = tx.execute(
            "INSERT INTO browser_sessions(hash,user_id,expires)
 SELECT ?,id,unixepoch()+86400 FROM users WHERE id=? AND password_hash=?",
            bind![digest, id, encoded],
        )?;
        tx.commit()?;
        Ok(issued == 1)
    }
    pub(super) fn session(&self, digest: &str) -> Result<Option<(i64, String, Option<String>)>> {
        Ok(self.database()?.optional("SELECT users.id,username,time_zone FROM browser_sessions JOIN users ON user_id=users.id WHERE hash=? AND expires>unixepoch()",bind![digest])?)
    }
    pub(super) fn revoke_session(&self, digest: &str) -> Result<()> {
        self.database()?
            .execute("DELETE FROM browser_sessions WHERE hash=?", bind![digest])?;
        Ok(())
    }
}

impl Repository {
    pub(super) fn claim_check(&self, now: i64) -> Result<bool> {
        Ok(self.database()?.execute(
            "INSERT INTO release_cache(id, attempted) VALUES(1, ?1)
             ON CONFLICT(id) DO UPDATE SET attempted=excluded.attempted
             WHERE attempted <= ?1 - 86400",
            bind![now],
        )? == 1)
    }

    pub(super) fn store_release(&self, now: i64, tag: &str) -> Result<()> {
        self.database()?.execute(
            "UPDATE release_cache SET tag=? WHERE attempted=?",
            bind![tag, now],
        )?;
        Ok(())
    }

    pub(super) fn latest_release(&self) -> Result<Option<String>> {
        Ok(self
            .database()?
            .optional("SELECT tag FROM release_cache WHERE id=1", [])?
            .flatten())
    }
}

impl Repository {
    pub(super) fn page_workspace(&self, slug: Option<&str>, kind: &str, id: i64) -> Result<i64> {
        let sql = match (slug, kind) {
            (Some(_), _) => "SELECT id FROM workspaces WHERE slug=?1",
            (None, "notes") => "SELECT workspace_id FROM notes WHERE id=?2",
            (None, "drawings") => "SELECT workspace_id FROM drawings WHERE id=?2",
            _ => anyhow::bail!("missing page"),
        };
        let db = self.database()?;
        Ok(if let Some(slug) = slug {
            db.one(sql, bind![slug])?
        } else {
            db.one(sql, bind![slug, id])?
        })
    }
}

impl Repository {
    pub(super) fn delete_connection(
        &self,
        user: i64,
        id: &str,
        endpoint: &str,
        client: Option<&str>,
    ) -> Result<bool> {
        Ok(self.database()?.exists(
            "DELETE FROM oauth_grants WHERE user_id=?1 AND connection_id=?2 AND resource=?3 AND (?4 IS NULL OR client=?4) RETURNING id",
            bind![user, id,endpoint,client],
        )?)
    }
    pub(super) fn connections(
        &self,
        user: i64,
        endpoint: &str,
        client: Option<&str>,
    ) -> Result<Vec<serde_json::Value>> {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        use serde_json::{Value, json};
        // A single snapshot for every grant, including inaccessible selections.
        // Aggregate folders before decoding to avoid repeating the logo per folder.
        #[derive(laravel::db::FromRow)]
        struct Client {
            connection_id: String,
            client: String,
            connected: Option<i64>,
            access_mode: String,
            logo: Option<Vec<u8>>,
            spaces: String,
        }
        let clients = self.database()?.all::<Client>(
            r#"SELECT g.connection_id,g.client,g.connected_at*1000 connected,g.access_mode,g.logo,
              (SELECT json_group_array(json_object(
                'personal',json(CASE WHEN w.personal_owner IS NULL THEN 'false' ELSE 'true' END),
                'name',CASE WHEN m.user_id IS NULL THEN '' WHEN w.personal_owner IS NULL THEN w.name || ' (' || w.slug || ')' ELSE w.name END,
                'folders',json(CASE WHEN m.user_id IS NULL THEN '[]' WHEN coalesce(s.all_folders,1) THEN '"all"'
                  ELSE (SELECT json_group_array(f.name ORDER BY f.name) FROM grant_folders sf
                        JOIN folders f USING(workspace_id,identity) WHERE sf.grant_id=g.id AND sf.workspace_id=w.id) END),
                'unavailable',json(CASE WHEN m.user_id IS NULL THEN 'true' ELSE 'false' END)
              ) ORDER BY w.personal_owner IS NULL,w.name,w.id)
              FROM workspaces w LEFT JOIN grant_workspaces s ON s.workspace_id=w.id AND s.grant_id=g.id
              LEFT JOIN memberships m ON m.workspace_id=w.id AND m.user_id=g.user_id
              WHERE (g.access_mode='all' AND m.user_id IS NOT NULL) OR (g.access_mode='personal' AND w.personal_owner=g.user_id)
                OR (g.access_mode='selected' AND s.workspace_id IS NOT NULL)) spaces
            FROM oauth_grants g WHERE g.user_id=?1 AND g.resource=?2 AND (?3 IS NULL OR g.client=?3)
              AND g.exchanged=1 AND instr(' '||g.scope||' ',' notes ')>0
              AND EXISTS(SELECT 1 FROM oauth_tokens WHERE grant_id=g.id AND used=0 AND expires>unixepoch())
            ORDER BY g.connected_at DESC,g.id DESC"#,
            bind![user, endpoint, client])?;
        let mut result = Vec::with_capacity(clients.len());
        for grant in clients {
            let client = grant.client;
            let spaces: Value = serde_json::from_str(&grant.spaces)?;
            let name = url::Url::parse(&client)
                .ok()
                .and_then(|u| u.host_str().map(str::to_owned))
                .unwrap_or_else(|| client.clone());
            result.push(
                json!({"id":grant.connection_id,"clientId":client,"name":name,
                "connected":grant.connected,"future":grant.access_mode=="all","spaces":spaces,
                "logo":grant.logo.map(|b|format!("data:image/png;base64,{}",STANDARD.encode(b)))}),
            );
        }
        Ok(result)
    }
}

#[tokio::test]
async fn connected_clients_load_in_one_query() -> Result<()> {
    std::fs::create_dir_all("tmp")?;
    let dir = tempfile::tempdir_in("tmp")?;
    let (repo, _) =
        Repository::open(dir.path(), &url::Url::parse("https://example.com/mcp")?).await?;
    let db = repo.database()?;
    db.batch("INSERT INTO folders(workspace_id,name) VALUES(1,'shared');
       INSERT INTO oauth_grants(user_id,client,resource,redirect,challenge,code_hash,code_exp,access_mode,exchanged)
       VALUES(1,'client','resource','redirect','s256','hash',999,'selected',1),
          (1,'other','resource','redirect','s256','hash2',999,'all',1);
       INSERT INTO grant_workspaces VALUES(1,1,0);
       INSERT INTO grant_folders SELECT 1,workspace_id,identity FROM folders WHERE name='shared';
       INSERT INTO oauth_tokens VALUES('test1',1,'access',unixepoch()+3600,0),('test2',2,'access',unixepoch()+3600,0);")?;
    let (result, count) = crate::storage::count_queries(|| repo.connections(1, "resource", None));
    let grants = result?;
    assert_eq!(grants.len(), 2);
    assert_eq!(grants[0]["spaces"][0]["folders"], "all");
    assert_eq!(
        grants[1]["spaces"][0]["folders"],
        serde_json::json!(["shared"])
    );
    assert_eq!(count, 1);
    Ok(())
}
