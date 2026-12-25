//! Each verb takes the board's text and returns the new text plus a one-line summary, or a
//! refusal (`Err`) that names what it could not decide. Matching and writing are literal: user
//! text is inserted as given, and old text is found by plain substring/prefix comparison.

use crate::doc::*;
use std::collections::HashMap;

#[derive(Default)]
pub struct Outcome {
    pub text: String,
    pub summary: String,
    /// The title of the item the verb acted on (the lead may be a short prefix of it): what `commit` names.
    pub name: Option<String>,
}

pub type Res = Result<Outcome, String>;

pub struct NextArgs<'a> {
    pub at: Option<&'a str>,
    pub task: &'a str,
    pub command: &'a str,
    pub note: Option<&'a str>,
    pub since: Option<&'a str>,
}

#[derive(Clone, Copy)]
pub enum Where<'a> {
    End,
    First,
    Before(&'a str),
    After(&'a str),
}

pub struct AddArgs<'a> {
    pub text: &'a str,
    pub source: &'a str,
    pub section: Option<&'a str>,
    pub at: Where<'a>,
    pub group: bool,
}

pub struct CloseArgs<'a> {
    pub lead: &'a str,
    pub why: Option<&'a str>,
    pub as_text: Option<&'a str>,
    pub delete: bool,
    pub date: &'a str,
}

pub enum EditOp<'a> {
    As(&'a str),
    Replace(&'a str, &'a str),
    Append(&'a str),
}

pub struct AskedArgs<'a> {
    pub id: &'a str,
    pub ruling: &'a str,
    pub answer: Option<&'a str>,
    pub how: Option<&'a str>,
    pub title: Option<&'a str>,
    pub date: &'a str,
}

pub const ASK_HEADING: &str = "Ask the owner when the moment arrives";
/// The section's rule: each question waits for its moment.
pub const ASK_INTRO: [&str; 2] = [
    "Ask each question when its moment arrives, not before. Each line is a trigger; when the work reaches",
    "it, ask (AskUserQuestion), record the ruling, strike the line.",
];

