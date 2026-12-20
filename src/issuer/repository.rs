use super::{Grant, Request, Session};
use crate::storage::{Result, bind};
use laravel::{
    db::{self, Values, col, table},
    model::{HasMany, model},
};

#[model(table = "oauth_grants")]
struct Authorization {
    pub id: i64,
    pub exchanged: bool,
    pub scope: String,
    pub code_exp: i64,
    #[has_many(foreign_key = "grant_id")]
    pub tokens: HasMany<Token>,
}

#[model(table = "oauth_tokens")]
struct Token {
    #[key]
    #[serde(skip)]
    pub hash: String,
    pub grant_id: i64,
    pub used: bool,
    pub expires: i64,
    pub kind: String,
}

pub(super) fn expire_grants(tx: &Session) -> Result<()> {
    tx.orm(async {
        Authorization::query()
            .filter(db::raw!("code_exp <= unixepoch()"))
            .doesnt_have_where(Authorization::tokens, db::raw!("expires > unixepoch()"))
            .delete()
            .await
    })?;
    Ok(())
}

pub(super) fn issue(
    tx: &Session,
    user: i64,
    q: &Request,
    digest: &str,
    mode: &str,
    logo: Option<Vec<u8>>,
) -> Result<i64> {
    tx.orm(async {
        table("oauth_grants")
            .insert_get_id(
                Values::new()
                    .set("user_id", user)
                    .set("client", &q.client_id)
                    .set("resource", &q.resource)
                    .set("redirect", &q.redirect_uri)
                    .set("challenge", &q.code_challenge)
                    .set("code_hash", digest)
                    .set("scope", "notes")
                    .set("code_exp", db::raw!("unixepoch()+300"))
                    .set("access_mode", mode)
                    .set("logo", logo),
                "id",
            )
            .await
    })
}

pub(super) fn grant_workspace(tx: &Session, grant: i64, workspace: i64, all: bool) -> Result<()> {
    tx.orm(async {
        table("grant_workspaces")
            .insert(
                Values::new()
                    .set("grant_id", grant)
                    .set("workspace_id", workspace)
                    .set("all_folders", all),
            )
            .await
    })?;
    Ok(())
}
pub(super) fn grant_folders(tx: &Session, grant: i64, workspace: i64, ids: &[&str]) -> Result<()> {
    for batch in ids.chunks(250) {
        let values = batch
            .iter()
            .map(|id| {
                Values::new()
                    .set("grant_id", grant)
                    .set("workspace_id", workspace)
                    .set("identity", *id)
            })
            .collect::<Vec<_>>();
        tx.orm(async { table("grant_folders").insert(values).await })?;
    }
    Ok(())
}

fn live_token(digest: &str, kind: &str, resource: &str) -> db::Builder {
    table("oauth_tokens")
        .join("oauth_grants", col("grant_id").eq(col("id")))
        .filter(col("hash").eq(digest) & col("kind").eq(kind) & col("resource").eq(resource))
        .filter(db::raw!("expires > unixepoch()"))
}

pub(super) async fn accepts(
    digest: &str,
    resource: &str,
    client: Option<&str>,
) -> laravel::Result<Option<Grant>> {
    let mut query = live_token(digest, "access", resource);
    if let Some(client) = client {
        query = query.filter(col("client").eq(client));
    }
    query
        .select(["scope", "user_id", "connection_id"])
        .first()
        .await
}

pub(super) fn code(
    tx: &Session,
    digest: &str,
    client: &str,
    resource: &str,
    redirect: &str,
    challenge: &str,
) -> Result<Option<(i64, bool, String)>> {
    tx.orm(async {
        table("oauth_grants")
            .select(["id", "exchanged", "scope"])
            .filter(
                col("code_hash").eq(digest)
                    & col("client").eq(client)
                    & col("resource").eq(resource)
                    & col("redirect").eq(redirect)
                    & col("challenge").eq(challenge),
            )
            .filter(db::raw!("code_exp > unixepoch()"))
            .first()
            .await
    })
}
pub(super) fn refresh(
    tx: &Session,
    digest: &str,
    client: &str,
    resource: &str,
) -> Result<Option<(i64, bool, String)>> {
    tx.orm(async {
        live_token(digest, "refresh", resource)
            .filter(col("client").eq(client))
            .select(["grant_id", "used", "scope"])
            .first()
            .await
    })
}
pub(super) fn revoke_grant(tx: &Session, id: i64) -> Result<()> {
    tx.orm(async {
        Authorization::query()
            .filter(Authorization::id.eq(id))
            .delete()
            .await
    })?;
    Ok(())
}
pub(super) fn revoke_token(tx: &Session, client: &str, resource: &str, digest: &str) -> Result<()> {
    tx.orm(async {
        table("oauth_grants")
            .filter(
                col("client").eq(client)
                    & col("resource").eq(resource)
                    & col("id").is_in(
                        Token::query()
                            .filter(Token::hash.eq(digest))
                            .select_column(Token::grant_id),
                    ),
            )
            .delete()
            .await
    })?;
    Ok(())
}
pub(super) fn consume_code(tx: &Session, id: i64) -> Result<()> {
    tx.orm(async {
        Authorization::query()
            .filter(Authorization::id.eq(id))
            .update()
            .exchanged(true)
            .await
    })?;
    Ok(())
}
pub(super) fn consume_refresh(tx: &Session, digest: &str) -> Result<()> {
    tx.orm(async {
        Token::query()
            .filter(Token::hash.eq(digest))
            .update()
            .used(true)
            .await
    })?;
    Ok(())
}
pub(super) fn rotate(tx: &Session, grant: i64, tokens: [(String, &str, i64); 2]) -> Result<()> {
    tx.orm(async {
        Token::query()
            .filter(Token::grant_id.eq(grant))
            .filter(db::raw!("expires <= unixepoch()"))
            .delete()
            .await?;
        let rows = tokens.map(|(hash, kind, ttl)| {
            Values::new()
                .set("hash", hash)
                .set("grant_id", grant)
                .set("kind", kind)
                .set("expires", db::raw!("unixepoch()+{ttl}"))
        });
        table("oauth_tokens").insert(rows.to_vec()).await
    })?;
    Ok(())
}

use serde_json::{Value, json};
pub(super) fn workspaces(db: &Session, user: i64) -> anyhow::Result<Vec<Value>> {
    let rows=db.all::<(i64,String,String,String)>("SELECT w.id,CASE WHEN w.personal_owner IS NULL THEN w.name || ' (' || w.slug || ')' ELSE w.name END,m.role,
      (SELECT json_group_array(json_object('id',identity,'name',name) ORDER BY name,identity) FROM folders WHERE workspace_id=w.id)
      FROM memberships m JOIN workspaces w ON w.id=m.workspace_id
      WHERE m.user_id=? ORDER BY w.personal_owner IS NULL,w.name,w.id",bind![user])?;
    let mut result = vec![];
    for (id, name, role, folders) in rows {
        let folders: Value = serde_json::from_str(&folders)?;
        result.push(json!({"id":id,"name":name,"role":role,"folders":folders}));
    }
    Ok(result)
}
