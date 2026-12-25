//! `board check`: the claims an open item makes (shas, `#N` pull requests, branch names) and the words
//! that the facts can contradict. Pure text functions; `main.rs` asks git and gh for the facts.

use crate::doc::{Doc, Found, match_lead, title};

/// Branch prefixes that name a branch in prose (`fix/…`, `sdd/…`); any other `a/b` is a path.
const BRANCH_PREFIXES: &[&str] = &["fix/", "feat/", "feature/", "hotfix/", "bugfix/", "release/", "chore/", "sdd/"];

#[derive(Debug, Default, PartialEq)]
pub struct Refs {
    pub shas: Vec<String>,
    pub prs: Vec<Pr>,
    pub branches: Vec<String>,
    /// (byte offset of a `#N`, index into `prs`), in text order.
    pub pr_at: Vec<(usize, usize)>,
}

/// A pull request and the repo the sentence names for it (`None`: the board's own repo).
#[derive(Debug, Clone, PartialEq)]
pub struct Pr {
    pub n: u64,
    pub repo: Option<String>,
}

impl Pr {
    pub fn label(&self) -> String {
        match &self.repo {
            Some(r) => format!("{r}#{}", self.n),
            None => format!("#{}", self.n),
        }
    }
}

/// `--repo "<words>=<owner/repo>"`: a `#N` whose sentence names the words before it is that repo's.
pub struct Alias {
    pub words: String,
    pub repo: String,
}