fn short(s: &str, n: usize) -> String {
    let s = collapse_ws(s);
    if s.chars().count() <= n {
        s
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}

fn describe(line: usize, text: &str) -> String {
    let shown = match ask_question(text) {
        Some(q) => format!("{} → {}", short(&title(text), 40), short(first_sentence(q), 80)),
        None => short(first_sentence(text), 100),
    };
    format!("  line {}: {shown}", line + 1)
}

fn find_item(doc: &Doc, lead: &str) -> Result<Item, String> {
    if lead.trim().is_empty() {
        return Err("the leading text is empty".into());
    }
    let items = doc.items();
    let texts: Vec<String> = items.iter().map(|i| doc.item_text(i)).collect();
    match match_lead(&texts, lead) {
        Found::One(k) => Ok(items[k].clone()),
        Found::Many(ks) => Err(format!(
            "{} items start with {:?}; give more of the leading text:\n{}",
            ks.len(),
            lead,
            ks.iter()
                .map(|&k| describe(items[k].start, &texts[k]))
                .collect::<Vec<_>>()
                .join("\n")
        )),
        Found::None(near) => {
            let mut m = format!("no item starts with {lead:?}");
            if !near.is_empty() {
                m.push_str("; items containing it:\n");
                m.push_str(
                    &near
                        .iter()
                        .map(|&k| describe(items[k].start, &texts[k]))
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
            }
            Err(m)
        }
    }
}

/// The anchor of `add --before/--after`: an item by its lead, else a closed item (`**Closed <date> — `) by its title.
fn find_anchor(doc: &Doc, lead: &str) -> Result<Item, String> {
    let found = find_item(doc, lead);
    if found.is_ok() {
        return found;
    }
    let items = doc.items();
    let titles: Vec<String> = items
        .iter()
        .map(|i| {
            let t = doc.item_text(i);
            match t.strip_prefix("**Closed ").and_then(|r| r.split_once(" — ")) {
                Some((_, rest)) => rest.to_string(),
                None => t,
            }
        })
        .collect();
    match match_lead(&titles, lead) {
        Found::One(k) => Ok(items[k].clone()),
        _ => found,
    }
}

fn list_headings(hs: &[&Heading]) -> String {
    hs.iter()
        .map(|h| format!("  line {}: {} {}", h.line + 1, "#".repeat(h.level), h.text))
        .collect::<Vec<_>>()
        .join("\n")
}

fn find_section(doc: &Doc, q: &str) -> Result<Heading, String> {
    let hs = doc.headings();
    let lq = loose(q);
    let exact: Vec<&Heading> = hs.iter().filter(|h| loose(&h.text) == lq).collect();
    if exact.len() == 1 {
        return Ok(exact[0].clone());
    }
    let cands: Vec<&Heading> = if exact.len() > 1 {
        exact
    } else {
        hs.iter().filter(|h| loose(&h.text).starts_with(&lq)).collect()
    };
    match cands.len() {
        1 => Ok(cands[0].clone()),
        0 => Err(format!(
            "no heading starts with {q:?}; headings:\n{}",
            list_headings(&hs.iter().collect::<Vec<_>>())
        )),
        n => Err(format!(
            "{n} headings start with {q:?}; give more of it:\n{}",
            list_headings(&cands)
        )),
    }
}

// ---------- next / resume ----------

fn find_block(doc: &Doc, at: Option<&str>) -> Result<Block, String> {
    let blocks = doc.blocks();
    if let Some(lead) = at {
        let texts: Vec<String> = blocks.iter().map(|(_, t)| t.clone()).collect();
        return match match_lead(&texts, lead) {
            Found::One(k) => Ok(blocks[k].0.clone()),
            Found::Many(ks) => Err(format!(
                "{} blocks start with {lead:?}:\n{}",
                ks.len(),
                ks.iter()
                    .map(|&k| describe(blocks[k].0.start, &texts[k]))
                    .collect::<Vec<_>>()
                    .join("\n")
            )),
            Found::None(_) => Err(format!("no item or paragraph starts with {lead:?}")),
        };
    }
    let hits: Vec<&(Block, String)> = blocks.iter().filter(|(_, t)| loose(t).starts_with("resume here")).collect();
    match hits.len() {
        1 => Ok(hits[0].0.clone()),
        0 => Err("no \"Resume here\" item or paragraph in this board; name the block to rewrite with --at <leading text>".into()),
        n => Err(format!(
            "{n} blocks start with \"Resume here\":\n{}\nname one with --at <leading text>",
            hits.iter().map(|(b, t)| describe(b.start, t)).collect::<Vec<_>>().join("\n")
        )),
    }
}

struct Label {
    start: usize,
    body: usize,
}

/// `**Next:**`, `**Next**:`, `**Next:` and `Next:` labels outside backticks, from byte `from`.
fn next_labels(s: &str, from: usize) -> Vec<Label> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut in_code = false;
    let mut i = from;
    while i < b.len() {
        if b[i] == b'`' {
            in_code = !in_code;
        } else if !in_code && b[i..].starts_with(b"Next") && (i == 0 || !b[i - 1].is_ascii_alphanumeric()) {
            let rest = &b[i + 4..];
            let bold = i >= 2 && &b[i - 2..i] == b"**";
            let form = if bold && (rest.starts_with(b":**") || rest.starts_with(b"**:")) {
                Some(3)
            } else if rest.starts_with(b":") {
                Some(1)
            } else {
                None
            };
            if let Some(len) = form {
                let mut body = i + 4 + len;
                while body < b.len() && b[body] == b' ' {
                    body += 1;
                }
                out.push(Label {
                    start: if bold { i - 2 } else { i },
                    body,
                });
            }
        }
        i += 1;
    }
    out
}

fn starts_with_label(t: &str) -> bool {
    t.starts_with("Next:") || t.starts_with("**Next:") || t.starts_with("**Next**:")
}

/// The command's inner span after a `First command:` label at `p`: inside `*…*`, `_…_`, `` `…` ``
/// or `**…**` when it is wrapped, else up to the end of the sentence.
fn command_span(s: &str, p: usize) -> Result<(usize, usize), String> {
    let b = s.as_bytes();
    let mut v = p + "First command:".len();
    while v < b.len() && b[v] == b' ' {
        v += 1;
    }
    if v >= b.len() {
        return Ok((v, v));
    }
    if b[v..].starts_with(b"**") {
        return match s[v + 2..].find("**") {
            Some(k) => Ok((v + 2, v + 2 + k)),
            None => Err("could not find the end of the First command (no closing **)".into()),
        };
    }
    if matches!(b[v], b'*' | b'_' | b'`') {
        let c = b[v];
        for k in v + 1..b.len() {
            let closes =
                b[k] == c && (c == b'`' || (k > v + 1 && b[k - 1] != b' ' && (k + 1 >= b.len() || !b[k + 1].is_ascii_alphanumeric())));
            if closes {
                return Ok((v + 1, k));
            }
        }
        return Err(format!("could not find the end of the First command (no closing {})", c as char));
    }
    Ok((v, sentence_end(s, v).map(|(t, _)| t).unwrap_or(b.len())))
}

fn strip_wrapper(cmd: &str) -> &str {
    let b = cmd.as_bytes();
    if b.len() >= 2 && !cmd.starts_with("**") {
        let (f, l) = (b[0], b[b.len() - 1]);
        if f == l && matches!(f, b'*' | b'_' | b'`') {
            return &cmd[1..cmd.len() - 1];
        }
    }
    cmd
}

fn set_since(s: &str, from: usize, since: &str) -> Result<String, String> {
    let lower = s.to_ascii_lowercase();
    let p = lower[from..]
        .find("resume here")
        .map(|x| x + from)
        .ok_or("--since needs a \"Resume here\" label in the block")?;
    let k = p + "resume here".len();
    if s.as_bytes()[k..].starts_with(b" (") {
        let close = s[k..].find(')').map(|x| x + k).ok_or("unclosed ( after \"Resume here\"")?;
        Ok(format!("{}{}{}", &s[..k + 2], since, &s[close..]))
    } else {
        Ok(format!("{} ({}){}", &s[..k], since, &s[k..]))
    }
}

fn plain(s: &str) -> String {
    collapse_ws(&s.replace("**", "").replace('`', ""))
}

pub fn next(text: &str, a: &NextArgs) -> Res {
    let task = a.task.trim();
    let cmd = strip_wrapper(a.command.trim());
    if task.is_empty() {
        return Err("the next task is empty".into());
    }
    if cmd.is_empty() {
        return Err("--command is empty: say the next session's first command".into());
    }
    let mut doc = Doc::parse(text);
    let block = find_block(&doc, a.at)?;
    let ind = |t: &str| indent_continuations(t, block.cont_indent).join("\n");
    let (task, cmd) = (ind(task), ind(cmd));
    let note = a.note.map(|n| ind(n.trim()));
    let s = doc.lines[block.start..block.end].join("\n");

    let labels = next_labels(&s, block.content_col);
    let (sent_start, sent_end, mut sentence) = match labels.last() {
        Some(l) => {
            let (term, tail_end) = sentence_end(&s, l.body).unwrap_or((s.len(), s.len()));
            let tail = &s[term..tail_end];
            let new = if starts_with_label(&task) {
                let mut n = task.clone();
                if !ends_with_terminal(&n) && tail.starts_with(['.', '?', '!']) {
                    n.push_str(&tail[..1]);
                }
                n
            } else {
                let label = &s[l.start..l.body];
                let mut body = task.clone();
                if tail.starts_with('.') && body.ends_with('.') {
                    body.pop();
                }
                let mut tail = tail.to_string();
                if (label.matches("**").count() + body.matches("**").count() + tail.matches("**").count()) % 2 == 1 {
                    if tail.contains("**") {
                        tail = tail.replacen("**", "", 1);
                    } else {
                        body.push_str("**");
                    }
                }
                format!("{label}{body}{tail}")
            };
            (l.start, tail_end, new)
        }
        None => {
            // "…; next is Task 18." / "Next is Task 19 (…)": a next sentence without a label to rewrite.
            // Appending would leave it standing beside the new one, so refuse and name it.
            if let Some(p) = s.to_ascii_lowercase().find("next is ") {
                let end = sentence_end(&s, p).map(|(_, e)| e).unwrap_or(s.len());
                return Err(format!(
                    "the block has a next sentence without a `Next:` label: {:?}\n  rewrite it with `board edit \"<lead>\" --replace \"<old>\" --with \"**Next: …**\"`, or the whole block with `board resume`",
                    short(&s[p..end], 100)
                ));
            }
            let end = s.trim_end().len();
            let new = if starts_with_label(&task) {
                if ends_with_terminal(&task) {
                    task.clone()
                } else {
                    format!("{task}.")
                }
            } else {
                format!("**Next: {}**.", task.trim_end_matches('.'))
            };
            (end, end, format!(" {new}"))
        }
    };
    if let Some(n) = &note {
        if sentence.starts_with(' ') {
            sentence = format!(" {n}{sentence}");
        } else {
            let sep = if sent_start == 0 || s[..sent_start].ends_with([' ', '\n']) {
                ""
            } else {
                " "
            };
            sentence = format!("{sep}{n} {sentence}");
        }
    }

    // First command: the first one after the Next sentence, else the last one before it.
    let positions: Vec<usize> = s.match_indices("First command:").map(|(p, _)| p).collect();
    let chosen = positions
        .iter()
        .copied()
        .find(|&p| p >= sent_end)
        .or(positions.iter().copied().rfind(|&p| p < sent_start));
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    match chosen {
        Some(p) => {
            let (v0, v1) = command_span(&s, p)?;
            edits.push((v0, v1, cmd.clone()));
            edits.push((sent_start, sent_end, sentence));
        }
        None => {
            let wrapped = if cmd.contains('*') {
                format!("`{cmd}`")
            } else {
                format!("*{cmd}*")
            };
            edits.push((sent_start, sent_end, format!("{sentence} First command: {wrapped}")));
        }
    }
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = s.clone();
    for (st, en, r) in edits {
        out.replace_range(st..en, &r);
    }
    if let Some(since) = a.since {
        out = set_since(&out, block.content_col, since.trim())?;
    }
    doc.splice(block.start, block.end, out.split('\n').map(str::to_string).collect());
    Ok(Outcome {
        text: doc.render(),
        summary: format!("next: {}", short(&plain(&task), 80)),
        ..Default::default()
    })
}

/// What `resume` does with its text.
#[derive(Clone, Copy, PartialEq)]
pub enum ResumeMode {
    /// A full rewrite, refused when it drops more than half of the old block's words.
    Full,
    /// `--replace-all`: a full rewrite that drops as much as it likes.
    ReplaceAll,
    Prepend,
    Append,
}

/// The Resume-here text that `init` writes. It is this tool's own, so the first `resume` may drop it.
const NEW_BOARD: &str = "The board is new.";

/// The words of a text, without the marks and punctuation around them, lowercased.
fn words(s: &str) -> impl Iterator<Item = String> + '_ {
    s.split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
        .filter(|w| !w.is_empty())
}

