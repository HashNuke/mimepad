use crate::notes::{Repository, validate_folder, validate_path};
use anyhow::{Result, ensure};
use clap::Parser;
use ignore::overrides::OverrideBuilder;
use regex::RegexBuilder;
use serde_json::{Value, json};
use std::path::Path;

#[derive(Parser)]
#[command(
    name = "grep_notes",
    disable_help_flag = true,
    disable_version_flag = true
)]
struct Search {
    #[arg(short = 'F', long)]
    fixed_strings: bool,
    #[arg(short = 'i', long)]
    ignore_case: bool,
    #[arg(short = 'g', long = "glob")]
    globs: Vec<String>,
    #[arg(short = 'A', long)]
    after_context: Option<usize>,
    #[arg(short = 'B', long)]
    before_context: Option<usize>,
    #[arg(short = 'C', long)]
    context: Option<usize>,
    pattern: String,
    paths: Vec<String>,
}

pub fn grep(repo: &Repository, folder_filter: Option<&str>, args: Vec<String>) -> Result<Value> {
    let opts = Search::try_parse_from(std::iter::once("grep_notes".to_string()).chain(args))?;
    let pattern = if opts.fixed_strings {
        regex::escape(&opts.pattern)
    } else {
        opts.pattern
    };
    let regex = RegexBuilder::new(&pattern)
        .case_insensitive(opts.ignore_case)
        .build()?;
    let db = repo.connect()?;
    if let Some(name) = folder_filter {
        validate_folder(name)?;
        ensure!(
            db.query_row(
                "SELECT EXISTS(SELECT 1 FROM folders WHERE name=?)",
                [name],
                |r| r.get::<_, bool>(0)
            )?,
            "unknown folder"
        );
    }
    let base = Path::new("/");
    let mut overrides = OverrideBuilder::new(base);
    for glob in &opts.globs {
        overrides.add(glob)?;
    }
    let overrides = overrides.build()?;
    let default = usize::from(opts.after_context.is_none() && opts.before_context.is_none());
    let before = opts.before_context.or(opts.context).unwrap_or(default);
    let after = opts.after_context.or(opts.context).unwrap_or(default);
    let paths: Vec<_> = opts
        .paths
        .iter()
        .map(|p| p.strip_prefix("./").unwrap_or(p))
        .collect();
    for path in &paths {
        if *path != "." {
            validate_path(path)?;
        }
    }
    let mut found = vec![false; paths.len()];
    let mut hits = Vec::new();
    let mut query = db.prepare(
        "SELECT folder,path,content,title FROM notes WHERE ?1 IS NULL OR folder=?1 ORDER BY folder,path",
    )?;
    let mut rows = query.query([folder_filter])?;
    while let Some(row) = rows.next()? {
        let folder: String = row.get(0)?;
        let path: String = row.get(1)?;
        let relative = if folder_filter.is_some() {
            path.clone()
        } else {
            format!("{folder}/{path}")
        };
        let mut selected = paths.is_empty();
        for (i, p) in paths.iter().enumerate() {
            if *p == "." || Path::new(&relative).starts_with(p) {
                found[i] = true;
                selected = true;
            }
        }
        if !selected || overrides.matched(base.join(relative), false).is_ignore() {
            continue;
        }

        let title: String = row.get(3)?;
        if regex.is_match(&title) {
            hits.push(json!({"folder":folder,"notePath":path,"title":title,"kind":"title","lineNumber":null,"text":title}));
        }
        let source: String = row.get(2)?;
        if source.contains('\0') {
            continue;
        }
        let lines: Vec<_> = source.lines().collect();
        let matches: Vec<_> = lines
            .iter()
            .enumerate()
            .filter_map(|(i, l)| regex.is_match(l).then_some(i))
            .collect();
        let mut next = 0;
        for &i in &matches {
            let start = next.max(i.saturating_sub(before));
            let end = lines.len().min(i.saturating_add(after).saturating_add(1));
            for (j, text) in lines[start..end].iter().enumerate() {
                let index = start + j;
                let kind = if matches.binary_search(&index).is_ok() {
                    "match"
                } else {
                    "context"
                };
                hits.push(json!({"folder":folder,"notePath":path,"title":title,"lineNumber":index+1,"text":text,"kind":kind}));
            }
            next = end;
        }
    }
    for (i, path) in paths.iter().enumerate() {
        if !found[i] && *path != "." {
            let empty_folder = folder_filter.is_none()
                && db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM folders WHERE name=?)",
                    [path],
                    |r| r.get::<_, bool>(0),
                )?;
            ensure!(empty_folder, "search path does not exist: {path}");
        }
    }
    Ok(json!({"lines":hits}))
}
