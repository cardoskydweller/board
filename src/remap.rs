//! `board remap`: rewrite the commit hashes a board cites after a history rewrite (`git filter-repo`).

use crate::verbs::{Outcome, Res};

fn is_hash(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `git filter-repo`'s `.git/filter-repo/commit-map`: an `old new` header, then one `<old> <new>` pair of full
/// hashes per line. A commit the rewrite pruned maps to all zeros.
pub fn parse_commit_map(s: &str) -> Result<Vec<(String, String)>, String> {
    let mut pairs = Vec::new();
    for (k, line) in s.lines().enumerate() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        match cols.as_slice() {
            [] => {}
            ["old", "new"] if k == 0 => {}
            [o, n] if is_hash(o) && is_hash(n) && [40, 64].contains(&o.len()) && o.len() == n.len() => {
                pairs.push((o.to_string(), n.to_string()));
            }
            _ => return Err(format!("commit map line {}: want `<old> <new>`, two full hashes; got {line:?}", k + 1)),
        }
    }
    if pairs.is_empty() {
        return Err("the commit map holds no `<old> <new>` line".into());
    }
    Ok(pairs)
}

/// Rewrite every word of 7 to 64 lowercase hex characters that names one `old` (a prefix of it, or it a prefix
/// of the word) with `new` cut to the word's own length. The summary has one line per change.
pub fn remap(text: &str, pairs: &[(String, String)]) -> Res {
    let mut out = String::with_capacity(text.len());
    let mut changes = Vec::new();
    for (n, line) in text.split_inclusive('\n').enumerate() {
        let mut words = Vec::new();
        let mut start = None;
        for (i, c) in line.char_indices().chain([(line.len(), ' ')]) {
            match (c.is_ascii_alphanumeric(), start) {
                (true, None) => start = Some(i),
                (false, Some(s)) => {
                    words.push((s, &line[s..i]));
                    start = None;
                }
                _ => {}
            }
        }
        let mut last = 0;
        for (i, w) in words {
            if !(7..=64).contains(&w.len()) || !is_hash(w) {
                continue;
            }
            let hits: Vec<&(String, String)> =
                pairs.iter().filter(|(o, _)| o.starts_with(w) || w.starts_with(o.as_str())).collect();
            let new = match hits.as_slice() {
                [] => continue,
                [(_, new)] => new,
                many => {
                    let olds: Vec<&str> = many.iter().map(|(o, _)| o.as_str()).collect();
                    return Err(format!(
                        "line {}: `{w}` names {} commits in the map ({}); cite it longer, then remap",
                        n + 1,
                        many.len(),
                        olds.join(", ")
                    ));
                }
            };
            if new.bytes().all(|b| b == b'0') {
                changes.push(format!("  line {}: {w} was pruned by the rewrite (it maps to zeros); not changed", n + 1));
                continue;
            }
            let to = new.get(..w.len()).unwrap_or(new);
            out.push_str(&line[last..i]);
            out.push_str(to);
            last = i + w.len();
            changes.push(format!("  line {}: {w} → {to}", n + 1));
        }
        out.push_str(&line[last..]);
    }
    let mut summary = format!("remap: {} citation(s) of a mapped commit", changes.len());
    for l in &changes {
        summary.push('\n');
        summary.push_str(l);
    }
    Ok(Outcome { text: out, summary, ..Default::default() })
}