/// Refuse a full rewrite that keeps less than half of the words of `old`; each new word keeps one old one.
fn guard_drop(old: &str, new: &str, line: usize) -> Result<(), String> {
    let mut have: HashMap<String, usize> = HashMap::new();
    for w in words(new) {
        *have.entry(w).or_default() += 1;
    }
    let (mut total, mut gone, mut chars) = (0, 0, 0);
    for w in words(old) {
        total += 1;
        match have.get_mut(&w) {
            Some(n) if *n > 0 => *n -= 1,
            _ => {
                gone += 1;
                chars += w.chars().count();
            }
        }
    }
    if gone * 2 <= total || old.trim() == NEW_BOARD {
        return Ok(());
    }
    Err(format!(
        "this text drops {gone} of the {total} words ({chars} characters of words) of the Resume-here block at line {}; nothing written\n  add to the block with --prepend or --append, change a phrase with --replace <old> --with <new>, or rewrite it with --replace-all",
        line + 1
    ))
}

pub fn resume(text: &str, at: Option<&str>, body: &str, since: Option<&str>, mode: ResumeMode) -> Res {
    if body.trim().is_empty() {
        return Err("the new Resume-here text is empty".into());
    }
    if loose(body.trim()).starts_with("resume here") {
        return Err("the text starts with its own \"Resume here\" label, and the block keeps its label: pass only the text, and the date with --since".into());
    }
    let mut doc = Doc::parse(text);
    let (start, end, col, cont, label_end) = match resume_at(&doc, at)? {
        ResumeAt::Heading(s, e) => {
            if since.is_some() {
                return Err("--since needs a \"Resume here\" label; this block is the paragraph under the heading".into());
            }
            (s, e, 0, 0, None)
        }
        ResumeAt::Labelled(b) => {
            let s = doc.lines[b.start..b.end].join("\n");
            (b.start, b.end, b.content_col, b.cont_indent, Some(label_end(&s, b.content_col)?))
        }
    };
    let s = doc.lines[start..end].join("\n");
    let (label, old) = s.split_at(label_end.unwrap_or(0));
    let body = indent_continuations(body.trim(), cont).join("\n");
    if mode == ResumeMode::Full {
        guard_drop(old, &body, start)?;
    }
    let head = if label.is_empty() { body.clone() } else { format!("{label} {body}") };
    let mut out = match mode {
        ResumeMode::Full | ResumeMode::ReplaceAll => head,
        ResumeMode::Prepend => {
            let gap = if old.is_empty() || old.starts_with([' ', '\n']) { "" } else { " " };
            format!("{head}{gap}{old}")
        }
        ResumeMode::Append => format!("{} {body}", s.trim_end()),
    };
    if let Some(since) = since {
        out = set_since(&out, col, since.trim())?;
    }
    doc.splice(start, end, out.split('\n').map(str::to_string).collect());
    let verb = match mode {
        ResumeMode::Prepend => "resume: prepended",
        ResumeMode::Append => "resume: appended",
        ResumeMode::Full | ResumeMode::ReplaceAll => "resume:",
    };
    Ok(Outcome {
        text: doc.render(),
        summary: format!("{verb} {}", short(&plain(&body), 80)),
        ..Default::default()
    })
}

/// Byte position just after the `Resume here (…):` label (and its closing `**`) of a block that starts at `col`.
fn label_end(s: &str, col: usize) -> Result<usize, String> {
    let lower = s.to_ascii_lowercase();
    let p = lower[col..]
        .find("resume here")
        .map(|x| x + col)
        .ok_or("the block has no \"Resume here\" label to keep")?;
    let mut k = p + "resume here".len();
    let b = s.as_bytes();
    if b[k..].starts_with(b" (") {
        k = s[k..].find(')').map(|x| x + k + 1).ok_or("unclosed ( after \"Resume here\"")?;
    }
    let colon = s[k..]
        .find(':')
        .map(|x| x + k)
        .filter(|&c| c - k <= 2)
        .ok_or("no ':' after the \"Resume here\" label")?;
    let mut end = colon + 1;
    if b[end..].starts_with(b"**") {
        end += 2;
    }
    Ok(end)
}

/// `resume --replace <old> --with <new>`: each old phrase must occur exactly once in the block, applied in order.
pub fn resume_replace(text: &str, at: Option<&str>, pairs: &[(&str, &str)]) -> Res {
    let mut doc = Doc::parse(text);
    let (start, end) = match resume_at(&doc, at)? {
        ResumeAt::Heading(s, e) => (s, e),
        ResumeAt::Labelled(b) => (b.start, b.end),
    };
    let mut s = doc.lines[start..end].join("\n");
    for (old, new) in pairs {
        if old.is_empty() {
            return Err("--replace is empty".into());
        }
        let n = s.matches(old).count();
        if n != 1 {
            return Err(format!(
                "{old:?} occurs {n} times in the Resume-here block at line {}; it must occur exactly once. The block:\n{s}",
                start + 1
            ));
        }
        s = s.replacen(old, new, 1);
    }
    doc.splice(start, end, s.split('\n').map(str::to_string).collect());
    Ok(Outcome {
        text: doc.render(),
        summary: format!("resume: {} phrase(s) replaced", pairs.len()),
        ..Default::default()
    })
}

