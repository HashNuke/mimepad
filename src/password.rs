use anyhow::{Context, Result, anyhow, ensure};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use std::{fs, io::Write, path::Path};

pub fn hash(password: &str) -> Result<String> {
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(|e| anyhow!("generate password salt: {e}"))?;
    let salt = SaltString::encode_b64(&random).map_err(|e| anyhow!("encode salt: {e}"))?;
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| anyhow!("hash password: {e}"))?
        .to_string())
}

pub fn validate(encoded: &str) -> Result<()> {
    let parsed = PasswordHash::new(encoded).map_err(|_| anyhow!("invalid owner_password_hash"))?;
    ensure!(
        parsed.algorithm.as_str() == "argon2id" && parsed.salt.is_some() && parsed.hash.is_some(),
        "expected a salted Argon2id owner_password_hash"
    );
    argon2::Params::try_from(&parsed).map_err(|_| anyhow!("invalid Argon2id parameters"))?;
    Ok(())
}

pub fn matches(encoded: &str, password: &str) -> bool {
    PasswordHash::new(encoded).is_ok_and(|hash| {
        Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok()
    })
}

pub fn prompt(path: &Path) -> Result<()> {
    let password = rpassword::prompt_password("New owner password: ")?;
    ensure!(!password.is_empty(), "enter a password");
    let confirm = rpassword::prompt_password("Confirm owner password: ")?;
    ensure!(password == confirm, "passwords differ");
    save(path, &hash(&password)?)
        .with_context(|| format!("save owner password in {}", path.display()))?;
    eprintln!(
        "Password saved in {}. Restart MimePad to apply it.",
        path.display()
    );
    Ok(())
}

fn save(path: &Path, hash: &str) -> Result<()> {
    use toml_edit::{DocumentMut, Item, Table, value};

    let path = if path.exists() || path.is_symlink() {
        path.canonicalize()?
    } else {
        std::path::absolute(path)?
    };
    let parent = path
        .parent()
        .context("config path needs a parent directory")?;
    fs::create_dir_all(parent)?;
    let directory = fs::File::open(parent)?;
    directory.lock()?;
    let source = match fs::read_to_string(&path) {
        Ok(source) => source,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    let mut doc = source
        .parse::<DocumentMut>()
        .map_err(|_| anyhow!("invalid TOML configuration"))?;
    let oauth = doc
        .entry("oauth")
        .or_insert(Item::Table(Table::new()))
        .as_table_like_mut()
        .context("expected an oauth table")?;
    ensure!(
        !["issuer", "introspection_url", "client_id"]
            .iter()
            .any(|key| oauth.contains_key(key)),
        "owner passwords apply only to built-in OAuth"
    );
    let mut entry = value(hash);
    if let Some(old) = oauth.get("owner_password_hash").and_then(Item::as_value) {
        *entry.as_value_mut().unwrap().decor_mut() = old.decor().clone();
    }
    oauth.insert("owner_password_hash", entry);
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(doc.to_string().as_bytes())?;
    temp.as_file().sync_all()?;
    temp.persist(&path)?;
    directory.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn save_replaces_only_the_hash_and_keeps_config_private() -> Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
        fs::create_dir_all(&root)?;
        let dir = tempfile::tempdir_in(root)?;
        let path = dir.path().join("config.toml");
        let initial =
            "# network\nlisten = '127.0.0.1:8467'\n[oauth]\nresource = 'https://example.org/mcp'\n";
        fs::write(&path, initial)?;
        save(&path, "first")?;
        save(&path, "second")?;
        assert_eq!(
            fs::read_to_string(&path)?,
            format!("{initial}owner_password_hash = \"second\"\n")
        );
        assert_eq!(fs::metadata(&path)?.permissions().mode() & 0o777, 0o600);
        fs::write(&path, "[invalid")?;
        assert!(save(&path, "third").is_err());
        assert_eq!(fs::read_to_string(&path)?, "[invalid");
        Ok(())
    }
}
