//! The board as lines: headings, list items (multi-line, possibly nested) and paragraphs.
//! Everything here is literal byte scanning — no regexes — so `**`, backticks, `|` and `—`
//! mean only what they mean in Markdown.

#[derive(Clone, Debug, PartialEq)]
pub struct Doc {
    pub lines: Vec<String>,
    pub trailing_newline: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bullet {
    /// Leading spaces (a tab counts as 4).
    pub indent: usize,
    /// The marker as written: `-`, `*`, `+`, `12.`, `3)`.
    pub marker: String,
    /// `Some(false)` for `[ ]`, `Some(true)` for `[x]`/`[X]`.
    pub checkbox: Option<bool>,
    /// Byte offset in the line where the item's own text starts (after marker and checkbox).
    pub content_col: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub start: usize,
    /// Exclusive.
    pub end: usize,
    pub bullet: Bullet,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Heading {
    pub line: usize,
    pub level: usize,
    pub text: String,
}

/// A run of lines that `next`/`resume` can rewrite: a list item or a plain paragraph.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub start: usize,
    pub end: usize,
    /// Byte offset in the first line where the text starts.
    pub content_col: usize,
    /// Indent for continuation lines written into this block.
    pub cont_indent: usize,
}

pub fn parse_bullet(line: &str) -> Option<Bullet> {
    let b = line.as_bytes();
    let mut i = 0;
    let mut indent = 0;
    while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
        indent += if b[i] == b'\t' { 4 } else { 1 };
        i += 1;
    }
    let start = i;
    if i < b.len() && matches!(b[i], b'-' | b'*' | b'+') {
        i += 1;
    } else {
        let d0 = i;
        while i < b.len() && b[i].is_ascii_digit() && i - d0 < 9 {
            i += 1;
        }
        if i == d0 || i >= b.len() || !(b[i] == b'.' || b[i] == b')') {
            return None;
        }
        i += 1;
    }
    if i < b.len() && b[i] != b' ' {
        return None;
    }
    let marker = line[start..i].to_string();
    // A thematic break written with spaces ("- - -", "* * *") is not an item.
    if marker.len() == 1
        && line[start..].replace(' ', "").bytes().all(|c| c == marker.as_bytes()[0])
        && line[start..].replace(' ', "").len() >= 3
    {
        return None;
    }
    if i < b.len() {
        i += 1;
    }
    let mut checkbox = None;
    let rest = &line[i..];
    for (pat, val) in [("[ ]", false), ("[x]", true), ("[X]", true)] {
        if rest == pat || rest.starts_with(&format!("{pat} ")) {
            checkbox = Some(val);
            i = (i + pat.len() + 1).min(line.len());
            break;
        }
    }
    Some(Bullet {
        indent,
        marker,
        checkbox,
        content_col: i,
    })
}

pub fn parse_heading(line: &str) -> Option<(usize, String)> {
    let t = line.trim_start_matches(' ');
    if line.len() - t.len() > 3 {
        return None;
    }
    let level = t.bytes().take_while(|&c| c == b'#').count();
    if level == 0 || level > 6 {
        return None;
    }
    let rest = &t[level..];
    if !(rest.is_empty() || rest.starts_with(' ')) {
        return None;
    }
    Some((level, rest.trim().trim_end_matches('#').trim().to_string()))
}

fn is_fence(line: &str) -> bool {
    let t = line.trim_start_matches(' ');
    // A backtick fence's info string holds no backtick: "```` ```files ````" is inline code.
    let backticks = t.starts_with("```") && !t.trim_start_matches('`').contains('`');
    line.len() - t.len() <= 3 && (backticks || t.starts_with("~~~"))
}

pub fn leading_spaces(line: &str) -> usize {
    line.bytes().take_while(|&c| c == b' ').count()
}

pub fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The forgiving form used when an exact prefix finds nothing: emphasis, strike and code marks
/// dropped, whitespace collapsed, lowercased.
pub fn loose(s: &str) -> String {
    let stripped: String = s.chars().filter(|c| !matches!(c, '*' | '~' | '`')).collect();
    collapse_ws(&stripped).to_lowercase()
}

/// A lead typed with its bullet (`- [ ] Send the…`) matches as if typed without it.
pub fn strip_bullet(lead: &str) -> &str {
    match parse_bullet(lead) {
        Some(b) if b.indent == 0 => &lead[b.content_col..],
        _ => ["[ ] ", "[x] ", "[X] "].iter().find_map(|p| lead.strip_prefix(p)).unwrap_or(lead),
    }
}