enum ResumeAt {
    /// The paragraph under a `## Resume here` heading: lines start..end, no label.
    Heading(usize, usize),
    Labelled(Block),
}

fn resume_at(doc: &Doc, at: Option<&str>) -> Result<ResumeAt, String> {
    if at.is_none() {
        // The paragraph under a `## Resume here` heading is a block too, unless it is a labelled block itself.
        let mut cands: Vec<(usize, String)> = doc
            .blocks()
            .into_iter()
            .filter(|(_, t)| loose(t).starts_with("resume here"))
            .map(|(b, t)| (b.start, t))
            .collect();
        let heads: Vec<(usize, usize)> = doc
            .headings()
            .iter()
            .filter(|h| loose(&h.text).starts_with("resume here"))
            .filter_map(|h| intro_of(doc, h))
            .filter(|(s, _)| !cands.iter().any(|(c, _)| c == s))
            .collect();
        cands.extend(heads.iter().map(|&(s, e)| (s, doc.lines[s..e].join(" "))));
        cands.sort_by_key(|c| c.0);
        match heads.as_slice() {
            [] => {}
            [(s, e)] if cands.len() == 1 => return Ok(ResumeAt::Heading(*s, *e)),
            _ => {
                return Err(format!(
                    "{} blocks start with \"Resume here\":\n{}\nname one with --at <leading text>",
                    cands.len(),
                    cands.iter().map(|(s, t)| describe(*s, t)).collect::<Vec<_>>().join("\n")
                ));
            }
        }
    }
    find_block(doc, at).map(ResumeAt::Labelled)
}

/// A new board: the labelled Resume-here block, an empty Open section, then one empty section for each of `sections`.
/// Each heading gets the checks of the `section` verb: `#` trimmed, spaces collapsed, no empty heading, no heading
/// that an earlier one (or Board, Now, Open) already starts with.
pub fn init(title: &str, date: &str, sections: &[String]) -> Result<String, String> {
    let mut out = format!(
        "# Board\n\nEverything open in {title}, in one place. An item leaves when it is done; a new one arrives with its source.\n\n\
         ## Now\n\n- **Resume here ({date}):** {NEW_BOARD}\n\n\
         ## Open\n"
    );
    let mut seen = vec![loose("Board"), loose("Now"), loose("Open")];
    for h in sections {
        let h = collapse_ws(h.trim_start_matches('#'));
        if h.is_empty() {
            return Err("a --section heading is empty".into());
        }
        let l = loose(&h);
        if let Some(e) = seen.iter().find(|e| e.starts_with(&l)) {
            return Err(format!("--section {h:?}: a heading starting with it exists already ({e:?})"));
        }
        seen.push(l);
        out.push_str(&format!("\n## {h}\n"));
    }
    Ok(out)
}

// ---------- add ----------

struct Style {
    indent: usize,
    marker: String,
    checkbox: bool,
    cont: usize,
}

const DEFAULT_STYLE: Style = Style {
    indent: 0,
    marker: String::new(),
    checkbox: false,
    cont: 2,
};

fn bump(marker: &str) -> String {
    let (num, suf) = marker.split_at(marker.len() - 1);
    match (num.parse::<u64>(), suf) {
        (Ok(n), "." | ")") => format!("{}{}", n + 1, suf),
        _ => marker.to_string(),
    }
}

fn style_of(doc: &Doc, it: &Item, bump_number: bool) -> Style {
    let b = &it.bullet;
    Style {
        indent: b.indent,
        marker: if bump_number { bump(&b.marker) } else { b.marker.clone() },
        checkbox: b.checkbox.is_some(),
        cont: doc.cont_indent(it),
    }
}

fn render_item(style: &Style, text: &str) -> Vec<String> {
    let marker = if style.marker.is_empty() { "-" } else { &style.marker };
    let mut lines = indent_continuations(text, style.cont);
    lines[0] = format!(
        "{}{} {}{}",
        " ".repeat(style.indent),
        marker,
        if style.checkbox { "[ ] " } else { "" },
        lines[0]
    );
    lines
}

/// Top-level items of the lines `lo..hi`.
fn items_in(doc: &Doc, lo: usize, hi: usize) -> Vec<Item> {
    let its: Vec<Item> = doc.items().into_iter().filter(|i| i.start >= lo && i.start < hi).collect();
    let min = its.iter().map(|i| i.bullet.indent).min().unwrap_or(0);
    its.into_iter().filter(|i| i.bullet.indent == min).collect()
}

/// Insert rendered item lines at the end of the section `h` opens (just above the next heading of
/// the same or a higher level), matching the section's blank-line layout.
fn insert_at_end(doc: &mut Doc, h: &Heading, text: &str, group: bool) {
    let tops = items_in(doc, h.line + 1, doc.section_end(h));
    let style = tops.last().map(|it| style_of(doc, it, true)).unwrap_or(DEFAULT_STYLE);
    insert_lines_at_end(doc, h, render_item(&style, text), group);
}

/// `insert_at_end` for lines that are already rendered.
fn insert_lines_at_end(doc: &mut Doc, h: &Heading, mut lines: Vec<String>, group: bool) {
    let end = doc.section_end(h);
    let last = (h.line + 1..end).rev().find(|&i| !doc.is_blank(i));
    let pos = match last {
        None => {
            if doc.blank_after_headings() || group {
                lines.insert(0, String::new());
            }
            h.line + 1
        }
        Some(l) => {
            let in_item = doc.items().iter().any(|it| it.start <= l && l < it.end);
            if group || (!in_item && doc.blank_after_headings()) {
                lines.insert(0, String::new());
            }
            l + 1
        }
    };
    if pos < doc.lines.len() && !doc.is_blank(pos) {
        lines.push(String::new());
    }
    doc.splice(pos, pos, lines);
}

