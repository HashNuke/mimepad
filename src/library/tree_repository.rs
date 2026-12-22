use super::repository::Store;
use crate::storage::bind;
use anyhow::{Result, ensure};
use serde_json::{Value, json};

impl Store<'_> {
    pub fn children(&self, parent: Option<&str>) -> Result<Vec<Value>> {
        let rows=self.tx.all::<(String,String,String,String,bool)>(
          "WITH children AS (
             SELECT x.* FROM folders x INDEXED BY folder_children
             WHERE x.workspace_id=?1 AND EXISTS(
               SELECT 1 FROM visible_folders v WHERE v.workspace_id=?1 AND v.name=x.name)
             AND x.parent IS
                (CASE WHEN ?2 IS NULL THEN NULL ELSE coalesce((SELECT identity FROM visible_folders WHERE workspace_id=?1 AND name=?2),'') END)
             UNION ALL
             SELECT v.* FROM folder_limit l JOIN grant_folders g USING(grant_id)
             JOIN visible_folders v USING(workspace_id,identity)
             WHERE ?2 IS NULL AND v.workspace_id=?1 AND v.parent IS NOT NULL AND NOT EXISTS(
                SELECT 1 FROM visible_folders p WHERE p.workspace_id=?1 AND p.identity=v.parent))
           SELECT f.name,coalesce(f.label,f.name),f.color,f.identity,
             EXISTS(SELECT 1 FROM folders c INDEXED BY folder_children
               WHERE c.workspace_id=?1 AND c.parent=f.identity AND EXISTS(
                 SELECT 1 FROM visible_folders v WHERE v.workspace_id=?1 AND v.name=c.name))
           FROM children f ORDER BY coalesce(f.label,f.name)",bind![self.workspace,parent])?;
        Ok(rows.into_iter().map(|(name,label,color,identity,has_children)|json!({"name":name,"label":label,"identity":identity,"color":color,"hasChildren":has_children})).collect())
    }

    pub fn subfolder(&self, parent: &str, label: &str) -> Result<String> {
        Ok(self.tx.one(
            "INSERT INTO folders(workspace_id,name,parent,label)
          SELECT workspace_id,'folder-'||lower(hex(randomblob(16))),identity,?3 FROM folders
          WHERE workspace_id=?1 AND name=?2 RETURNING name",
            bind![self.workspace, parent, label],
        )?)
    }

    pub fn move_folder(&self, folder: &str, parent: Option<&str>) -> Result<String> {
        if let Some(parent) = parent {
            ensure!(self.has_folder(parent)?, "unknown parent");
        }
        Ok(self.tx.one(
            "UPDATE folders SET
          parent=(SELECT identity FROM folders WHERE workspace_id=?1 AND name=?3),
          label=CASE WHEN ?3 IS NOT NULL THEN coalesce(label,name) END,
          name=CASE WHEN ?3 IS NULL THEN coalesce(label,name)
                    WHEN parent IS NULL THEN 'folder-'||lower(hex(randomblob(16))) ELSE name END
          WHERE workspace_id=?1 AND name=?2 RETURNING name",
            bind![self.workspace, folder, parent],
        )?)
    }

    pub fn rename_folder(&self, folder: &str, label: &str) -> Result<String> {
        Ok(self.tx.one(
            "UPDATE folders SET
          name=CASE WHEN parent IS NULL THEN ?3 ELSE name END,
          label=CASE WHEN parent IS NOT NULL THEN ?3 END
          WHERE workspace_id=?1 AND name=?2 RETURNING name",
            bind![self.workspace, folder, label],
        )?)
    }
}