/// `strip_bullet`, only when a checkbox is what it removes (a numbered or plain marker stays).
pub fn strip_checkbox(text: &str) -> &str {
    match parse_bullet(text) {
        Some(b) if b.checkbox.is_none() => text,
        _ => strip_bullet(text),
    }
}

impl Doc {
    pub fn parse(text: &str) -> Doc {
        let trailing_newline = text.ends_with('\n');
        let body = if trailing_newline { &text[..text.len() - 1] } else { text };
        let lines = if text.is_empty() {
            Vec::new()
        } else {
            body.split('\n').map(str::to_string).collect()
        };
        Doc { lines, trailing_newline }
    }

    pub fn render(&self) -> String {
        let mut s = self.lines.join("\n");
        if self.trailing_newline {
            s.push('\n');
        }
        s
    }

    /// true for fence lines and every line between them.
    pub fn fenced(&self) -> Vec<bool> {
        let mut out = Vec::with_capacity(self.lines.len());
        let mut inside = false;
        for l in &self.lines {
            if is_fence(l) {
                out.push(true);
                inside = !inside;
            } else {
                out.push(inside);
            }
        }
        out
    }

    pub fn is_blank(&self, i: usize) -> bool {
        self.lines[i].trim().is_empty()
    }

    pub fn headings(&self) -> Vec<Heading> {
        let fenced = self.fenced();
        let mut out = Vec::new();
        for (i, l) in self.lines.iter().enumerate() {
            if fenced[i] {
                continue;
            }
            if let Some((level, text)) = parse_heading(l) {
                out.push(Heading { line: i, level, text });
            }
        }
        out
    }

    fn is_heading_line(&self, i: usize, fenced: &[bool]) -> bool {
        !fenced[i] && parse_heading(&self.lines[i]).is_some()
    }

    pub fn items(&self) -> Vec<Item> {
        let fenced = self.fenced();
        let mut out = Vec::new();
        for i in 0..self.lines.len() {
            if fenced[i] || self.is_heading_line(i, &fenced) {
                continue;
            }
            let Some(bullet) = parse_bullet(&self.lines[i]) else { continue };
            let mut j = i + 1;
            while j < self.lines.len() {
                if self.is_blank(j) || fenced[j] || self.is_heading_line(j, &fenced) {
                    break;
                }
                if let Some(b) = parse_bullet(&self.lines[j])
                    && b.indent <= bullet.indent
                {
                    break;
                }
                j += 1;
            }
            out.push(Item { start: i, end: j, bullet });
        }
        out
    }

    /// The item's own words: first line after marker and checkbox, continuation lines trimmed,
    /// joined by single spaces.
    pub fn item_text(&self, it: &Item) -> String {
        let mut parts = vec![self.lines[it.start][it.bullet.content_col..].to_string()];
        for l in &self.lines[it.start + 1..it.end] {
            parts.push(l.trim().to_string());
        }
        collapse_ws(&parts.join(" "))
    }

    /// Indent used for a continuation line written into this item: the indent its second line
    /// already has, else the width of its marker.
    pub fn cont_indent(&self, it: &Item) -> usize {
        if it.end > it.start + 1 {
            let second = &self.lines[it.start + 1];
            if parse_bullet(second).is_none() {
                return leading_spaces(second);
            }
        }
        it.bullet.indent + it.bullet.marker.len() + 1
    }

    /// Plain paragraphs: runs of non-blank lines that are not headings, fences or part of an item.
    pub fn paragraphs(&self) -> Vec<(usize, usize)> {
        let fenced = self.fenced();
        let mut covered = vec![false; self.lines.len()];
        for it in self.items() {
            for c in covered.iter_mut().take(it.end).skip(it.start) {
                *c = true;
            }
        }
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.lines.len() {
            let plain = |k: usize| !self.is_blank(k) && !fenced[k] && !covered[k] && !self.is_heading_line(k, &fenced);
            if plain(i) {
                let s = i;
                while i < self.lines.len() && plain(i) {
                    i += 1;
                }
                out.push((s, i));
            } else {
                i += 1;
            }
        }
        out
    }

