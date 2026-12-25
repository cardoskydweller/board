//! `board hook`: a Claude Code PreToolUse hook that refuses an Edit, Write, MultiEdit or NotebookEdit of a board.
//! A board is changed by `board` verbs. Nothing here may fail a session: what the hook cannot read, it passes.

use std::path::{Component, Path, PathBuf};

enum J {
    Str(String),
    Obj(Vec<(String, J)>),
    Other,
}

impl J {
    fn get(&self, key: &str) -> Option<&J> {
        match self {
            J::Obj(v) => v.iter().find(|(k, _)| k == key).map(|(_, x)| x),
            _ => None,
        }
    }
    fn str(&self) -> Option<&str> {
        match self {
            J::Str(s) => Some(s),
            _ => None,
        }
    }
}

/// A JSON reader for the payload. The text of an edit can quote any key, so the payload is parsed, never searched.
struct P<'a> {
    s: &'a [u8],
    i: usize,
}

impl P<'_> {
    fn ws(&mut self) {
        while self.s.get(self.i).is_some_and(u8::is_ascii_whitespace) {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: u8) -> bool {
        self.ws();
        let hit = self.s.get(self.i) == Some(&c);
        self.i += usize::from(hit);
        hit
    }

    fn value(&mut self, depth: u32) -> Option<J> {
        if depth > 32 {
            return None;
        }
        self.ws();
        match *self.s.get(self.i)? {
            b'"' => self.string().map(J::Str),
            open @ (b'{' | b'[') => {
                self.i += 1;
                let (close, mut members) = (if open == b'{' { b'}' } else { b']' }, Vec::new());
                if self.eat(close) {
                    return Some(if open == b'{' { J::Obj(members) } else { J::Other });
                }
                loop {
                    let key = if open == b'{' {
                        self.ws();
                        let k = self.string()?;
                        self.eat(b':').then_some(())?;
                        k
                    } else {
                        String::new()
                    };
                    members.push((key, self.value(depth + 1)?));
                    if self.eat(b',') {
                        continue;
                    }
                    return self.eat(close).then_some(if open == b'{' { J::Obj(members) } else { J::Other });
                }
            }
            _ => {
                let from = self.i;
                while self.s.get(self.i).is_some_and(|c| !c.is_ascii_whitespace() && !b",}]".contains(c)) {
                    self.i += 1;
                }
                (self.i > from).then_some(J::Other)
            }
        }
    }

    fn string(&mut self) -> Option<String> {
        if self.s.get(self.i) != Some(&b'"') {
            return None;
        }
        self.i += 1;
        let mut out = Vec::new();
        loop {
            let c = *self.s.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return Some(String::from_utf8_lossy(&out).into_owned()),
                b'\\' => {
                    let e = *self.s.get(self.i)?;
                    self.i += 1;
                    let ch = match e {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => {
                            let hi = self.hex4()?;
                            // A high surrogate pairs only with a following `\u` low surrogate; else it stays unread.
                            let low = self.s.get(self.i..self.i + 6).filter(|t| t.starts_with(b"\\u")).and_then(|t| hex(&t[2..]));
                            match low.filter(|l| (0xD800..0xDC00).contains(&hi) && (0xDC00..0xE000).contains(l)) {
                                Some(lo) => {
                                    self.i += 6;
                                    char::from_u32(0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00)).unwrap_or('\u{FFFD}')
                                }
                                None => char::from_u32(hi).unwrap_or('\u{FFFD}'),
                            }
                        }
                        other => other as char,
                    };
                    out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                }
                _ => out.push(c),
            }
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let h = hex(self.s.get(self.i..self.i + 4)?)?;
        self.i += 4;
        Some(h)
    }
}

/// Four hex digits and nothing else (`from_str_radix` also takes a leading `+`).
fn hex(t: &[u8]) -> Option<u32> {
    if t.len() != 4 {
        return None;
    }
    t.iter().try_fold(0, |a, &c| Some(a * 16 + (c as char).to_digit(16)?))
}

const OPT_OUT: &str = "For a deliberate hand edit, set BOARD_HOOK_OFF=1 in the environment that Claude Code runs in.";