pub fn add(text: &str, a: &AddArgs) -> Res {
    let src = a.source.trim();
    if src.is_empty() {
        return Err("an item needs its source: --source \"<task/review>\" (a new item arrives with its source so it can be traced)".into());
    }
    let body = a.text.trim();
    if body.is_empty() {
        return Err("the item text is empty".into());
    }
    let mut item = body.to_string();
    if !ends_with_terminal(&item) {
        item.push('.');
    }
    item.push(' ');
    item.push_str(src);
    if !ends_with_terminal(src) {
        item.push('.');
    }
    let mut doc = Doc::parse(text);
    let section = match a.section {
        Some(q) => Some(find_section(&doc, q)?),
        None => None,
    };
    let place;
    match a.at {
        Where::Before(lead) | Where::After(lead) => {
            let it = find_anchor(&doc, lead)?;
            if let Some(h) = &section
                && !(it.start > h.line && it.start < doc.section_end(h))
            {
                return Err(format!("{lead:?} (line {}) is not in section {:?}", it.start + 1, h.text));
            }
            let before = matches!(a.at, Where::Before(_));
            let mut lines = render_item(&style_of(&doc, &it, !before), &item);
            if before {
                if a.group {
                    lines.push(String::new());
                }
                doc.splice(it.start, it.start, lines);
            } else {
                if a.group {
                    lines.insert(0, String::new());
                }
                doc.splice(it.end, it.end, lines);
            }
            place = format!("{} line {}", if before { "before" } else { "after" }, it.start + 1);
        }
        Where::End | Where::First => {
            let h = section.ok_or("say where the item goes: --section <heading>, or --before/--after <leading text>")?;
            let first = if matches!(a.at, Where::First) {
                let direct_end = doc
                    .headings()
                    .into_iter()
                    .find(|o| o.line > h.line)
                    .map(|o| o.line)
                    .unwrap_or(doc.lines.len());
                items_in(&doc, h.line + 1, direct_end).into_iter().next()
            } else {
                None
            };
            match first {
                Some(it) => {
                    let mut lines = render_item(&style_of(&doc, &it, false), &item);
                    if a.group {
                        lines.push(String::new());
                    }
                    doc.splice(it.start, it.start, lines);
                    place = format!("top of {:?}", h.text);
                }
                None => {
                    insert_at_end(&mut doc, &h, &item, a.group);
                    place = format!("end of {:?}", h.text);
                }
            }
        }
    }
    Ok(Outcome {
        text: doc.render(),
        summary: format!("add ({place}): {}", short(&plain(body), 70)),
        ..Default::default()
    })
}

// ---------- section ----------

pub enum SectionAt<'a> {
    Before(&'a str),
    After(&'a str),
}

pub struct SectionArgs<'a> {
    pub heading: &'a str,
    pub at: SectionAt<'a>,
    pub intro: Option<&'a str>,
}

/// Insert a new heading (at the level of the one it is placed beside), after the last content line
/// above the boundary, with the board's own blank-line layout around it.
pub fn section(text: &str, a: &SectionArgs) -> Res {
    let title = collapse_ws(a.heading.trim_start_matches('#'));
    if title.is_empty() {
        return Err("the new heading is empty".into());
    }
    let mut doc = Doc::parse(text);
    let hs = doc.headings();
    let (q, after) = match a.at {
        SectionAt::Before(q) => (q, false),
        SectionAt::After(q) => (q, true),
    };
    let anchor = find_section(&doc, q)?;
    if let Some(h) = hs.iter().find(|h| loose(&h.text).starts_with(&loose(&title))) {
        return Err(format!(
            "a heading starting with {title:?} exists already:\n{}",
            list_headings(&[h])
        ));
    }
    let boundary = if after { doc.section_end(&anchor) } else { anchor.line };
    let pos = (0..boundary).rev().find(|&i| !doc.is_blank(i)).map_or(0, |i| i + 1);
    let blank = doc.blank_after_headings();
    let mut block = Vec::new();
    if pos > 0 {
        block.push(String::new());
    }
    block.push(format!("{} {title}", "#".repeat(anchor.level)));
    if let Some(intro) = a.intro.map(str::trim).filter(|s| !s.is_empty()) {
        if blank {
            block.push(String::new());
        }
        block.extend(intro.split('\n').map(str::to_string));
    }
    if pos < doc.lines.len() && !doc.is_blank(pos) {
        block.push(String::new());
    }
    doc.splice(pos, pos, block);
    Ok(Outcome {
        text: doc.render(),
        summary: format!(
            "section ({} {:?}): {}",
            if after { "after" } else { "before" },
            anchor.text,
            short(&title, 70)
        ),
        ..Default::default()
    })
}

/// The plain paragraph directly under a heading, as its (start, end) lines.
fn intro_of(doc: &Doc, h: &Heading) -> Option<(usize, usize)> {
    doc.paragraphs()
        .into_iter()
        .find(|&(s, _)| s > h.line && (h.line + 1..s).all(|i| doc.is_blank(i)))
}

/// Rewrite the plain paragraph directly under a heading (the intro `section --intro` writes).
pub fn section_intro(text: &str, heading: &str, new_text: &str) -> Res {
    if new_text.trim().is_empty() {
        return Err("--as is empty".into());
    }
    let mut doc = Doc::parse(text);
    let h = find_section(&doc, heading)?;
    let Some((s, e)) = intro_of(&doc, &h) else {
        return Err(format!("no intro paragraph directly under line {}: {}", h.line + 1, h.text));
    };
    doc.splice(s, e, new_text.trim().split('\n').map(str::to_string).collect());
    Ok(Outcome {
        text: doc.render(),
        summary: format!("section-intro: line {} \"{}\"", s + 1, short(&h.text, 60)),
        name: Some(h.text.clone()),
    })
}

// ---------- close / edit ----------

fn tick(line: &str, b: &Bullet) -> String {
    let p = b.indent.min(line.len());
    match line[p..].find("[ ]") {
        Some(k) => format!("{}[x]{}", &line[..p + k], &line[p + k + 3..]),
        None => line.to_string(),
    }
}

fn rewrite_item(doc: &mut Doc, it: &Item, new_text: &str, ticked: bool) {
    let first = &doc.lines[it.start];
    let mut prefix = first[..it.bullet.content_col].to_string();
    if ticked {
        prefix = tick(&prefix, &it.bullet);
    }
    if !prefix.ends_with(' ') {
        prefix.push(' ');
    }
    let mut lines = indent_continuations(new_text, doc.cont_indent(it));
    lines[0] = format!("{prefix}{}", lines[0]);
    doc.splice(it.start, it.end, lines);
}

fn delete_item(doc: &mut Doc, it: &Item) {
    let (s, e) = (it.start, it.end);
    let blank_before = s > 0 && doc.is_blank(s - 1);
    let blank_after = e < doc.lines.len() && doc.is_blank(e);
    doc.splice(s, e, Vec::new());
    if blank_before && (blank_after || s == doc.lines.len()) {
        doc.lines.remove(s - 1);
    }
}

fn is_closed(it: &Item, text: &str) -> bool {
    it.bullet.checkbox == Some(true) || text.starts_with("~~")
}