pub fn alias(s: &str) -> Result<Alias, String> {
    match s.split_once('=') {
        Some((w, r)) if !w.trim().is_empty() && r.trim().split('/').filter(|x| !x.is_empty()).count() == 2 => {
            Ok(Alias { words: w.trim().to_ascii_lowercase(), repo: r.trim().to_string() })
        }
        _ => Err(format!("--repo {s}: give <words>=<owner/repo>")),
    }
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Byte offsets where `w` (lowercase) stands as whole words in `low`.
fn word_at(low: &str, w: &str) -> Vec<usize> {
    let b = low.as_bytes();
    low.match_indices(w)
        .map(|(i, _)| i)
        .filter(|&i| (i == 0 || !is_word(b[i - 1])) && b.get(i + w.len()).is_none_or(|&c| !is_word(c)))
        .collect()
}

/// Start of the sentence that holds byte `i`: just after the last `.` followed by whitespace.
fn sentence_start(text: &str, i: usize) -> usize {
    let b = text.as_bytes();
    (1..i).rev().find(|&k| b[k - 1] == b'.' && b[k].is_ascii_whitespace()).unwrap_or(0)
}

fn is_hex(w: &str) -> bool {
    w.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Whether the words before an 8-hex token end in "session" or "sessions", with only other 8-hex tokens and
/// "and" between: a Claude session id looks like a sha but names no commit.
fn after_session(before: &str) -> bool {
    for t in before.split_whitespace().rev() {
        match t.trim_matches(['(', ',', '*']).to_ascii_lowercase().as_str() {
            "session" | "sessions" => return true,
            "and" => {}
            w if w.len() == 8 && is_hex(w) => {}
            _ => return false,
        }
    }
    false
}

fn push_new<T: PartialEq>(v: &mut Vec<T>, x: T) {
    if !v.contains(&x) {
        v.push(x);
    }
}

pub fn refs(text: &str, aliases: &[Alias]) -> Refs {
    let mut r = Refs::default();
    let low = text.to_ascii_lowercase();
    for w in text.split(|c: char| !c.is_ascii_alphanumeric()) {
        let at = w.as_ptr() as usize - text.as_ptr() as usize;
        if (7..=40).contains(&w.len())
            && is_hex(w)
            && w.bytes().any(|b| b.is_ascii_digit())
            && w.bytes().any(|b| b.is_ascii_alphabetic())
            && !(w.len() == 8 && after_session(&text[..at]))
        {
            push_new(&mut r.shas, w.to_string());
        }
    }
    let b = text.as_bytes();
    for (i, _) in text.match_indices('#') {
        let digits: String = text[i + 1..].chars().take_while(char::is_ascii_digit).collect();
        let before_ok = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'&');
        if before_ok && !digits.is_empty() {
            let from = sentence_start(text, i);
            let repo = aliases
                .iter()
                .filter_map(|a| word_at(&low[from..i], &a.words).last().map(|&k| (k, &a.repo)))
                .max_by_key(|(k, _)| *k)
                .map(|(_, repo)| repo.clone());
            let pr = Pr { n: digits.parse().unwrap_or(0), repo };
            push_new(&mut r.prs, pr.clone());
            let k = r.prs.iter().position(|p| *p == pr).unwrap_or(0);
            r.pr_at.push((i, k));
        }
    }
    for w in text.split(|c: char| !(c.is_ascii_alphanumeric() || "-_./".contains(c))) {
        let w = w.strip_prefix("origin/").unwrap_or(w).trim_end_matches(['.', '/']);
        if BRANCH_PREFIXES.iter().any(|p| w.len() > p.len() && w.starts_with(p)) {
            push_new(&mut r.branches, w.to_string());
        }
    }
    r
}

/// A claim that a pull request's merge is in a branch, or is not: "merged into dev", "not (yet) in qa",
/// "in dev, qa and preprod". Whether `branch` names a branch at all is for the repo to say.
#[derive(Debug, PartialEq)]
pub struct Claim {
    /// The words as written, one branch each: "not in qa".
    pub phrase: String,
    pub not: bool,
    pub branch: String,
    /// Index into `Refs::prs`: the nearest `#N` before the phrase, else the first after it.
    pub pr: usize,
    /// Bytes from the phrase's first word to the end of the branch name.
    pub span: std::ops::Range<usize>,
}

pub fn claims(text: &str, r: &Refs) -> Vec<Claim> {
    let low = text.to_ascii_lowercase();
    let mut heads: Vec<(usize, usize)> = word_at(&low, "in").into_iter().map(|i| (i, 2)).collect();
    heads.extend(word_at(&low, "into").into_iter().filter(|&i| low[..i].ends_with("merged ")).map(|i| (i, 4)));
    heads.sort();
    let mut out = Vec::new();
    for (i, len) in heads {
        let Some(pr) = r.pr_at.iter().rev().find(|(at, _)| *at < i).or(r.pr_at.first()).map(|(_, k)| *k) else {
            continue;
        };
        let lead = ["merged ", "not yet ", "not "].into_iter().find(|w| low[..i].ends_with(w)).unwrap_or("");
        let start = i - lead.len();
        let (mut at, mut seps) = (i + len, &[" "][..]);
        while let Some(sep) = seps.iter().find(|s| low[at..].starts_with(*s)) {
            let w0 = at + sep.len();
            let w = low[w0..].split(|c: char| !(c.is_ascii_alphanumeric() || "-_./".contains(c))).next().unwrap_or("");
            let w = w.trim_end_matches(['.', '/']);
            if w.is_empty() {
                break;
            }
            let branch = text[w0..w0 + w.len()].to_string();
            out.push(Claim {
                phrase: format!("{} {branch}", &text[start..i + len]),
                not: lead.starts_with("not"),
                branch,
                pr,
                span: start..w0 + w.len(),
            });
            (at, seps) = (w0 + w.len(), &[", and ", ", ", " and "][..]);
        }
    }
    out
}

/// The flag for a claim the repo tested: `on` says whether the PR's merge is in the claim's branch.
pub fn claim_flag(c: &Claim, pr: &str, merge: &str, on: bool) -> Option<String> {
    match (c.not, on) {
        (true, true) => Some(format!("says \"{}\" but {pr}'s merge {merge} is on {}", c.phrase, c.branch)),
        (false, false) => Some(format!("says \"{}\" but {pr}'s merge {merge} is not on {}", c.phrase, c.branch)),
        _ => None,
    }
}

/// The text with each span blanked, so the word rules below do not judge a claim the repo already tested.
pub fn blank(text: &str, spans: &[std::ops::Range<usize>]) -> String {
    let mut t = text.to_string();
    for s in spans {
        t.replace_range(s.clone(), &" ".repeat(s.len()));
    }
    t
}

pub struct Open {
    pub line: usize,
    pub title: String,
    pub text: String,
}

/// Items that are not closed (no `[x]`, not struck, not `**Closed …`), outermost only: a nested item is
/// part of its parent's text.
pub fn open_items(text: &str) -> Vec<Open> {
    let doc = Doc::parse(text);
    let mut out = Vec::new();
    let mut covered = 0;
    for it in doc.items() {
        if it.start < covered {
            continue;
        }
        covered = it.end;
        let t = doc.item_text(&it);
        if it.bullet.checkbox == Some(true) || t.starts_with("~~") || t.starts_with("**Closed") {
            continue;
        }
        out.push(Open { line: it.start + 1, title: title(&t), text: t });
    }
    out
}

/// What git and gh said about one item's refs.
pub struct PrState {
    /// MERGED, OPEN or CLOSED.
    pub state: String,
    pub merged_at: String,
    /// The merge commit's sha; empty when not merged.
    pub merge: String,
}

pub struct Facts {
    /// (sha, origin branches that contain it; None when the commit is not in this clone).
    pub shas: Vec<(String, Option<Vec<String>>)>,
    /// (pull request, its state, or gh's error).
    pub prs: Vec<(Pr, Result<PrState, String>)>,
    /// (branch, exists locally, exists on origin).
    pub branches: Vec<(String, bool, bool)>,
    /// The remote's default branch, `origin/main`.
    pub default: String,
}

fn says<'a>(text: &str, words: &[&'a str]) -> Option<&'a str> {
    let low = text.to_lowercase();
    words.iter().copied().find(|w| if *w == "OPEN" { text.contains(w) } else { low.contains(w) })
}