    pub fn blocks(&self) -> Vec<(Block, String)> {
        let mut out = Vec::new();
        for it in self.items() {
            let text = self.item_text(&it);
            let cont = self.cont_indent(&it);
            out.push((
                Block {
                    start: it.start,
                    end: it.end,
                    content_col: it.bullet.content_col,
                    cont_indent: cont,
                },
                text,
            ));
        }
        for (s, e) in self.paragraphs() {
            let text = collapse_ws(&self.lines[s..e].join(" "));
            out.push((
                Block {
                    start: s,
                    end: e,
                    content_col: 0,
                    cont_indent: 0,
                },
                text,
            ));
        }
        out.sort_by_key(|(b, _)| b.start);
        out
    }

    /// End (exclusive) of the section a heading opens: the next heading of the same or a higher level.
    pub fn section_end(&self, h: &Heading) -> usize {
        self.headings()
            .into_iter()
            .find(|o| o.line > h.line && o.level <= h.level)
            .map(|o| o.line)
            .unwrap_or(self.lines.len())
    }

    /// The heading a line sits under (the nearest one above it).
    pub fn heading_of(&self, line: usize) -> Option<Heading> {
        self.headings().into_iter().rfind(|h| h.line < line)
    }

    /// true when this board puts a blank line after its headings (one board of each style);
    /// false when content starts on the next line (the plan board).
    pub fn blank_after_headings(&self) -> bool {
        let hs = self.headings();
        let h = hs.iter().find(|h| h.level >= 2).or(hs.first());
        match h {
            Some(h) if h.line + 1 < self.lines.len() => self.is_blank(h.line + 1),
            _ => true,
        }
    }

    pub fn splice(&mut self, start: usize, end: usize, new: Vec<String>) {
        self.lines.splice(start..end, new);
    }
}

