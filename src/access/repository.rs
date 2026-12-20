use super::{Session, ToolAccess};
use crate::storage::Result;
use laravel::db::{self, Values, col, table};

fn permitted(user: i64, connection: &str) -> db::Builder {
    table("permitted_workspaces")
        .filter(col("user_id").eq(user) & col("connection_id").eq(connection))
}
pub(super) fn workspaces(db: &Session, access: &ToolAccess) -> Result<Vec<(i64, String, String)>> {
    db.orm(async {
        let query = match &access.connection_id {
            Some(id) => permitted(access.user_id, id)
                .select(["workspace_id", "name", "slug"])
                .order_by("workspace_id"),
            None => table("workspaces")
                .filter(col("personal_owner").eq(access.user_id))
                .select(["id", "name", "slug"]),
        };
        query.get().await
    })
}
pub(super) struct Scope {
    pub role: String,
    pub slug: String,
    pub restriction: Option<i64>,
}
pub(super) fn role(db: &Session, access: &ToolAccess, workspace: i64) -> Result<Option<Scope>> {
    db.orm(async {
        if let Some(id) = &access.connection_id {
            let row = permitted(access.user_id, id)
                .filter(col("workspace_id").eq(workspace))
                .select(["grant_id", "all_folders", "role", "slug"])
                .first::<(i64, bool, String, String)>()
                .await?;
            Ok(row.map(|(grant, all, role, slug)| Scope {
                role,
                slug,
                restriction: (!all).then_some(grant),
            }))
        } else {
            let row = table("workspaces")
                .join(
                    "memberships",
                    col("workspace_id").eq(col("id")) & col("user_id").eq(col("personal_owner")),
                )
                .filter(col("id").eq(workspace) & col("personal_owner").eq(access.user_id))
                .select(["role", "slug"])
                .first()
                .await?;
            Ok(row.map(|(role, slug)| Scope {
                role,
                slug,
                restriction: None,
            }))
        }
    })
}
pub(super) fn unrestricted(db: &Session) -> Result<bool> {
    Ok(!db.orm(async { table("folder_limit").exists().await })?)
}
pub(super) fn visible(db: &Session, workspace: i64, folder: Option<&str>) -> Result<bool> {
    db.orm(async {
        let folders = table("visible_folders").filter(col("workspace_id").eq(workspace));
        match folder {
            Some(name) => folders.filter(col("name").eq(name)),
            None => folders,
        }
        .exists()
        .await
    })
}
pub(super) fn install(db: &Session, restriction: Option<i64>) -> Result<()> {
    // Every operation uses a new connection. The view tracks folders created in this transaction too.
    db.batch(
        "CREATE TEMP TABLE folder_limit(grant_id INTEGER PRIMARY KEY);
        CREATE TEMP VIEW visible_folders AS SELECT f.* FROM main.folders f
          WHERE NOT EXISTS(SELECT 1 FROM folder_limit)
          OR EXISTS(SELECT 1 FROM grant_folders s JOIN folder_limit l USING(grant_id)
                    WHERE s.workspace_id=f.workspace_id AND s.identity=f.identity)",
    )?;
    if let Some(id) = restriction {
        db.orm(async {
            table("folder_limit")
                .insert(Values::new().set("grant_id", id))
                .await
        })?;
    }
    Ok(())
}
