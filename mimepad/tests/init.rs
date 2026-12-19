use anyhow::Result;
use std::{fs, path::Path, process::Command};

#[test]
fn init_writes_defaults_and_preserves_existing_config() -> Result<()> {
    let scratch = Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
    fs::create_dir_all(&scratch)?;
    let dir = tempfile::tempdir_in(scratch)?;
    let home = dir.path();
    let init = |xdg: &Path| {
        Command::new(env!("CARGO_BIN_EXE_mimepad"))
            .env("HOME", home)
            .env("XDG_CONFIG_HOME", xdg)
            .arg("init")
            .output()
    };
    for xdg in [Path::new("relative"), &home.join("xdg")] {
        assert!(init(xdg)?.status.success());
        let path = (if xdg.is_absolute() {
            xdg.to_owned()
        } else {
            home.join(".config")
        })
        .join("mimepad/config.toml");
        let doc = fs::read_to_string(&path)?.parse::<toml::Table>()?;
        assert_eq!(doc["base_url"].as_str(), Some("http://127.0.0.1:8467"));
        assert_eq!(doc["projects_dir"].as_str(), home.join("projects").to_str());
        assert_eq!(
            doc["repository_path"].as_str(),
            home.join(".mimepad").to_str()
        );
        assert_eq!(
            doc["oauth"]["resource"].as_str(),
            Some("http://127.0.0.1:8467/mcp")
        );
        fs::write(&path, "# existing settings\n")?;
        assert!(init(xdg)?.status.success());
        assert_eq!(fs::read_to_string(path)?, "# existing settings\n");
    }
    let legacy = home.join("notes");
    fs::create_dir(&legacy)?;
    fs::File::create(legacy.join("mimepad.sqlite3"))?;
    let xdg = home.join("upgrade-config");
    assert!(init(&xdg)?.status.success());
    let doc = fs::read_to_string(xdg.join("mimepad/config.toml"))?.parse::<toml::Table>()?;
    assert_eq!(doc["repository_path"].as_str(), legacy.to_str());
    Ok(())
}