/// Chain branches and the remote, the names that make "not in" or "not on" a claim about a branch.
const CHAIN_NAMES: &[&str] = &["dev", "qa", "preprod", "master", "main", "origin"];

/// "not in" or "not on" followed by a branch: a chain name, `origin/…`, a branch prefix or the default branch.
/// "not in the ask" and "not yet in production" claim nothing about a branch.
fn not_in_a_branch(text: &str, default: &str) -> Option<&'static str> {
    let low = text.to_ascii_lowercase();
    let default = default.strip_prefix("origin/").unwrap_or(default).to_ascii_lowercase();
    ["not in", "not on"].into_iter().find(|w| {
        word_at(&low, w).into_iter().any(|i| {
            let rest = low[i + w.len()..].trim_start_matches([' ', '`', '*', '_', '"', '[']);
            let name = rest.split(|c: char| !(c.is_ascii_alphanumeric() || "-_./".contains(c))).next().unwrap_or("");
            let name = name.trim_end_matches(['.', '/', '_']);
            // The first part of `origin/fix/a` or `dev/qa` is a chain name.
            CHAIN_NAMES.contains(&name.split('/').next().unwrap_or(""))
                || name == default
                || BRANCH_PREFIXES.iter().any(|p| name.len() > p.len() && name.starts_with(p))
        })
    })
}

/// The open items that start with each of `leads` (`check --at`), in board order; a lead that names no open item or
/// several is refused before anything is asked of git or gh.
pub fn select(open: Vec<Open>, leads: &[&str]) -> Result<Vec<Open>, String> {
    let texts: Vec<String> = open.iter().map(|o| o.text.clone()).collect();
    let list = |ks: &[usize]| ks.iter().map(|&k| format!("  line {}: {}", open[k].line, open[k].title)).collect::<Vec<_>>().join("\n");
    let mut keep = vec![false; open.len()];
    for lead in leads {
        if lead.trim().is_empty() {
            return Err("--at is empty".into());
        }
        match match_lead(&texts, lead) {
            Found::One(k) => keep[k] = true,
            Found::Many(ks) => return Err(format!("{} open items start with {lead:?}; give more of it:\n{}", ks.len(), list(&ks))),
            Found::None(ks) if ks.is_empty() => return Err(format!("no open item starts with {lead:?}")),
            Found::None(ks) => return Err(format!("no open item starts with {lead:?}; these contain it:\n{}", list(&ks))),
        }
    }
    Ok(open.into_iter().zip(keep).filter_map(|(o, k)| k.then_some(o)).collect())
}

/// The item's words that its facts contradict: a "maybe stale" hint, judged by a reader.
pub fn contradictions(text: &str, f: &Facts) -> Vec<String> {
    let mut out = Vec::new();
    let merged: Vec<String> = f
        .prs
        .iter()
        .filter(|(_, s)| s.as_ref().is_ok_and(|st| st.state == "MERGED"))
        .map(|(p, _)| p.label())
        .collect();
    if let (Some(w), Some(pr)) = (says(text, &["OPEN", "awaiting", "waiting for review", "not merged", "unmerged"]), merged.first()) {
        out.push(format!("says \"{w}\" but {pr} is MERGED"));
    }
    if let Some(w) = not_in_a_branch(text, &f.default) {
        let on_default = f.shas.iter().find(|(_, on)| on.as_ref().is_some_and(|b| b.contains(&f.default)));
        if let Some((sha, _)) = on_default {
            out.push(format!("says \"{w}\" but {sha} is on {}", f.default));
        } else if let Some(pr) = merged.first() {
            out.push(format!("says \"{w}\" but {pr} is MERGED"));
        }
    }
    if let Some(w) = says(text, &["not pushed", "unpushed"]) {
        if let Some((b, ..)) = f.branches.iter().find(|(_, _, origin)| *origin) {
            out.push(format!("says \"{w}\" but branch {b} is on origin"));
        } else if let Some((sha, _)) = f.shas.iter().find(|(_, on)| on.as_ref().is_some_and(|b| !b.is_empty())) {
            out.push(format!("says \"{w}\" but {sha} is on an origin branch"));
        }
    }
    out
}

