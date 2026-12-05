use anyhow::{Result, bail, ensure};

#[derive(Default)]
pub struct Hunk<'a> {
    anchor: Option<&'a str>,
    before: Vec<&'a str>,
    after: Vec<&'a str>,
    at_end: bool,
    changed: bool,
}

pub fn parse(patch: &str) -> Result<(&str, Vec<Hunk<'_>>)> {
    let mut lines = patch.lines();
    ensure!(
        lines.next() == Some("*** Begin Patch") && lines.next_back() == Some("*** End Patch"),
        "expected a complete Codex patch"
    );
    let path = lines
        .next()
        .and_then(|l| l.strip_prefix("*** Update File: "))
        .ok_or_else(|| anyhow::anyhow!("expected one Update File header"))?;
    let mut hunks: Vec<Hunk> = Vec::new();
    for line in lines {
        if line == "@@" || line.starts_with("@@ ") {
            hunks.push(Hunk {
                anchor: line.strip_prefix("@@ "),
                ..Default::default()
            });
            continue;
        }
        if hunks.is_empty() {
            hunks.push(Hunk::default());
        }
        let h = hunks.last_mut().unwrap();
        ensure!(!h.at_end, "unexpected line after End of File marker");
        if let Some(s) = line.strip_prefix(' ') {
            h.before.push(s);
            h.after.push(s);
        } else if let Some(s) = line.strip_prefix('-') {
            h.before.push(s);
            h.changed = true;
        } else if let Some(s) = line.strip_prefix('+') {
            h.after.push(s);
            h.changed = true;
        } else if line == "*** End of File" {
            h.at_end = true;
        } else {
            bail!("invalid patch line or extra file header");
        }
    }
    ensure!(
        !hunks.is_empty() && hunks.iter().all(|h| h.changed),
        "each patch hunk must edit content"
    );
    Ok((path, hunks))
}

pub fn apply(source: &str, hunks: &[Hunk<'_>]) -> Result<String> {
    // Keep original line endings, including mixed endings, on untouched lines.
    let mut lines: Vec<String> = source.split_inclusive('\n').map(str::to_owned).collect();
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let final_newline = source.is_empty() || source.ends_with('\n');
    for (index, h) in hunks.iter().enumerate() {
        let number = index + 1;
        let text: Vec<_> = lines
            .iter()
            .map(|s| {
                s.strip_suffix("\r\n")
                    .or_else(|| s.strip_suffix('\n'))
                    .unwrap_or(s)
            })
            .collect();
        let start = if let Some(anchor) = h.anchor {
            let mut found = text.iter().enumerate().filter(|(_, s)| **s == anchor);
            let first = found
                .next()
                .ok_or_else(|| anyhow::anyhow!("hunk {number}: anchor missing"))?
                .0;
            ensure!(
                found.next().is_none(),
                "hunk {number}: Match string has multiple instances (anchor)"
            );
            first + 1
        } else {
            0
        };
        let pos = if h.before.is_empty() {
            if h.anchor.is_some() && !h.at_end {
                start
            } else {
                lines.len()
            }
        } else {
            let mut matches =
                text[start..]
                    .windows(h.before.len())
                    .enumerate()
                    .filter(|(i, window)| {
                        *window == h.before
                            && (!h.at_end || start + i + h.before.len() == lines.len())
                    });
            let Some((i, _)) = matches.next() else {
                bail!("hunk {number}: match string missing");
            };
            ensure!(
                matches.next().is_none(),
                "hunk {number}: Match string has multiple instances"
            );
            start + i
        };
        let len = h.before.len();
        if pos > 0 && !lines[pos - 1].ends_with('\n') {
            lines[pos - 1].push_str(newline);
        }
        lines.splice(
            pos..pos + len,
            h.after.iter().map(|line| format!("{line}{newline}")),
        );
    }
    let mut result = lines.concat();
    if !final_newline && result.ends_with('\n') {
        result.pop();
        if result.ends_with('\r') {
            result.pop();
        }
    }
    Ok(result)
}