pub fn close(text: &str, a: &CloseArgs) -> Res {
    if a.as_text.is_some() && (a.why.is_some() || a.delete) {
        return Err("--as replaces the item's text; it does not combine with --why or --delete".into());
    }
    let mut doc = Doc::parse(text);
    let it = find_item(&doc, a.lead)?;
    let t = doc.item_text(&it);
    if is_closed(&it, &t) && !a.delete {
        return Err(format!("already closed:\n{}", describe(it.start, &t)));
    }
    let name = item_name(&t);
    let checkbox = it.bullet.checkbox.is_some();

    // An ask item keeps its moment and question, struck as `asked` strikes it.
    if let (Some(w), None, false, Some(_)) = (a.why, a.as_text, a.delete, ask_question(&t)) {
        let w = w.trim();
        let stop = if ends_with_terminal(w) { "" } else { "." };
        let first = tick(&doc.lines[it.start], &it.bullet);
        doc.lines[it.start] = first;
        doc.lines[it.start].insert_str(it.bullet.content_col, "~~");
        let last = it.end - 1;
        doc.lines[last] = format!("{}~~ — closed {}: {w}{stop}", doc.lines[last].trim_end(), a.date);
        return Ok(Outcome {
            text: doc.render(),
            summary: format!("close: line {} \"{}\"", it.start + 1, short(&name, 60)),
            name: Some(name),
        });
    }

    let summary = if a.delete || (!checkbox && a.why.is_none() && a.as_text.is_none()) {
        delete_item(&mut doc, &it);
        format!(
            "close: removed line {} \"{}\"{}",
            it.start + 1,
            short(&name, 60),
            a.why.map(|w| format!(" — {}", w.trim())).unwrap_or_default()
        )
    } else {
        let new_text = match (a.as_text, a.why) {
            (Some(x), _) if checkbox => strip_checkbox(x.trim()).to_string(),
            (Some(x), _) => x.trim().to_string(),
            (None, Some(w)) if checkbox => format!("~~{name}~~ — {}", w.trim()),
            (None, Some(w)) => format!("**Closed {} — {name}.** {}", a.date, w.trim()),
            (None, None) => doc.lines[it.start..it.end].join("\n")[it.bullet.content_col..].to_string(),
        };
        if a.as_text.is_none() && a.why.is_none() {
            let first = tick(&doc.lines[it.start], &it.bullet);
            doc.lines[it.start] = first;
        } else {
            rewrite_item(&mut doc, &it, &new_text, checkbox);
        }
        format!("close: line {} \"{}\"", it.start + 1, short(&name, 60))
    };
    Ok(Outcome {
        text: doc.render(),
        summary,
        name: Some(name),
    })
}

pub fn edit(text: &str, lead: &str, op: EditOp) -> Res {
    let mut doc = Doc::parse(text);
    let it = find_item(&doc, lead)?;
    let name = item_name(&doc.item_text(&it));
    match op {
        EditOp::As(t) => {
            if t.trim().is_empty() {
                return Err("--as is empty; use `board close --delete` to remove an item".into());
            }
            rewrite_item(&mut doc, &it, t.trim(), false);
        }
        EditOp::Replace(old, new) => {
            if old.is_empty() {
                return Err("--replace is empty".into());
            }
            let s = doc.lines[it.start..it.end].join("\n");
            let n = s.matches(old).count();
            if n != 1 {
                return Err(format!(
                    "{old:?} occurs {n} times in the item at line {}; it must occur exactly once",
                    it.start + 1
                ));
            }
            let out = s.replacen(old, new, 1);
            doc.splice(it.start, it.end, out.split('\n').map(str::to_string).collect());
        }
        EditOp::Append(t) => {
            if t.trim().is_empty() {
                return Err("--append is empty".into());
            }
            append_to(&mut doc, &it, t);
        }
    }
    // `commit` names the item as the board now reads it, as it names the same change made by hand.
    let now = doc.items().into_iter().find(|i| i.start == it.start).map_or_else(|| name.clone(), |i| item_name(&doc.item_text(&i)));
    Ok(Outcome {
        text: doc.render(),
        summary: format!("edit: line {} \"{}\"", it.start + 1, short(&name, 60)),
        name: Some(now),
    })
}

fn append_to(doc: &mut Doc, it: &Item, t: &str) {
    let cont = doc.cont_indent(it);
    let last = it.end - 1;
    let mut lines = indent_continuations(t.trim(), cont);
    let joined = format!("{} {}", doc.lines[last].trim_end(), lines.remove(0));
    doc.lines[last] = joined;
    doc.splice(last + 1, last + 1, lines);
}

// ---------- items / append ----------

/// A section's top-level items in board order, its subsections' included (to the next heading of its level).
fn section_items(doc: &Doc, heading: &str) -> Result<(Heading, Vec<Item>), String> {
    let h = find_section(doc, heading)?;
    let its = items_in(doc, h.line + 1, doc.section_end(&h));
    Ok((h, its))
}

/// One top-level item: its first line's number in the file, its text on one line (marks kept), and its lines as written.
#[derive(Debug)]
pub struct Row {
    pub line: usize,
    pub text: String,
    pub raw: String,
}

/// The section's top-level items in board order; item n is `[n - 1]`.
pub fn items(text: &str, heading: &str) -> Result<Vec<Row>, String> {
    let doc = Doc::parse(text);
    let (_, its) = section_items(&doc, heading)?;
    Ok(its
        .iter()
        .map(|i| Row { line: i.start + 1, text: doc.item_text(i), raw: doc.lines[i.start..i.end].join("\n") })
        .collect())
}

/// `board move`: the item's lines, untouched, go to the end of another section.
pub fn move_item(text: &str, lead: &str, section: &str) -> Res {
    let mut doc = Doc::parse(text);
    let it = find_item(&doc, lead)?;
    if let Some(p) = doc.items().into_iter().find(|p| p.start < it.start && it.start < p.end) {
        return Err(format!("{lead:?} is nested in the item at line {}; move that item", p.start + 1));
    }
    let name = item_name(&doc.item_text(&it));
    let lines = doc.lines[it.start..it.end].to_vec();
    delete_item(&mut doc, &it);
    let h = find_section(&doc, section)?;
    insert_lines_at_end(&mut doc, &h, lines, false);
    Ok(Outcome {
        text: doc.render(),
        summary: format!("move: line {} \"{}\" to the end of {:?}", it.start + 1, short(&name, 60), h.text),
        name: Some(name),
    })
}

