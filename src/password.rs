use anyhow::{Result, anyhow, ensure};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};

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

pub fn prompt() -> Result<()> {
    let password = rpassword::prompt_password("New owner password: ")?;
    ensure!(!password.is_empty(), "enter a password");
    let confirm = rpassword::prompt_password("Confirm owner password: ")?;
    ensure!(password == confirm, "passwords differ");
    println!("owner_password_hash = \"{}\"", hash(&password)?);
    Ok(())
}