/// `f` is `--file "<board>"`: a verb finds the board from the current directory, which may be another repo's.
fn hand_edit(f: &str) -> String {
    format!(
        "is a project board. A board is changed by `board` verbs, never by hand. Each example names this board, \
because a verb without --file edits the board of the current directory: \
`board add \"<text>\" --source \"<src>\" --section \"<heading>\" {f}` adds an item, \
`board close \"<lead>\" {f}` closes one, \
`board edit \"<lead>\" --replace \"<old>\" --with \"<new>\" {f}` changes one, \
`board resume --prepend \"<text>\" {f}` (or `--append`) adds to the Resume-here block and `board resume \"<text>\" {f}` rewrites it, \
`board section \"<heading>\" --after \"<lead>\" {f}` adds a heading; then `board commit {f}`. {OPT_OUT}"
    )
}

fn new_board(f: &str) -> String {
    format!(
        "would be a new project board. A new board starts with `board init [--title \"<project>\"] {f}`, \
never with a hand-written file. {OPT_OUT}"
    )
}

/// The real path of `p`, which may not exist yet. The longest ancestor that exists is canonicalized (it can hold a link,
/// and a `..` after a link is the parent of the real folder). Write makes the rest, so its text decides: `.` and `..`.
fn resolve(p: &Path) -> PathBuf {
    let Some((base, mut out)) = p.ancestors().find_map(|a| Some((a, a.canonicalize().ok()?))) else {
        return p.to_path_buf();
    };
    for c in p.strip_prefix(base).into_iter().flat_map(Path::components) {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// `.` and `..` read from the text of a path whose last directories may not exist. A `..` after a directory that exists
/// is the parent of its real path (the directory can be a link); after a missing one, Write makes it, so the text decides.
fn lexical(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => match out.canonicalize() {
                Ok(real) => out = real.parent().map(Path::to_path_buf).unwrap_or(real),
                Err(_) => {
                    out.pop();
                }
            },
            c => out.push(c),
        }
    }
    out
}

/// The refusal for one PreToolUse payload, or `None` to let the call through.
pub fn verdict(payload: &str) -> Option<String> {
    let v = P { s: payload.as_bytes(), i: 0 }.value(0)?;
    let tool = v.get("tool_name")?.str()?;
    if !["Edit", "Write", "MultiEdit", "NotebookEdit"].contains(&tool) {
        return None;
    }
    let input = v.get("tool_input")?;
    let file = input.get("file_path").or(input.get("notebook_path"))?.str()?;
    let joined = Path::new(v.get("cwd").and_then(J::str).unwrap_or("/")).join(file);
    // A path is read twice, and either reading may be a board: the text (`board where` and `board init` use
    // `<project>/docs/board.md` whatever `docs` links to) and the real path (a link to a board; a new board in a linked
    // folder, by its longest existing ancestor). Write makes missing directories, so `docs/x/../board.md` is `docs/board.md`.
    // A file that exists names its real path in the message, a new one the text. For a file that exists, git answers
    // "is a `.git` above it" by the real path, so the text counts only as a `docs/board.md`.
    let (text, real) = (lexical(&joined), resolve(&joined));
    if text.is_file() {
        refusal(tool, real, true).or_else(|| refusal(tool, text, false))
    } else {
        refusal(tool, text, true).or_else(|| refusal(tool, real, true))
    }
}

/// The refusal for `path` as the file that the tool would write, or `None`. Names are compared without case (APFS).
/// `bare` lets an existing `board.md` outside git count as a board, wherever it is.
fn refusal(tool: &str, path: PathBuf, bare: bool) -> Option<String> {
    let exists = path.is_file();
    let named = |p: &Path, want: &str| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(want));
    let git_top = |p: &Path| p.ancestors().find(|a| a.join(".git").exists()).map(Path::to_path_buf);
    let dir = path.parent().filter(|_| named(&path, "board.md"))?;
    let (in_docs, shown) = (named(dir, "docs"), format!("board: {path:?}"));
    let f = format!("--file {path:?}");
    if exists {
        // `board where` finds an existing docs/board.md anywhere, and a board.md outside git; one inside git is a fixture.
        return (in_docs || bare && git_top(dir).is_none()).then(|| format!("{shown} {}", hand_edit(&f)));
    }
    // `board init` writes docs/board.md at the git top, or in the current directory outside git: a new board is one only there.
    let root = dir.parent().filter(|_| in_docs)?;
    (tool == "Write" && git_top(root).is_none_or(|t| t == root)).then(|| format!("{shown} {}", new_board(&f)))
}
