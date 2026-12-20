use crate::notes::{Notebook, validate_folder};
use crate::storage::bind;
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
    note_ids: Vec<i64>,
}

pub fn grep(repo: &Notebook, folder_filter: Option<&str>, args: Vec<String>) -> Result<Value> {
    let opts = Search::try_parse_from(std::iter::once("grep_notes".to_string()).chain(args))?;
    let pattern = if opts.fixed_strings {
        regex::escape(&opts.pattern)
    } else {
        opts.pattern
    };
    let regex = RegexBuilder::new(&pattern)
        .case_insensitive(opts.ignore_case)
        .build()?;
    let (db, address) = repo.tool_read()?;
    if let Some(name) = folder_filter {
        validate_folder(name)?;
        ensure!(
            db.one::<bool>(
                "SELECT EXISTS(SELECT 1 FROM visible_folders WHERE name=? AND workspace_id=?)",
                bind![name, repo.workspace_id]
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
    let mut hits = Vec::new();
    db.each(
        "SELECT folder,id,content,title FROM notes WHERE workspace_id=?2 AND trash_id IS NULL AND folder IN (SELECT name FROM visible_folders WHERE workspace_id=?2) AND (?1 IS NULL OR folder=?1) ORDER BY folder,id",bind![folder_filter,repo.workspace_id], |(folder,note_id,source,title):(String,i64,String,String)| {
        if (!opts.note_ids.is_empty() && !opts.note_ids.contains(&note_id))
            || overrides.matched(base.join(&title), false).is_ignore()
        {
            return;
        }
        if regex.is_match(&title) {
            hits.push(json!({"folder":folder,"note_id":note_id,"url":format!("{address}/notes/{note_id}"),"title":title,"kind":"title","lineNumber":null,"text":title}));
        }

        if source.contains('\0') {
            return;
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
                hits.push(json!({"folder":folder,"note_id":note_id,"url":format!("{address}/notes/{note_id}"),"title":title,"lineNumber":index+1,"text":text,"kind":kind}));
            }
            next = end;
        }
    })?;
    Ok(json!({"lines":hits}))
}