pub struct Entry {
    pub line: usize,
    pub heading: String,
    /// Names the entry may be about: each backticked span's first word, else the heading's first word.
    pub names: Vec<String>,
    pub date: Option<String>,
}

fn first_date(s: &str) -> Option<String> {
    let b = s.as_bytes();
    (0..b.len().saturating_sub(9)).find_map(|i| {
        let w = &b[i..i + 10];
        let ok = w.iter().enumerate().all(|(k, c)| if k == 4 || k == 7 { *c == b'-' } else { c.is_ascii_digit() });
        (ok && w.starts_with(b"20")).then(|| s[i..i + 10].to_string())
    })
}

/// Wishlist entries not marked BUILT, with the tool names and the date they carry
/// (the heading's first date, else the first date in the entry's body).
pub fn wishlist_entries(text: &str) -> Vec<Entry> {
    let doc = Doc::parse(text);
    // An entry is a `##` heading; a `### Evidence added …` heading is an entry appended inside another.
    let hs: Vec<_> = doc
        .headings()
        .into_iter()
        .filter(|h| h.level == 2 || (h.level == 3 && h.text.starts_with("Evidence added")))
        .collect();
    let mut out = Vec::new();
    for (k, h) in hs.iter().enumerate() {
        if h.text.contains("BUILT") {
            continue;
        }
        let end = hs.get(k + 1).map_or(doc.lines.len(), |n| n.line);
        let name_of = |s: &str| -> String {
            s.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).find(|w| !w.is_empty()).unwrap_or("").to_string()
        };
        let mut names = Vec::new();
        for (i, span) in h.text.split('`').enumerate() {
            if i % 2 == 1 && !name_of(span).is_empty() {
                push_new(&mut names, name_of(span));
            }
        }
        let lead = h.text.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ');
        if names.is_empty() && !name_of(lead).is_empty() {
            push_new(&mut names, name_of(lead));
        }
        let date = first_date(&h.text).or_else(|| first_date(&doc.lines[h.line + 1..end].join("\n")));
        out.push(Entry { line: h.line + 1, heading: h.text.clone(), names, date });
    }
    out
}

