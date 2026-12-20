use crate::notes::Repository;
use anyhow::Result;
use rusqlite::{OptionalExtension, params};

impl Repository {
    pub(super) fn credentials(&self, name: &str) -> Result<Option<(i64, String, bool)>> {
        Ok(self
            .connect()?
            .query_row(
                "SELECT id,password_hash,username=?1 AS known FROM users
                 WHERE password_hash IS NOT NULL AND (username=?1 OR id=1)
                 ORDER BY known DESC,id LIMIT 1",
                [name],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?)
    }
    pub(super) fn issue_session(&self, id: i64, encoded: &str, digest: &str) -> Result<bool> {
        let mut db = self.connect()?;
        let tx = db.transaction()?;
        tx.execute(
            "DELETE FROM browser_sessions WHERE expires<=unixepoch()",
            [],
        )?;
        let issued = tx.execute(
            "INSERT INTO browser_sessions(hash,user_id,expires)
 SELECT ?,id,unixepoch()+86400 FROM users WHERE id=? AND password_hash=?",
            params![digest, id, encoded],
        )?;
        tx.commit()?;
        Ok(issued == 1)
    }
    pub(super) fn session(&self, digest: &str) -> Result<Option<(i64, String, Option<String>)>> {
        Ok(self.connect()?.query_row("SELECT users.id,username,time_zone FROM browser_sessions JOIN users ON user_id=users.id WHERE hash=? AND expires>unixepoch()",[digest],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?)
    }
    pub(super) fn revoke_session(&self, digest: &str) -> Result<()> {
        self.connect()?
            .execute("DELETE FROM browser_sessions WHERE hash=?", [digest])?;
        Ok(())
    }
}

impl Repository {
    pub(super) fn claim_check(&self, now: i64) -> Result<bool> {
        Ok(self.connect()?.execute(
            "INSERT INTO release_cache(id, attempted) VALUES(1, ?1)
             ON CONFLICT(id) DO UPDATE SET attempted=excluded.attempted
             WHERE attempted <= ?1 - 86400",
            [now],
        )? == 1)
    }

    pub(super) fn store_release(&self, now: i64, tag: &str) -> Result<()> {
        self.connect()?.execute(
            "UPDATE release_cache SET tag=? WHERE attempted=?",
            params![tag, now],
        )?;
        Ok(())
    }

    pub(super) fn latest_release(&self) -> Result<Option<String>> {
        Ok(self
            .connect()?
            .query_row("SELECT tag FROM release_cache WHERE id=1", [], |row| {
                row.get(0)
            })
            .optional()?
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
        let db = self.connect()?;
        Ok(if let Some(slug) = slug {
            db.query_row(sql, [slug], |r| r.get(0))?
        } else {
            db.query_row(sql, params![slug, id], |r| r.get(0))?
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
        Ok(self.connect()?.execute(
            "DELETE FROM oauth_grants WHERE user_id=?1 AND connection_id=?2 AND resource=?3 AND (?4 IS NULL OR client=?4)",
            params![user, id,endpoint,client],
        )? == 1)
    }
    pub(super) fn connections(
        &self,
        user: i64,
        endpoint: &str,
        client: Option<&str>,
    ) -> Result<Vec<serde_json::Value>> {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        use serde_json::{Value, json};
        let mut db = self.connect()?;
        let tx = db.transaction()?;
        let mut grants=tx.prepare("SELECT id,connection_id,client,connected_at*1000,access_mode,logo FROM oauth_grants g
          WHERE user_id=?1 AND resource=?2 AND (?3 IS NULL OR client=?3) AND exchanged=1 AND instr(' '||scope||' ',' notes ')>0
          AND EXISTS(SELECT 1 FROM oauth_tokens WHERE grant_id=g.id AND used=0 AND expires>unixepoch())
          ORDER BY connected_at DESC,id DESC")?;
        let mut rows = grants.query(params![user, endpoint, client])?;
        let mut result = vec![];
        while let Some(row) = rows.next()? {
            let grant: i64 = row.get(0)?;
            let client: String = row.get(2)?;
            let mode: String = row.get(4)?;
            let mut spaces = vec![];
            let mut workspaces=tx.prepare("SELECT w.id,CASE WHEN w.personal_owner IS NULL THEN w.name || ' (' || w.slug || ')' ELSE w.name END,w.personal_owner IS NOT NULL,coalesce(s.all_folders,1),m.user_id IS NULL
              FROM workspaces w LEFT JOIN grant_workspaces s ON s.workspace_id=w.id AND s.grant_id=?1
              LEFT JOIN memberships m ON m.workspace_id=w.id AND m.user_id=?2
              WHERE (?3='all' AND m.user_id IS NOT NULL) OR (?3='personal' AND w.personal_owner=?2) OR (?3='selected' AND s.workspace_id IS NOT NULL)
              ORDER BY w.personal_owner IS NULL,w.name,w.id")?;
            let mut ws = workspaces.query(params![grant, user, mode])?;
            while let Some(w) = ws.next()? {
                let id: i64 = w.get(0)?;
                let unavailable = w.get::<_, bool>(4)?;
                let folders = if unavailable {
                    json!([])
                } else if w.get::<_, bool>(3)? {
                    json!("all")
                } else {
                    let mut q=tx.prepare("SELECT f.name FROM grant_folders s JOIN folders f USING(workspace_id,identity)
                       WHERE s.grant_id=? AND s.workspace_id=? ORDER BY f.name")?;
                    Value::from(
                        q.query_map([grant, id], |r| r.get::<_, String>(0))?
                            .collect::<rusqlite::Result<Vec<_>>>()?,
                    )
                };
                spaces.push(json!({"personal":w.get::<_,bool>(2)?,"name":if unavailable{String::new()}else{w.get(1)?},"folders":folders,"unavailable":unavailable}));
            }
            let name = url::Url::parse(&client)
                .ok()
                .and_then(|u| u.host_str().map(str::to_owned))
                .unwrap_or_else(|| client.clone());
            result.push(json!({"id":row.get::<_,String>(1)?,"clientId":client,"name":name,
                "connected":row.get::<_,Option<i64>>(3)?,"future":mode=="all","spaces":spaces,
                "logo":row.get::<_,Option<Vec<u8>>>(5)?.map(|b|format!("data:image/png;base64,{}",STANDARD.encode(b)))}));
        }
        Ok(result)
    }
}