/// `board append --stdin`: each `<n>\t<text>` line appends text to item n of the section, as `edit --append`
/// does. Every line is checked before any is applied, so a bad one refuses the whole run.
pub fn append(text: &str, heading: &str, input: &str) -> Res {
    let mut doc = Doc::parse(text);
    let (h, its) = section_items(&doc, heading)?;
    let mut ops = Vec::new();
    for (k, line) in input.lines().enumerate() {
        let bad = |why: String| format!("stdin line {}: {why}; nothing written", k + 1);
        let (n, t) = line.split_once('\t').ok_or_else(|| bad(format!("not `<n>\\t<text>`: {line:?}")))?;
        let n: usize = n.trim().parse().map_err(|_| bad(format!("{n:?} is not an item number")))?;
        if n == 0 || n > its.len() {
            return Err(bad(format!("no item {n}: {:?} has {} items", h.text, its.len())));
        }
        if t.trim().is_empty() {
            return Err(bad(format!("no text for item {n}")));
        }
        ops.push((n, t));
    }
    if ops.is_empty() {
        return Err("no `<n>\\t<text>` lines on stdin; nothing written".into());
    }
    // A tab-separated line holds no newline, so an append adds no line and every item keeps its place.
    for (n, t) in &ops {
        append_to(&mut doc, &its[n - 1], t);
    }
    let s = if ops.len() == 1 { "" } else { "s" };
    Ok(Outcome { text: doc.render(), summary: format!("append: {} item{s} of {:?}", ops.len(), h.text), name: Some(h.text.clone()) })
}

// ---------- ask / asked ----------

fn ask_heading(doc: &Doc) -> Option<Heading> {
    doc.headings().into_iter().find(|h| loose(&h.text).starts_with("ask the owner"))
}

pub fn ask(text: &str, question: &str, when: &str) -> Res {
    let q = question.trim();
    let w = when.trim().trim_matches('*').trim();
    if q.is_empty() || w.is_empty() {
        return Err("a trigger needs both the question and --when <moment>".into());
    }
    let mut item = format!("**{w}** → {q}");
    if !ends_with_terminal(q) {
        item.push('.');
    }
    let mut doc = Doc::parse(text);
    let summary = format!("ask: {} → {}", short(w, 50), short(q, 50));
    if let Some(h) = ask_heading(&doc) {
        insert_at_end(&mut doc, &h, &item, false);
        return Ok(Outcome {
            text: doc.render(),
            summary,
            name: Some(title(&item)),
        });
    }
    let blank = doc.blank_after_headings();
    let mut block = vec![format!("## {ASK_HEADING}")];
    if blank {
        block.push(String::new());
    }
    block.extend(ASK_INTRO.iter().map(|s| s.to_string()));
    if blank {
        block.push(String::new());
    }
    block.extend(render_item(&DEFAULT_STYLE, &item));
    let at = doc
        .headings()
        .into_iter()
        .find(|h| h.level == 2 && loose(&h.text).starts_with("next"));
    match at {
        Some(h) => {
            block.push(String::new());
            doc.splice(h.line, h.line, block);
        }
        None => {
            if doc.lines.last().is_some_and(|l| !l.trim().is_empty()) {
                doc.lines.push(String::new());
            }
            doc.lines.extend(block);
            doc.trailing_newline = true;
        }
    }
    Ok(Outcome {
        text: doc.render(),
        summary: format!("{summary} (new section \"{ASK_HEADING}\")"),
        name: Some(title(&item)),
    })
}

struct Trigger {
    item: Item,
    text: String,
    open: bool,
}

fn triggers(doc: &Doc) -> Result<Vec<Trigger>, String> {
    let h = ask_heading(doc).ok_or(format!(
        "no \"{ASK_HEADING}\" section in this board; `board ask \"<question>\" --when \"<moment>\"` creates it"
    ))?;
    let end = doc.section_end(&h);
    Ok(items_in(doc, h.line + 1, end)
        .into_iter()
        .map(|it| {
            let text = doc.item_text(&it);
            let open = !is_closed(&it, &text);
            Trigger { item: it, text, open }
        })
        .collect())
}

pub fn open_triggers(text: &str) -> Result<Vec<String>, String> {
    let doc = Doc::parse(text);
    Ok(triggers(&doc)?.into_iter().filter(|t| t.open).map(|t| t.text).collect())
}

fn numbered(ts: &[&Trigger]) -> String {
    ts.iter()
        .enumerate()
        .map(|(k, t)| format!("  {}. {}", k + 1, short(&t.text, 100)))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn asked(text: &str, a: &AskedArgs) -> Res {
    let ruling = a.ruling.trim();
    if ruling.is_empty() {
        return Err("--ruling is empty".into());
    }
    let mut doc = Doc::parse(text);
    let all = triggers(&doc)?;
    let open: Vec<&Trigger> = all.iter().filter(|t| t.open).collect();
    let id = a.id.trim();
    let target: &Trigger = if !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit()) {
        let n: usize = id.parse().map_err(|_| format!("bad trigger number {id}"))?;
        if n == 0 || n > open.len() {
            return Err(format!("there are {} open triggers:\n{}", open.len(), numbered(&open)));
        }
        open[n - 1]
    } else {
        let texts: Vec<String> = open.iter().map(|t| t.text.clone()).collect();
        match match_lead(&texts, id) {
            Found::One(k) => open[k],
            Found::Many(ks) => {
                return Err(format!(
                    "{id:?} matches {} triggers; give more of it or a number:\n{}",
                    ks.len(),
                    numbered(&ks.iter().map(|&k| open[k]).collect::<Vec<_>>())
                ));
            }
            Found::None(_) => {
                let toks: Vec<&Trigger> = open.iter().copied().filter(|t| has_token(&t.text, id)).collect();
                match toks.len() {
                    1 => toks[0],
                    0 => {
                        let struck: Vec<&Trigger> = all
                            .iter()
                            .filter(|t| !t.open && (has_token(&t.text, id) || loose(&t.text).starts_with(&loose(id))))
                            .collect();
                        if let Some(s) = struck.first() {
                            return Err(format!(
                                "{id:?} names a trigger that is already struck (already asked):\n{}",
                                describe(s.item.start, &s.text)
                            ));
                        }
                        return Err(format!(
                            "no open trigger starts with or names {id:?}; open triggers:\n{}",
                            numbered(&open)
                        ));
                    }
                    n => {
                        return Err(format!(
                            "{id:?} matches {n} triggers; give more of it or a number:\n{}",
                            numbered(&toks)
                        ));
                    }
                }
            }
        }
    };
    let it = target.item.clone();
    let how = a.how.map(str::trim).filter(|h| !h.is_empty()).unwrap_or("answered");
    let mut suffix = format!(" — {how} {} (ruling {ruling})", a.date);
    match a.answer.map(str::trim).filter(|s| !s.is_empty()) {
        Some(ans) => {
            suffix.push_str(": ");
            suffix.push_str(ans);
            if !ends_with_terminal(ans) {
                suffix.push('.');
            }
        }
        None => suffix.push('.'),
    }
    match a.title.map(str::trim).filter(|s| !s.is_empty()) {
        Some(t) => rewrite_item(&mut doc, &it, &format!("~~{t}~~{suffix}"), false),
        None => {
            let col = it.bullet.content_col;
            doc.lines[it.start].insert_str(col, "~~");
            let last = it.end - 1;
            let l = format!("{}~~{suffix}", doc.lines[last].trim_end());
            doc.lines[last] = l;
        }
    }
    Ok(Outcome {
        text: doc.render(),
        summary: format!("asked: {} (ruling {ruling})", short(&plain(&title(&target.text)), 70)),
        name: Some(title(&target.text)),
    })
}