/// A JSON string literal.
pub fn js(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refs_finds_shas_prs_and_branches() {
        let r = refs("built on sdd/m3-contract13 (943755c4..5ea7e0c6), PR #2129 OPEN; see docs/board.md and `origin/fix/km-away`. added decade 1234567 &#12;", &[]);
        assert_eq!(r.shas, ["943755c4", "5ea7e0c6"]);
        assert_eq!(r.prs, [Pr { n: 2129, repo: None }]);
        assert_eq!(r.branches, ["sdd/m3-contract13", "fix/km-away"]);
    }

    #[test]
    fn a_session_id_after_the_word_session_is_not_a_sha() {
        // The word is built apart, so that a text scan for session ids finds no id in this file.
        let word = "session";
        let r = refs(
            &format!("{word} 0a1b2c3d (2026-11-13), {word}s 4e5f6a7b, 8c9d0e1f and 2a3b4c5d; (Session 6e7f8a9b): app a80cab34, 8ed1695, {word} 1234abc"),
            &[],
        );
        assert_eq!(r.shas, ["a80cab34", "8ed1695", "1234abc"]);
    }

    fn facts() -> Facts {
        Facts {
            shas: vec![("abc1234".into(), Some(vec!["origin/main".into()]))],
            prs: vec![(
                Pr { n: 12, repo: None },
                Ok(PrState { state: "MERGED".into(), merged_at: "2026-10-13T18:19:00Z".into(), merge: "abc1234".into() }),
            )],
            branches: vec![("fix/a".into(), false, true)],
            default: "origin/main".into(),
        }
    }

    #[test]
    fn contradictions_name_the_word_and_the_fact() {
        let f = facts();
        assert_eq!(contradictions("PR #12 OPEN", &f), ["says \"OPEN\" but #12 is MERGED"]);
        assert_eq!(contradictions("abc1234 is not in main", &f), ["says \"not in\" but abc1234 is on origin/main"]);
        assert_eq!(contradictions("fix/a NOT pushed", &f), ["says \"not pushed\" but branch fix/a is on origin"]);
        assert!(contradictions("Open question, merged in abc1234", &f).is_empty());
    }

    #[test]
    fn not_in_is_a_claim_only_before_a_branch_name() {
        let f = facts();
        for t in [
            "a question for the owner, not in the ask (abc1234)",
            "built in abc1234, not yet in production and not in production",
            "abc1234 is not on the device; not in development, not in mainline",
            "abc1234: not in scope, cannot on main",
        ] {
            assert!(contradictions(t, &f).is_empty(), "{t}");
        }
        for t in [
            "abc1234 not in dev", "abc1234 not on QA.", "abc1234 not in `preprod`", "abc1234 not in **master**",
            "abc1234 not on origin/fix/a", "abc1234 not on origin", "abc1234 not in fix/a", "abc1234 is not in the ask, not in main",
            "abc1234 not in dev/qa", "abc1234 not in \"main\"", "abc1234 not in [main](x)",
        ] {
            assert_eq!(contradictions(t, &f).len(), 1, "{t}");
        }
        // The default branch of the repo is a chain name too.
        let mut f = facts();
        f.default = "origin/trunk".into();
        f.shas = vec![("abc1234".into(), Some(vec!["origin/trunk".into()]))];
        assert_eq!(contradictions("abc1234 not in trunk", &f), ["says \"not in\" but abc1234 is on origin/trunk"]);
    }

    #[test]
    fn select_takes_the_named_open_items_in_board_order() {
        let board = "## Open\n\n- [ ] Alpha one. See abc1234.\n- [ ] Beta two.\n- [x] Gamma closed.\n- [ ] Beta three.\n";
        let lines = |leads: &[&str]| select(open_items(board), leads).map(|v| v.iter().map(|o| o.line).collect::<Vec<_>>());
        assert_eq!(lines(&["Beta three", "Alpha"]).unwrap(), [3, 6]);
        assert_eq!(lines(&["Alpha", "Alpha one"]).unwrap(), [3]);
        let e = lines(&["Beta"]).unwrap_err();
        assert!(e.contains("2 open items") && e.contains("line 4") && e.contains("line 6"), "{e}");
        assert!(lines(&["Gamma"]).unwrap_err().contains("no open item"));
        assert!(lines(&["two"]).unwrap_err().contains("line 4"));
        assert!(lines(&[" "]).unwrap_err().contains("empty"));
    }

    #[test]
    fn a_pr_takes_the_repo_its_sentence_names_last() {
        let a = [alias("appointment=o/appt").unwrap(), alias("app=o/app").unwrap()];
        let r = refs("The appointment error body, PR #384 and the app PR #2193. Then appointment backend PR #386. See #9.", &a);
        let repos: Vec<_> = r.prs.iter().map(Pr::label).collect();
        assert_eq!(repos, ["o/appt#384", "o/app#2193", "o/appt#386", "#9"]);
        assert!(alias("appointment").is_err() && alias("x=norepo").is_err());
    }

    #[test]
    fn claims_name_each_branch_and_the_pr_before_them() {
        let t = "PR #2194 is merged into dev. It is not yet in qa, and #7 is in dev, qa and preprod.";
        let r = refs(t, &[]);
        let c: Vec<_> = claims(t, &r).into_iter().map(|c| (c.phrase, c.not, r.prs[c.pr].n)).collect();
        assert_eq!(
            c,
            [
                ("merged into dev".to_string(), false, 2194),
                ("not yet in qa".into(), true, 2194),
                ("in dev".into(), false, 7),
                ("in qa".into(), false, 7),
                ("in preprod".into(), false, 7),
            ]
        );
        let not_qa = &claims(t, &r)[1];
        assert_eq!(&t[not_qa.span.clone()], "not yet in qa");
        assert_eq!(claim_flag(not_qa, "#2194", "09a9e5c", true).unwrap(), "says \"not yet in qa\" but #2194's merge 09a9e5c is on qa");
        assert_eq!(claim_flag(not_qa, "#2194", "09a9e5c", false), None);
        assert!(!blank(t, std::slice::from_ref(&not_qa.span)).contains("not "));
    }

    #[test]
    fn wishlist_entries_skip_built_and_take_names_and_dates() {
        let w = "# W\n\n## 1. `alpha` tool — BUILT 2026-10-01\n\nx\n\n## Evidence added to 2 (`beta`), 2026-10-14 — a `beta check` verb\n\nbody\n\n### Evidence added to `gamma`\n\n#### Done when\n\n*Seen in: 2026-10-15.*\n";
        let e = wishlist_entries(w);
        assert_eq!(e.len(), 2);
        assert_eq!((e[0].names.clone(), e[0].date.clone()), (vec!["beta".to_string()], Some("2026-10-14".into())));
        assert_eq!((e[1].names.clone(), e[1].date.clone()), (vec!["gamma".to_string()], Some("2026-10-15".into())));
    }
}