/// Byte position just past the end of the first sentence that starts at `from`: a `.`, `?` or `!`
/// outside backticks, followed by any closing `*`, `_`, `)`, quote or `~`, then whitespace or the end.
/// Returns (terminator position, end of the closing run), or None.
pub fn sentence_end(s: &str, from: usize) -> Option<(usize, usize)> {
    let b = s.as_bytes();
    let mut in_code = false;
    let mut i = from;
    while i < b.len() {
        match b[i] {
            b'`' => in_code = !in_code,
            b'.' | b'?' | b'!' if !in_code => {
                let mut j = i + 1;
                while j < b.len() && matches!(b[j], b'*' | b'_' | b')' | b'"' | b'\'' | b'~') {
                    j += 1;
                }
                if j >= b.len() || b[j] == b' ' || b[j] == b'\n' {
                    return Some((i, j));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

pub fn first_sentence(s: &str) -> &str {
    match sentence_end(s, 0) {
        Some((_, e)) => &s[..e],
        None => s,
    }
}

/// Position of the first of `pats` that lies outside backtick spans.
pub fn find_outside_code(s: &str, pats: &[&str]) -> Option<usize> {
    let b = s.as_bytes();
    let mut in_code = false;
    for i in 0..b.len() {
        if b[i] == b'`' {
            in_code = !in_code;
            continue;
        }
        if !in_code && pats.iter().any(|p| b[i..].starts_with(p.as_bytes())) {
            return Some(i);
        }
    }
    None
}

/// A short name for an item: its bold lead if it has one, else its first sentence, cut at the first `: ` (outside a
/// bold lead) or ` — `, emphasis and strike marks trimmed, final punctuation dropped.
pub fn title(text: &str) -> String {
    let mut t = first_sentence(text).to_string();
    // A colon inside the bold lead ("**Owner question: which …?**") belongs to the title.
    let bold_end = t.strip_prefix("**").and_then(|r| r.find("**")).map(|k| k + 2);
    // …and is the title, unless it is only a tag ("**Track 5:**"), which keeps the sentence after it.
    if let Some(e) = bold_end
        && !(t[2..e].ends_with(':') && t[2..e].split_whitespace().count() <= 2)
    {
        t.truncate(e);
    }
    if let Some(p) = find_outside_code(&t, &[": ", " — "])
        && !(t[p..].starts_with(':') && bold_end.is_some_and(|e| p < e))
    {
        t.truncate(p);
    }
    let mut t = t.trim().trim_matches(|c| c == '*' || c == '~').trim().to_string();
    if t.matches("**").count() % 2 == 1 {
        t = t.replace("**", "");
    }
    t.trim_end_matches(['.', '?', '!', ':']).trim().to_string()
}

pub fn ends_with_terminal(s: &str) -> bool {
    let t = s.trim_end().trim_end_matches(['*', '_', ')', '"', '\'', '~']);
    // "(see x)" is not terminal; "x.)" is.
    let closer_paren = s.trim_end().ends_with(')') && !t.ends_with(['.', '?', '!']);
    !closer_paren && t.ends_with(['.', '?', '!'])
}

/// Continuation lines that the user wrote without indentation get `indent` spaces.
pub fn indent_continuations(text: &str, indent: usize) -> Vec<String> {
    let pad = " ".repeat(indent);
    text.split('\n')
        .enumerate()
        .map(|(k, l)| {
            if k == 0 || l.starts_with(' ') || l.starts_with('\t') || l.is_empty() {
                l.to_string()
            } else {
                format!("{pad}{l}")
            }
        })
        .collect()
}

/// The question of an ask item (`**<moment>** → <question>`, struck or not): the text after its arrow.
pub fn ask_question(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("~~").unwrap_or(text).strip_prefix("**")?;
    let e = rest.find("**")?;
    rest[e + 2..].strip_prefix(" → ")
}

/// An item's name: an ask item, whose moment other items may share, is named by its question.
pub fn item_name(text: &str) -> String {
    title(ask_question(text).unwrap_or(text))
}

pub enum Found {
    One(usize),
    /// Candidates that contain the lead somewhere, for the refusal message.
    None(Vec<usize>),
    Many(Vec<usize>),
}

/// Match `lead` against item texts by prefix: exact (whitespace collapsed) first, then loose.
pub fn match_lead(texts: &[String], lead: &str) -> Found {
    let lead = strip_bullet(lead.trim());
    let exact = collapse_ws(lead);
    // An item whose own text starts with a second checkbox (`- [ ] - [x] Title`) is named by its title.
    let texts: Vec<String> = texts.iter().map(|t| strip_checkbox(t).to_string()).collect();
    let hits: Vec<usize> = texts
        .iter()
        .enumerate()
        .filter(|(_, t)| t.starts_with(&exact))
        .map(|(i, _)| i)
        .collect();
    match hits.len() {
        1 => return Found::One(hits[0]),
        n if n > 1 => return Found::Many(hits),
        _ => {}
    }
    let l = loose(lead);
    let hits: Vec<usize> = texts
        .iter()
        .enumerate()
        .filter(|(_, t)| loose(t).starts_with(&l))
        .map(|(i, _)| i)
        .collect();
    match hits.len() {
        1 => return Found::One(hits[0]),
        n if n > 1 => return Found::Many(hits),
        _ => {}
    }
    // Ask items made with one `--when` all start with the same moment: name one by its question. The lead ends on a
    // word boundary there, so `Q-S1` never names `Q-S10`.
    let names_question = |q: &str| {
        let q = loose(q);
        q.strip_prefix(&l).is_some_and(|r| r.chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '-')))
    };
    let hits: Vec<usize> = texts
        .iter()
        .enumerate()
        .filter(|(_, t)| ask_question(t).is_some_and(names_question))
        .map(|(i, _)| i)
        .collect();
    match hits.len() {
        1 => Found::One(hits[0]),
        n if n > 1 => Found::Many(hits),
        _ => Found::None(
            texts
                .iter()
                .enumerate()
                .filter(|(_, t)| loose(t).contains(&l))
                .map(|(i, _)| i)
                .take(5)
                .collect(),
        ),
    }
}

/// true when `token` occurs in `text` bounded by characters that are not letters, digits or `-`.
pub fn has_token(text: &str, token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    let mut from = 0;
    while let Some(p) = text[from..].find(token) {
        let s = from + p;
        let e = s + token.len();
        let before_ok = text[..s].chars().next_back().is_none_or(|c| !(c.is_alphanumeric() || c == '-'));
        let after_ok = text[e..].chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '-'));
        if before_ok && after_ok {
            return true;
        }
        from = s + token.len().max(1);
        while from < text.len() && !text.is_char_boundary(from) {
            from += 1;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bullets_parse_markers_and_checkboxes() {
        let b = parse_bullet("- [ ] Send the link").unwrap();
        assert_eq!((b.indent, b.marker.as_str(), b.checkbox, b.content_col), (0, "-", Some(false), 6));
        let b = parse_bullet("1. [x] ~~Copy a campaign~~ — done").unwrap();
        assert_eq!((b.marker.as_str(), b.checkbox), ("1.", Some(true)));
        let b = parse_bullet("   - [x] `$logout` as a trigger").unwrap();
        assert_eq!(b.indent, 3);
        assert!(parse_bullet("**Asked:** clear the backlog").is_none());
        assert!(parse_bullet("---").is_none());
        assert!(parse_bullet("- - -").is_none());
        assert!(parse_bullet("2026-10-12: text").is_none());
    }

    #[test]
    fn headings_need_a_space_and_skip_fences() {
        let d = Doc::parse("# Board\n\n```\n# not a heading\n- not an item\n```\n## Now\n#hashtag\n");
        let hs: Vec<_> = d.headings().into_iter().map(|h| (h.level, h.text)).collect();
        assert_eq!(hs, vec![(1, "Board".to_string()), (2, "Now".to_string())]);
        assert!(d.items().is_empty());
    }

    #[test]
    fn items_span_continuation_lines_and_nested_bullets() {
        let d = Doc::parse("## T\n- [ ] one\n  two\n- three\n   - nested\n     more\n- four\n\nPara\n");
        let its: Vec<_> = d.items().into_iter().map(|i| (i.start, i.end)).collect();
        assert_eq!(its, vec![(1, 3), (3, 6), (4, 6), (6, 7)]);
        assert_eq!(d.item_text(&d.items()[0]), "one two");
        assert_eq!(d.paragraphs(), vec![(8, 9)]);
    }

    #[test]
    fn sentence_end_skips_code_and_dotted_names() {
        let s = "Read `docs/board.md` and CLAUDE.md now. Then more.";
        assert_eq!(first_sentence(s), "Read `docs/board.md` and CLAUDE.md now.");
        assert_eq!(
            first_sentence("**Closed 2026-10-11 (R74) — cleanup jobs.** An hourly job"),
            "**Closed 2026-10-11 (R74) — cleanup jobs.**"
        );
        assert_eq!(first_sentence("no end here"), "no end here");
    }

    #[test]
    fn titles_cut_at_colon_or_dash() {
        assert_eq!(title("Tooling: `ledger gate --dir <workspace>` passes. More."), "Tooling");
        assert_eq!(title("**Copy a campaign** — a button on every row."), "Copy a campaign");
        assert_eq!(
            title("**Owner question: does the export keep the id?** When a merge keeps it."),
            "Owner question: does the export keep the id"
        );
        assert_eq!(
            title("`ember_api` forward compatibility: an enum value fails."),
            "`ember_api` forward compatibility"
        );
        assert_eq!(
            title("**wt reap's message names the wrong cause:** `wt reap x` said \"-d refused\"; nothing was. More."),
            "wt reap's message names the wrong cause"
        );
        // A bold tag ("**Track 5:**") is not a title on its own: two such closes read the same.
        assert_eq!(
            title("**Track 5:** lumenctl's erasure receipt prints neither exports nor consent changes. More."),
            "Track 5: lumenctl's erasure receipt prints neither exports nor consent changes"
        );
    }

    #[test]
    fn tokens_are_bounded() {
        assert!(has_token("→ Q-S1: which devices", "Q-S1"));
        assert!(!has_token("→ Q-S10: where", "Q-S1"));
        assert!(!has_token("Q-S1b: which", "Q-S1"));
        assert!(has_token("— Q-S14 timeline", "Q-S14"));
    }

    #[test]
    fn terminal_punctuation() {
        assert!(ends_with_terminal("say so."));
        assert!(ends_with_terminal("**bold.**"));
        assert!(!ends_with_terminal("`lib.rs:47`"));
        assert!(!ends_with_terminal("(see x)"));
        assert!(ends_with_terminal("(see x.)"));
    }

    #[test]
    fn inline_code_of_backticks_is_not_a_fence() {
        let d = Doc::parse("a\n  ```` ```files ```` lines\n## H\n```rust\nx\n```\n");
        assert_eq!(d.fenced(), [false, false, false, true, true, true]);
    }

    #[test]
    fn render_round_trips() {
        for t in ["a\nb\n", "a\nb", "", "\n", "a\n\n"] {
            assert_eq!(Doc::parse(t).render(), t, "{t:?}");
        }
    }
}