// ---------- commit message ----------

struct Sum {
    text: String,
    closed: bool,
    in_ask: bool,
}

fn sum_items(doc: &Doc, skip: Option<&Block>) -> Vec<Sum> {
    let ask = ask_heading(doc);
    doc.items()
        .into_iter()
        .filter(|it| skip.is_none_or(|b| it.end <= b.start || it.start >= b.end))
        .map(|it| {
            let text = doc.item_text(&it);
            let closed = is_closed(&it, &text) || text.starts_with("**Closed");
            let in_ask = ask.as_ref().is_some_and(|h| it.start > h.line && it.start < doc.section_end(h));
            Sum { text, closed, in_ask }
        })
        .collect()
}

fn next_sentence_plain(block_text: &str) -> Option<String> {
    let l = next_labels(block_text, 0).pop()?;
    let end = sentence_end(block_text, l.body).map(|(t, _)| t).unwrap_or(block_text.len());
    Some(plain(&block_text[l.body..end]))
}

/// An item's own identifier: a leading `(re-walk 1)`. Rewording the item keeps it.
fn tag(text: &str) -> Option<String> {
    let t = loose(text);
    if !t.starts_with('(') {
        return None;
    }
    let end = t.find(')')?;
    Some(t[..=end].to_string())
}

/// The order of the parts of a commit subject.
const VERBS: [&str; 11] = ["next", "section", "add", "edit", "close", "ask", "asked", "move", "intro", "append", "remap"];

/// A one-line commit subject from the board's old and new text, for a change that no verb recorded (a hand edit).
pub fn summarize(old: &str, new: &str) -> String {
    let (od, nd) = (Doc::parse(old), Doc::parse(new));
    let (ob, nb) = (find_block(&od, None).ok(), find_block(&nd, None).ok());
    let ot = ob.as_ref().map(|b| od.lines[b.start..b.end].join("\n"));
    let nt = nb.as_ref().map(|b| nd.lines[b.start..b.end].join("\n"));
    let mut by: Vec<(&str, Vec<String>)> = VERBS.iter().map(|v| (*v, Vec::new())).collect();
    let mut push = |verb: &str, name: String| by.iter_mut().find(|(v, _)| *v == verb).unwrap().1.push(name);
    if ot != nt
        && let Some(t) = &nt
    {
        push("next", next_sentence_plain(t).unwrap_or_else(|| "Resume here rewritten".into()));
    }
    let old_heads: Vec<String> = od.headings().iter().map(|h| h.text.clone()).collect();
    for h in nd.headings() {
        if !old_heads.contains(&h.text) && ask_heading(&nd).is_none_or(|a| a.line != h.line) {
            push("section", h.text);
        }
    }
    let (oi, ni) = (sum_items(&od, ob.as_ref()), sum_items(&nd, nb.as_ref()));
    let mut count: HashMap<&str, i32> = HashMap::new();
    for s in &ni {
        *count.entry(&s.text).or_default() += 1;
    }
    let mut removed = Vec::new();
    for s in &oi {
        match count.get_mut(s.text.as_str()) {
            Some(c) if *c > 0 => *c -= 1,
            _ => removed.push(s),
        }
    }
    let mut count: HashMap<&str, i32> = HashMap::new();
    for s in &oi {
        *count.entry(&s.text).or_default() += 1;
    }
    let mut added: Vec<(&Sum, bool)> = Vec::new();
    for s in &ni {
        match count.get_mut(s.text.as_str()) {
            Some(c) if *c > 0 => *c -= 1,
            _ => added.push((s, false)),
        }
    }
    for r in removed {
        let rt = loose(&title(&r.text));
        let rhead: String = loose(&r.text).chars().take(24).collect();
        let rtag = tag(&r.text);
        let pair = added.iter_mut().find(|(a, used)| {
            !*used
                && ((rt.chars().count() >= 6 && loose(&a.text).contains(&rt))
                    || loose(&a.text).chars().take(24).collect::<String>() == rhead
                    || (rtag.is_some() && tag(&a.text) == rtag))
        });
        match pair {
            Some((a, used)) => {
                *used = true;
                if a.closed && !r.closed {
                    push(if a.in_ask { "asked" } else { "close" }, title(&r.text));
                } else {
                    push("edit", title(&a.text));
                }
            }
            None => push("close", title(&r.text)),
        }
    }
    for (a, used) in &added {
        if !*used {
            push(if a.in_ask { "ask" } else { "add" }, title(&a.text));
        }
    }
    render(&by)
}

/// The subject line from each verb's names: `board: add "A"; close 2 items`.
fn render(by: &[(&str, Vec<String>)]) -> String {
    let parts: Vec<String> = by
        .iter()
        .filter(|(_, ns)| !ns.is_empty())
        .map(|(v, ns)| match (*v, ns.len()) {
            ("next", _) => format!("next {}", ns[0]),
            (v, 1) => format!("{v} \"{}\"", short(&plain(&ns[0]), 50)),
            (v, n) => format!("{v} {n} items"),
        })
        .collect();
    if parts.is_empty() {
        "board: update".into()
    } else {
        short(&format!("board: {}", parts.join("; ")), 120)
    }
}

/// The subject line from the ops that `board` verbs recorded (`ops.rs`), in the order of `VERBS`.
pub fn summarize_ops(ops: &[(String, String)]) -> String {
    let mut by: Vec<(&str, Vec<String>)> = VERBS.iter().map(|v| (*v, Vec::new())).collect();
    for (verb, name) in ops {
        match by.iter_mut().find(|(v, _)| *v == verb.as_str()) {
            Some((_, ns)) => ns.push(if verb == "next" { plain(name) } else { name.clone() }),
            None => by.push((verb.as_str(), vec![name.clone()])),
        }
    }
    render(&by)
}
