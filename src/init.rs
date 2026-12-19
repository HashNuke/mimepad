use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::{self, BufRead, IsTerminal, Write},
    path::Path,
};
use toml_edit::{DocumentMut, Table, value};

fn setting(label: &str, default: &str, interactive: bool) -> Result<String> {
    if !interactive {
        return Ok(default.to_owned());
    }
    eprint!("{label} [{default}]: ");
    io::stderr().flush()?;
    let mut line = String::new();
    ensure!(
        io::stdin().lock().read_line(&mut line)? > 0,
        "setup cancelled"
    );
    Ok(if line.trim().is_empty() {
        default
    } else {
        line.trim()
    }
    .to_owned())
}

fn directory(label: &str, home: &Path, default: &Path, interactive: bool) -> Result<String> {
    let answer = setting(
        label,
        default.to_str().context("home path must be UTF-8")?,
        interactive,
    )?;
    let input = Path::new(&answer);
    let path = match input.strip_prefix("~") {
        Ok(relative) => home.join(relative),
        Err(_) => input.to_owned(),
    };
    ensure!(
        path.is_absolute(),
        "{label} must be an absolute path or start with ~/"
    );
    Ok(path
        .to_str()
        .context("directory path must be UTF-8")?
        .to_owned())
}

pub fn run(config: &Path) -> Result<()> {
    let path = std::path::absolute(config)?;
    if path.is_file() {
        println!(
            "Configuration already exists. Edit {} to change settings.",
            path.display()
        );
        return Ok(());
    }
    ensure!(
        !path.exists() && !path.is_symlink(),
        "expected a configuration file at {}",
        path.display()
    );
    let home = std::env::var_os("HOME").context("set HOME to choose default directories")?;
    let home = Path::new(&home);
    let interactive = io::stdin().is_terminal();
    let mut doc = DocumentMut::new();
    doc["projects_dir"] = value(directory(
        "1. Projects directory for agent threads",
        home,
        &home.join("projects"),
        interactive,
    )?);
    doc["repository_path"] = value(directory(
        "2. Data directory for notes and OAuth grants",
        home,
        &crate::notes::default_directory(home)?,
        interactive,
    )?);
    doc["listen"] = value("127.0.0.1:8467");
    let resource = setting(
        "3. MCP URL used by your client",
        "http://127.0.0.1:8467/mcp",
        interactive,
    )?;
    let mcp = crate::auth::resource_url(&resource)?;
    doc["base_url"] = value(mcp.origin().ascii_serialization());
    doc["oauth"] = Table::new().into();
    doc["oauth"]["resource"] = value(resource);
    let parent = path.parent().context("expected config directory")?;
    fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(doc.to_string().as_bytes())?;
    temp.as_file().sync_all()?;
    match temp.persist_noclobber(&path) {
        Ok(_) => println!("Created {}.", path.display()),
        Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists && path.is_file() => {
            println!("Configuration already exists at {}.", path.display())
        }
        Err(e) => return Err(e.error.into()),
    }
    println!(
        "Edit {} to change settings. Run `mimepad password` before starting the server. If you used --config, pass the same path to both commands.",
        path.display()
    );
    Ok(())
}
