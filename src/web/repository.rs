use crate::notes::Repository;
use crate::storage::bind;
use anyhow::Result;
use laravel::db::{self, col, table};
#[laravel::model::model(table = "release_cache")]
struct ReleaseCache {
    pub id: i64,
    pub attempted: i64,
    pub tag: Option<String>,
}

impl Repository {
    pub(super) fn issue_session(
        tx: &crate::storage::Session,
        id: i64,
        encoded: &str,
        digest: &str,
    ) -> Result<bool> {
        let issued = tx.orm(async {
            let account = table("users")
                .filter(col("id").eq(id) & col("password_hash").eq(encoded))
                .select((db::expr(digest), "id", db::raw!("unixepoch()+86400")));
            table("browser_sessions")
                .insert_using(["hash", "user_id", "expires"], account)
                .await
        })?;

        Ok(issued == 1)
    }
    pub(super) fn session(&self, digest: &str) -> Result<Option<(i64, String, Option<String>)>> {
        Ok(crate::accounts::session_owner(&self.connect()?, digest)?)
    }
    pub(super) fn revoke_session(&self, digest: &str) -> Result<()> {
        crate::accounts::revoke_session(&self.connect()?, digest)?;
        Ok(())
    }
}

impl Repository {
    pub(super) fn claim_check(&self, now: i64) -> Result<bool> {
        Ok(self.connect()?.execute(
            "INSERT INTO release_cache(id, attempted) VALUES(1, ?1)
             ON CONFLICT(id) DO UPDATE SET attempted=excluded.attempted
             WHERE attempted <= ?1 - 86400",
            bind![now],
        )? == 1)
    }

    pub(super) fn store_release(&self, now: i64, tag: &str) -> Result<()> {
        self.connect()?.orm(async {
            ReleaseCache::query()
                .filter(ReleaseCache::id.eq(1_i64) & ReleaseCache::attempted.eq(now))
                .update()
                .tag(tag)
                .await
        })?;
        Ok(())
    }

    pub(super) fn latest_release(&self) -> Result<Option<String>> {
        Ok(self
            .connect()?
            .orm(async {
                ReleaseCache::query()
                    .filter(ReleaseCache::id.eq(1_i64))
                    .value(ReleaseCache::tag)
                    .await
            })?
            .flatten())
    }
}

impl Repository {
    pub(super) fn page_workspace(&self, slug: Option<&str>, kind: &str, id: i64) -> Result<i64> {
        let query = match (slug, kind) {
            (Some(slug), _) => table("workspaces")
                .select(["id"])
                .filter(col("slug").eq(slug)),
            (None, "notes" | "drawings") => {
                table(if kind == "notes" { "notes" } else { "drawings" })
                    .select(["workspace_id"])
                    .filter(col("id").eq(id))
            }
            _ => anyhow::bail!("missing page"),
        };
        Ok(self
            .connect()?
            .orm(async { query.first().await })?
            .ok_or(crate::storage::Error::Missing)?)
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
        Ok(self.connect()?.orm(async {
            let mut query = table("oauth_grants").filter(
                col("user_id").eq(user)
                    & col("connection_id").eq(id)
                    & col("resource").eq(endpoint),
            );
            if let Some(client) = client {
                query = query.filter(col("client").eq(client));
            }
            query.delete().await
        })? > 0)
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
        let clients = self.connect()?.all::<Client>(
            r#"SELECT g.connection_id,g.client,g.connected_at*1000 connected,g.access_mode,g.logo,
              (SELECT json_group_array(json_object(
                'personal',json(CASE WHEN w.personal_owner IS NULL THEN 'false' ELSE 'true' END),
                'name',CASE WHEN m.user_id IS NULL THEN '' WHEN w.personal_owner IS NULL THEN w.name || ' (' || w.slug || ')' ELSE w.name END,
                'folders',json(CASE WHEN m.user_id IS NULL THEN '[]' WHEN coalesce(s.all_folders,1) THEN '"all"'
                  ELSE (WITH RECURSIVE paths(id,parent,path) AS (
                          SELECT f.identity,f.parent,f.segment FROM grant_folders sf
                            JOIN grant_labels f USING(workspace_id,identity) WHERE sf.grant_id=g.id AND sf.workspace_id=w.id
                          UNION ALL SELECT p.id,f.parent,f.segment||' › '||p.path FROM paths p
                            JOIN grant_labels f ON f.workspace_id=w.id AND f.identity=p.parent)
                        SELECT json_group_array(path ORDER BY path) FROM paths WHERE parent IS NULL) END),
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
    let db = repo.connect()?;
    db.batch("INSERT INTO folders(workspace_id,name) VALUES(1,'shared');
       INSERT INTO folders(workspace_id,name,parent,label) SELECT workspace_id,'opaque',identity,'Sync' FROM folders WHERE name='shared';
       INSERT INTO oauth_grants(user_id,client,resource,redirect,challenge,code_hash,code_exp,access_mode,exchanged)
       VALUES(1,'client','resource','redirect','s256','hash',999,'selected',1),
          (1,'other','resource','redirect','s256','hash2',999,'all',1);
       INSERT INTO grant_workspaces VALUES(1,1,0);
       INSERT INTO grant_folders SELECT 1,workspace_id,identity FROM folders WHERE name='opaque';
       INSERT INTO oauth_tokens VALUES('test1',1,'access',unixepoch()+3600,0),('test2',2,'access',unixepoch()+3600,0);")?;
    let (result, count) = crate::storage::count_queries(|| repo.connections(1, "resource", None));
    let grants = result?;
    assert_eq!(grants.len(), 2);
    assert_eq!(grants[0]["spaces"][0]["folders"], "all");
    assert_eq!(
        grants[1]["spaces"][0]["folders"],
        serde_json::json!(["shared › Sync"])
    );
    assert_eq!(count, 1);
    Ok(())
}

#[tokio::test]
async fn release_cache_model_ignores_stale_writers() -> Result<()> {
    std::fs::create_dir_all("tmp")?;
    let dir = tempfile::tempdir_in("tmp")?;
    let repo = Repository::open(dir.path(), &url::Url::parse("https://example.com/mcp")?)
        .await?
        .0;
    assert!(repo.claim_check(100_000)?);
    assert!(repo.claim_check(200_000)?);
    repo.store_release(200_000, "v2.0.0")?;
    repo.store_release(100_000, "v1.0.0")?;
    let cache = repo
        .connect()?
        .orm(async { ReleaseCache::query().find(1_i64).await })?
        .unwrap();
    assert_eq!(cache.tag.as_deref(), Some("v2.0.0"));
    Ok(())
}
