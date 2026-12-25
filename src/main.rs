use board::check::{self, Facts, PrState, js};
use board::diff;
use board::doc;
use board::ops::{self, Op};
use board::verbs::{self, AddArgs, AskedArgs, CloseArgs, EditOp, NextArgs, Outcome, ResumeMode, SectionArgs, SectionAt, Where};
use std::collections::{HashMap, HashSet};
use toolcrates_escape as escape;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const USAGE: &str = "board — edit a project board (docs/board.md) by verb, literally, and say which file it edited

  board init [--title \"<project>\"] [--section \"<heading>\"]...  write docs/board.md (## Now, ## Open, then each --section, empty) at the git top (or here); refuses if one exists
  board next \"<task>\" --command \"<first command>\" [--note \"<what closed>\"] [--since \"<when>\"] [--at \"<lead>\"]
  board resume \"<new Resume-here text>\" [--since \"<when>\"] [--at \"<lead>\"] [--replace-all]
                                                  refused when it drops more than half of the old block's words,
                                                  unless --replace-all
  board resume (--prepend | --append) \"<text>\" [--since \"<when>\"] [--at \"<lead>\"]
                                                  put text before or after the block's text, keeping it
  board resume --replace \"<old>\" --with \"<new>\" [--replace … --with …] [--at \"<lead>\"]
                                                  change phrases of the block; each old one must occur exactly once
  board add \"<text>\" --source \"<task/review>\" (--section <heading> [--first] | --before <lead> | --after <lead>) [--group]
  board add --stdin --source \"<…{n}…>\" [--prefix \"(<plan> deferral {n})\"] [--skip \"<lead>\"] (--section … | …)
                                                  one item per `N. text` line (regesta deferred --open); {n} is N
  board section \"<heading text>\" (--before <heading lead> | --after <heading lead>) [--intro \"<text>\"]
  board section-intro \"<heading lead>\" --as \"<text>\" rewrite the paragraph directly under a heading (\"Board\": the board's opening paragraph)
  board close \"<lead>\" [--why \"<…>\" | --as \"<new text>\"] [--delete]   --delete also removes an item already struck or ticked
  board edit \"<lead>\" (--replace \"<old>\" --with \"<new>\" | --append \"<text>\" | --as \"<new text>\")
  board items \"<heading lead>\" [--count | --json]   the section's top-level items: `<n>\\t<text>` per line, from 1;
                                                  --json adds each item's file `line` and its `raw` lines (sub-bullets kept)
  board move \"<lead>\" --section \"<heading lead>\"   the item's lines, untouched, to the end of another section
  board append --section \"<heading lead>\" --stdin  each `<n>\\t<text>` line appends text to item n, as edit --append;
                                                  a bad number or line refuses the whole run, nothing written
  board remap (--commit-map <file> | --from <old> --to <new>)
                                                  rewrite every cited hash after a history rewrite (git filter-repo's
                                                  .git/filter-repo/commit-map); one line per change
  board ask [\"<question>\" --when \"<moment>\"]      without a question: the open triggers, numbered
  board asked <number|lead|question id> --ruling N [--answer \"<…>\"] [--how \"<phrase>\"] [--title \"<struck text>\"]
  board commit [-m \"<message>\"]                   the board (and each --beside file); trailer from $BOARD_TRAILER, else git config board.trailer; refuses outside git
  board where                                     which board would be edited, and its tree's state
  board check [--at \"<lead>\"]... [--flagged] [--json] [--repo <words>=<owner/repo>]...
                                                  each open item's shas, #PRs and branches against git and gh; a #N whose
                                                  sentence names <words> before it is that repo's; \"merged into dev\",
                                                  \"not in qa\", \"in dev, qa and preprod\": the PR's merge against the branch;
                                                  --at only the items that start with <lead>, --flagged only those with a !
  board check --wishlist <file> [--repos <dir>]   each heading not marked BUILT: its tool repo's commits since its date
  board hook                                      Claude Code PreToolUse hook (payload on stdin): exit 2 refuses an Edit,
                                                  Write, MultiEdit or NotebookEdit of a board and names the verb to use;
                                                  BOARD_HOOK_OFF=1 lets every edit through

Every verb takes --file <path> and --beside <path> (repeatable; a directory names its changed files); editing verbs take
--dry-run (print the diff, write nothing).
add, edit, close, move, next, resume, section, section-intro and append take --commit [-m \"<message>\"]: edit, then commit as
board commit does; refused before the edit if the board already has uncommitted changes.
Without --file: ./docs/board.md, ./board.md, then docs/board.md in each parent up to the git top (or $HOME).
<lead> is an item's leading text (multi-line items match across the wrap; marks like ** and ` may be left out);
an ambiguous or missing lead is refused with the candidates named.
Inside git, an edit checks no other file: the board and the --beside files can be dirty, and so can the rest of the tree.
commit stages and commits only the board and the --beside files (a decision record that another tool just wrote).
Exit 0 done, 1 refused or nothing to commit, 2 usage.";

const BOOL_FLAGS: &[&str] = &["dry-run", "first", "group", "delete", "json", "stdin", "count", "commit", "replace-all", "flagged"];
const VALUE_OPTS: &[&str] = &[
    "file", "command", "note", "since", "at", "source", "section", "before", "after", "why", "as", "append", "prepend", "when",
    "ruling", "answer", "how", "title", "message", "intro", "wishlist", "repos", "prefix", "skip", "commit-map", "from", "to",
];
/// Options that may be given more than once; every verb takes them.
const MULTI_OPTS: &[&str] = &["beside", "replace", "with", "repo"];

struct Args {
    verb: String,
    pos: Vec<String>,
    opts: HashMap<String, String>,
    multi: HashMap<String, Vec<String>>,
    flags: HashSet<String>,
}

impl Args {
    fn opt(&self, k: &str) -> Option<&str> {
        self.opts.get(k).map(String::as_str)
    }
    fn all(&self, k: &str) -> &[String] {
        self.multi.get(k).map(Vec::as_slice).unwrap_or_default()
    }
    fn flag(&self, k: &str) -> bool {
        self.flags.contains(k)
    }
    fn need(&self, k: &str) -> Result<&str, Fail> {
        self.opt(k)
            .ok_or_else(|| Fail::Usage(format!("board {}: --{k} is required", self.verb)))
    }
    fn one_pos(&self, what: &str) -> Result<&str, Fail> {
        match self.pos.as_slice() {
            [p] => Ok(p),
            [] => Err(Fail::Usage(format!("board {}: give the {what}", self.verb))),
            _ => Err(Fail::Usage(format!(
                "board {}: one {what} only (quote it); got {}",
                self.verb,
                self.pos.len()
            ))),
        }
    }
    fn allow(&self, allowed: &[&str]) -> Result<(), Fail> {
        for k in self.opts.keys().chain(self.flags.iter()).chain(self.multi.keys()) {
            if k != "file" && k != "dry-run" && k != "beside" && !allowed.contains(&k.as_str()) {
                return Err(Fail::Usage(format!("board {}: --{k} does not apply here", self.verb)));
            }
        }
        Ok(())
    }
}

enum Fail {
    Usage(String),
    Refused(String),
}

impl From<String> for Fail {
    fn from(s: String) -> Fail {
        Fail::Refused(s)
    }
}

fn parse(argv: Vec<String>) -> Result<Args, Fail> {
    let mut a = Args {
        verb: String::new(),
        pos: Vec::new(),
        opts: HashMap::new(),
        multi: HashMap::new(),
        flags: HashSet::new(),
    };
    let mut it = argv.into_iter();
    let mut only_pos = false;
    while let Some(x) = it.next() {
        if only_pos || !x.starts_with('-') || x == "-" {
            if a.verb.is_empty() {
                a.verb = x;
            } else {
                a.pos.push(x);
            }
            continue;
        }
        if x == "--" {
            only_pos = true;
            continue;
        }
        let (name, inline) = match x.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n.to_string(), Some(v.to_string())),
            _ => (x.clone(), None),
        };
        let key = match name.as_str() {
            "-m" => "message".to_string(),
            "-h" | "--help" => "help".to_string(),
            "-V" | "--version" => "version".to_string(),
            n if n.starts_with("--") => n[2..].to_string(),
            n => return Err(Fail::Usage(format!("unknown option {n}"))),
        };
        if key == "help" || key == "version" || BOOL_FLAGS.contains(&key.as_str()) {
            if inline.is_some() {
                return Err(Fail::Usage(format!("--{key} takes no value")));
            }
            a.flags.insert(key);
        } else if MULTI_OPTS.contains(&key.as_str()) || (key == "section" && a.verb == "init") || (key == "at" && a.verb == "check") {
            let v = match inline {
                Some(v) => v,
                None => it.next().ok_or_else(|| Fail::Usage(format!("--{key} needs a value")))?,
            };
            a.multi.entry(key).or_default().push(v);
        } else if VALUE_OPTS.contains(&key.as_str()) {
            let v = match inline {
                Some(v) => v,
                None => it.next().ok_or_else(|| Fail::Usage(format!("--{key} needs a value")))?,
            };
            if a.opts.insert(key.clone(), v).is_some() {
                return Err(Fail::Usage(format!("--{key} given twice")));
            }
        } else {
            return Err(Fail::Usage(format!("unknown option --{key}")));
        }
    }
    Ok(a)
}

// ---------- output ----------

// Board text, git and gh answers and paths are not ours: each hidden character is shown as an escape. JSON goes
// through `escape::json` instead, so that it still decodes to the same value.
macro_rules! say {
    ($($t:tt)*) => { println!("{}", escape::lines(&format!($($t)*))) };
}
macro_rules! complain {
    ($($t:tt)*) => { eprintln!("{}", escape::lines(&format!($($t)*))) };
}

// ---------- discovery and git ----------

fn canon(p: &Path) -> Result<PathBuf, String> {
    fs::canonicalize(p).map_err(|e| format!("{}: {e}", p.display()))
}

fn git_top(dir: &Path) -> Option<PathBuf> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    fs::canonicalize(s).ok()
}

fn discover(file: Option<&str>) -> Result<PathBuf, String> {
    if let Some(f) = file {
        let p = PathBuf::from(f);
        if !p.is_file() {
            return Err(format!("--file {f}: no such file"));
        }
        return canon(&p);
    }
    let cwd = std::env::current_dir().map_err(|e| format!("current directory: {e}"))?;
    let cwd = canon(&cwd)?;
    for c in [cwd.join("docs/board.md"), cwd.join("board.md")] {
        if c.is_file() {
            return canon(&c);
        }
    }
    let stop = git_top(&cwd).or_else(|| std::env::var_os("HOME").and_then(|h| fs::canonicalize(h).ok()));
    let mut d = cwd.parent().map(Path::to_path_buf);
    if stop.as_deref() == Some(cwd.as_path()) {
        d = None;
    }
    while let Some(dir) = d {
        let c = dir.join("docs/board.md");
        if c.is_file() {
            return canon(&c);
        }
        if stop.as_deref() == Some(dir.as_path()) {
            break;
        }
        d = dir.parent().map(Path::to_path_buf);
    }
    Err(format!(
        "no board found: no docs/board.md in {} or above{}, and no board.md here; pass --file <path>",
        cwd.display(),
        stop.map(|s| format!(" (up to {})", s.display())).unwrap_or_default()
    ))
}

struct Tree {
    top: PathBuf,
    rel: String,
}

fn tree_of(board: &Path) -> Option<Tree> {
    let top = git_top(board.parent()?)?;
    let rel = board.strip_prefix(&top).ok()?.to_string_lossy().replace('\\', "/");
    Some(Tree { top, rel })
}

/// `--beside` paths as paths relative to the board's tree top, the form `git status` prints. Each is
/// resolved against the current directory, must be inside the tree and must not be the board. A directory
/// stands for its changed files at this moment (modified or untracked), each then a literal path, so it never
/// lets through a file that changes later; a directory with none is refused. Outside git there is nothing
/// to allow or commit, so the option is refused there.
fn beside_rels(a: &Args, tree: Option<&Tree>) -> Result<Vec<String>, Fail> {
    let given = a.all("beside");
    if given.is_empty() {
        return Ok(Vec::new());
    }
    let Some(t) = tree else {
        return Err(Fail::Usage(format!(
            "board {}: --beside does not apply: the board is not in a git repository, so no other file is checked or committed",
            a.verb
        )));
    };
    let cwd = std::env::current_dir().map_err(|e| Fail::Refused(format!("current directory: {e}")))?;
    let mut rels: Vec<String> = Vec::new();
    for g in given {
        let p = cwd.join(g);
        // A deleted file no longer exists: resolve its directory and keep the name.
        let abs = if p.exists() {
            canon(&p)?
        } else {
            match (p.parent(), p.file_name()) {
                (Some(dir), Some(name)) => canon(dir)
                    .map_err(|e| Fail::Usage(format!("--beside {g}: {e}")))?
                    .join(name),
                _ => return Err(Fail::Usage(format!("--beside {g}: not a file path"))),
            }
        };
        let rel = abs
            .strip_prefix(&t.top)
            .map_err(|_| Fail::Usage(format!("--beside {g}: outside the board's git tree {}", t.top.display())))?
            .to_string_lossy()
            .replace('\\', "/");
        let files = if p.is_dir() {
            let spec = if rel.is_empty() { "." } else { rel.as_str() };
            let raw = git(t, &["status", "--porcelain=v1", "-z", "--untracked-files=all", "--", spec])?;
            let files: Vec<String> = status_paths(&raw).into_iter().map(|(_, f)| f).collect();
            if files.is_empty() {
                return Err(Fail::Refused(format!("--beside {g}: a directory with no changed file")));
            }
            files
        } else if rel == t.rel {
            return Err(Fail::Usage(format!("--beside {g}: that is the board itself")));
        } else {
            vec![rel]
        };
        for f in files {
            if !rels.contains(&f) {
                rels.push(f);
            }
        }
    }
    Ok(rels)
}

/// (status, path) for each entry of `git status --porcelain=v1 -z`; a rename gives its new path.
fn status_paths(raw: &str) -> Vec<(String, String)> {
    let mut fields = raw.split('\0').filter(|f| !f.is_empty());
    let mut out = Vec::new();
    while let Some(f) = fields.next() {
        if f.len() < 4 {
            continue;
        }
        let (xy, path) = (&f[..2], &f[3..]);
        if xy.contains('R') || xy.contains('C') {
            fields.next(); // the rename's source path
        }
        out.push((xy.trim().to_string(), path.to_string()));
    }
    out
}

/// Paths `git status --porcelain` reports in the board's tree, other than the board itself and the
/// `beside` paths. Only `where` reads it: no edit refuses on it any more.
fn dirty_others(t: &Tree, beside: &[String]) -> Result<Vec<String>, String> {
    // GIT_OPTIONAL_LOCKS=0: the check never refreshes (writes) the index of a tree someone may be working in.
    let out = Command::new("git")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .arg("-C")
        .arg(&t.top)
        .args(["status", "--porcelain=v1", "-z", "--untracked-files=no"])
        .output()
        .map_err(|e| format!("git status: {e}"))?;
    if !out.status.success() {
        return Err(format!("git status failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    Ok(status_paths(&raw)
        .into_iter()
        .filter(|(_, path)| *path != t.rel && !beside.contains(path))
        .map(|(xy, path)| format!("{xy} {path}"))
        .collect())
}

fn git(t: &Tree, args: &[&str]) -> Result<String, String> {
    // GIT_LITERAL_PATHSPECS: a path containing `*` or `[` names that one file, never a pattern that
    // would add and commit others beside it.
    let out = Command::new("git")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_LITERAL_PATHSPECS", "1")
        .arg("-C")
        .arg(&t.top)
        .args(args)
        .output()
        .map_err(|e| format!("git {}: {e}", args.join(" ")))?;
    if !out.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

// ---------- writing ----------

/// `board-ops` in the git dir of this checkout (a worktree has its own), where the verbs record their ops.
fn ops_file(t: &Tree) -> Result<PathBuf, String> {
    Ok(PathBuf::from(git(t, &["rev-parse", "--absolute-git-dir"])?.trim()).join("board-ops"))
}

/// Record the ops of a write of the board. The edit is already written, and `commit` summarizes the diff when
/// there is no record, so a failure here is a warning.
fn record(t: &Tree, before: &str, after: &str, ops: &[Op]) {
    let put = || -> Result<(), String> {
        let p = ops_file(t)?;
        let mut f = fs::OpenOptions::new().append(true).create(true).open(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        f.write_all(ops::lines(before, after, ops).as_bytes()).map_err(|e| format!("{}: {e}", p.display()))
    };
    if let Err(e) = put() {
        complain!("board: the ops were not recorded ({e}); board commit will summarize the diff");
    }
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Temp file in the same directory, fsync, rename over the board; refuses if the board changed
/// since it was read.
fn write_atomic(path: &Path, original: &str, new: &str) -> Result<(), String> {
    if read(path)? != original {
        return Err(format!(
            "{} changed while board was editing it; nothing written — run again",
            path.display()
        ));
    }
    let dir = path.parent().ok_or("board path has no directory")?;
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let tmp = dir.join(format!(".{name}.board-{}.tmp", std::process::id()));
    let res = (|| -> std::io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(new.as_bytes())?;
        f.sync_all()?;
        if let Ok(meta) = fs::metadata(path) {
            fs::set_permissions(&tmp, meta.permissions())?;
        }
        fs::rename(&tmp, path)
    })();
    res.map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("writing {}: {e}", path.display())
    })
}

fn today() -> String {
    if let Ok(d) = std::env::var("BOARD_TODAY")
        && !d.trim().is_empty()
    {
        return d.trim().to_string();
    }
    if let Ok(out) = Command::new("date").arg("+%Y-%m-%d").output() {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if out.status.success() && s.len() == 10 {
            return s;
        }
    }
    // UTC fallback (days since epoch → civil date).
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    let z = secs / 86400 + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

// ---------- verbs ----------

/// What the verb in `a` did, as the commit subject will name it: the verb and the item it was given.
fn ops_of(a: &Args) -> Vec<Op> {
    let lead = a.pos.first().cloned().unwrap_or_default();
    let (verb, name) = match a.verb.as_str() {
        "resume" => ("next", "Resume here rewritten".to_string()),
        "section-intro" => ("intro", lead),
        "append" => ("append", a.opt("section").unwrap_or_default().to_string()),
        "remap" => ("remap", "citations".to_string()),
        "add" | "ask" => (a.verb.as_str(), doc::title(&lead)),
        v => (v, lead),
    };
    vec![(verb.to_string(), name)]
}

fn run_edit(a: &Args, f: impl FnOnce(&str) -> verbs::Res) -> Result<(), Fail> {
    run_edit_ops(a, ops_of(a), f)
}

fn run_edit_ops(a: &Args, mut ops: Vec<Op>, f: impl FnOnce(&str) -> verbs::Res) -> Result<(), Fail> {
    let path = discover(a.opt("file"))?;
    if a.opt("message").is_some() && !a.flag("commit") {
        return Err(Fail::Usage(format!("board {}: -m goes with --commit", a.verb)));
    }
    let tree = tree_of(&path);
    // An edit no longer checks the tree (owner, 2026-11-05); a bad --beside is still refused.
    beside_rels(a, tree.as_ref())?;
    // --commit commits the whole board file, so a board someone else has changed is refused before the edit:
    // their work never goes into this commit, nor this edit into theirs.
    if a.flag("commit") {
        let t = tree.as_ref().ok_or_else(|| Fail::Refused(format!("--commit: {} is not in a git repository", path.display())))?;
        if !git(t, &["status", "--porcelain=v1", "--", &t.rel])?.trim().is_empty() {
            return Err(Fail::Refused(format!(
                "--commit: {} already has uncommitted changes; commit or discard them first; nothing edited",
                path.display()
            )));
        }
    }
    let old = read(&path)?;
    let Outcome { text: new, summary, name } = f(&old).map_err(|e| Fail::Refused(format!("{e}\n  board: {}", path.display())))?;
    // The verb names the item it acted on; the lead that was typed can be a short prefix of it.
    if let ([op], Some(n)) = (ops.as_mut_slice(), name) {
        op.1 = n;
    }
    if new == old {
        say!("board: no change to {} ({summary})", path.display());
        return Ok(());
    }
    if a.flag("dry-run") {
        say!("board: dry run, {} not changed — {summary}", path.display());
        print!("{}", escape::lines(&diff::unified(&old, &new, path.to_string_lossy().trim_start_matches('/'))));
        return Ok(());
    }
    write_atomic(&path, &old, &new)?;
    say!("board: edited {} — {summary}", path.display());
    if let Some(t) = &tree {
        record(t, &old, &new, &ops);
    }
    match &tree {
        Some(t) if a.flag("commit") => commit(a, &path, t),
        _ => Ok(()),
    }
}

/// `board add --stdin`: one item per `N. text` line (the form `regesta deferred --open` prints), all in one
/// edit. A resolved line, and a status tag that regesta puts in front of the text, are left out.
fn add_stdin(a: &Args, source: &str, at: Where) -> Result<(), Fail> {
    if !a.pos.is_empty() || a.flag("group") {
        return Err(Fail::Usage("board add --stdin: the items come from stdin; no item text and no --group".into()));
    }
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).map_err(|e| format!("stdin: {e}"))?;
    let mut items = Vec::new();
    for line in input.lines() {
        if let Some((n, text)) = line.split_once(". ")
            && !n.is_empty()
            && n.bytes().all(|b| b.is_ascii_digit())
            && !text.contains(" [resolved: ")
        {
            let text = ["FIX-WAVE CANDIDATE ", "BOARD "].iter().fold(text, |t, tag| t.strip_prefix(tag).unwrap_or(t));
            if !a.opt("skip").is_some_and(|s| text.starts_with(s)) {
                let prefix = a.opt("prefix").map(|p| format!("{} ", p.replace("{n}", n))).unwrap_or_default();
                items.push((format!("{prefix}{text}"), source.replace("{n}", n)));
            }
        }
    }
    if items.is_empty() {
        return Err(Fail::Refused("no open `N. text` lines on stdin; nothing added".into()));
    }
    // Each item goes in at the same place; for the top of a section or after an item, the last goes in first.
    if matches!(at, Where::First | Where::After(_)) {
        items.reverse();
    }
    let ops = items.iter().map(|(text, _)| ("add".to_string(), doc::title(text))).collect();
    run_edit_ops(a, ops, |t| {
        let mut t = t.to_string();
        for (text, source) in &items {
            t = verbs::add(&t, &AddArgs { text, source, section: a.opt("section"), at, group: false })?.text;
        }
        Ok(Outcome { text: t, summary: format!("add {} items from stdin", items.len()), ..Default::default() })
    })
}

fn cmd_commit(a: &Args) -> Result<(), Fail> {
    a.allow(&["message"])?;
    if a.flag("dry-run") {
        return Err(Fail::Usage(
            "board commit: --dry-run does not apply; `git diff -- <board>` shows what would be committed".into(),
        ));
    }
    let path = discover(a.opt("file"))?;
    let t = tree_of(&path).ok_or_else(|| {
        Fail::Refused(format!(
            "{} is not in a git repository; a board outside git is edited in place and has nothing to commit",
            path.display()
        ))
    })?;
    commit(a, &path, &t)
}

/// Commit the board and the --beside files: `board commit`, and an editing verb's `--commit`.
fn commit(a: &Args, path: &Path, t: &Tree) -> Result<(), Fail> {
    let beside = beside_rels(a, Some(t))?;
    if git(t, &["status", "--porcelain=v1", "--", &t.rel])?.trim().is_empty() {
        return Err(Fail::Refused(format!("nothing to commit: {} matches HEAD", path.display())));
    }
    // A named file with no change is a wrong expectation (a typo, or a ruling that did not write):
    // refuse before committing anything rather than leave the file that did change behind.
    for b in &beside {
        if git(t, &["status", "--porcelain=v1", "--untracked-files=all", "--", b])?.trim().is_empty() {
            return Err(Fail::Refused(format!(
                "nothing to commit in --beside {b}: it matches HEAD (or does not exist); nothing committed"
            )));
        }
    }
    let new = read(path)?;
    let old = git(t, &["show", &format!("HEAD:{}", t.rel)]).unwrap_or_default();
    // The recorded ops name the change when they lead from the board at HEAD to this one; else it was a hand edit.
    let record = ops_file(t).ok();
    let recorded = record.as_ref().and_then(|p| fs::read_to_string(p).ok()).and_then(|r| ops::chain(&r, &old, &new));
    let mut msg = match (a.opt("message"), recorded) {
        (Some(m), _) if !m.trim().is_empty() => m.trim().to_string(),
        (_, Some(ops)) if !ops.is_empty() => verbs::summarize_ops(&ops),
        _ => verbs::summarize(&old, &new),
    };
    let trailer = match std::env::var("BOARD_TRAILER") {
        Ok(v) if !v.trim().is_empty() => v,
        _ => git(t, &["config", "--get", "board.trailer"]).unwrap_or_default(),
    };
    if !trailer.trim().is_empty() {
        msg.push_str("\n\n");
        msg.push_str(trailer.trim());
    }
    let mut paths: Vec<&str> = vec![&t.rel];
    paths.extend(beside.iter().map(String::as_str));
    let mut add = vec!["add", "--"];
    add.extend(&paths);
    git(t, &add)?;
    let mut commit = vec!["commit", "--quiet", "-m", &msg, "--"];
    commit.extend(&paths);
    git(t, &commit)?;
    if let Some(p) = &record {
        let _ = fs::remove_file(p);
    }
    let sha = git(t, &["rev-parse", "--short", "HEAD"])?;
    let with = if beside.is_empty() {
        String::new()
    } else {
        format!(" with {}", beside.join(", "))
    };
    say!(
        "board: committed {} {}{with} — {}",
        sha.trim(),
        path.display(),
        msg.lines().next().unwrap_or("")
    );
    if trailer.trim().is_empty() {
        complain!("board: committed without a trailer (BOARD_TRAILER unset, no git config board.trailer)");
    }
    Ok(())
}

fn cmd_init(a: &Args) -> Result<(), Fail> {
    a.allow(&["title", "section"])?;
    if a.opt("section").is_some() {
        return Err(Fail::Usage("board init: put --section after init, as `board init --section \"Ideas\"`".into()));
    }
    if !a.pos.is_empty() {
        return Err(Fail::Usage("board init: no arguments; the title goes in --title".into()));
    }
    let cwd = canon(&std::env::current_dir().map_err(|e| format!("current directory: {e}"))?)?;
    let root = git_top(&cwd).unwrap_or(cwd);
    let path = a.opt("file").map(PathBuf::from).unwrap_or_else(|| root.join("docs/board.md"));
    if path.exists() {
        return Err(Fail::Refused(format!("{} already exists; edit it with the other verbs", path.display())));
    }
    let title = match a.opt("title") {
        Some(t) => t.to_string(),
        None => root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
    };
    let text = verbs::init(&title, &today(), a.all("section"))?;
    if a.flag("dry-run") {
        say!("board: dry run, {} not written", path.display());
        print!("{}", escape::lines(&text));
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::write(&path, &text).map_err(|e| format!("{}: {e}", path.display()))?;
    say!("board: wrote {}", path.display());
    if let Some(t) = canon(&path).ok().and_then(|p| tree_of(&p)) {
        record(&t, "", &text, &[("init".to_string(), title)]);
    }
    Ok(())
}

fn cmd_where(a: &Args) -> Result<(), Fail> {
    a.allow(&[])?;
    let path = discover(a.opt("file"))?;
    let tree = tree_of(&path);
    let beside = beside_rels(a, tree.as_ref())?;
    match tree {
        None => say!("{}\n  not in git: edits are written in place; board commit refuses", path.display()),
        Some(t) => {
            let d = dirty_others(&t, &beside)?;
            let state = if d.is_empty() {
                "clean apart from the board: edits allowed".to_string()
            } else {
                format!("{} other uncommitted paths, not checked: edits allowed", d.len())
            };
            say!("{}\n  git tree {}: {state}", path.display(), t.top.display());
        }
    }
    Ok(())
}

/// Stdout of a command, or its first stderr line as the error.
fn run(cmd: &str, dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new(cmd).current_dir(dir).args(args).output().map_err(|e| format!("{cmd}: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.lines().next().unwrap_or("failed").trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// `"key":"value"` or `"key":null` in gh's one-object JSON; no JSON parser for two fields.
fn json_field(s: &str, key: &str) -> String {
    let pat = format!("\"{key}\":");
    let Some(p) = s.find(&pat) else { return String::new() };
    let rest = s[p + pat.len()..].trim_start();
    rest.strip_prefix('"').and_then(|r| r.split('"').next()).unwrap_or("").to_string()
}

fn in_clone(top: &Path, sha: &str) -> bool {
    run("git", top, &["cat-file", "-e", &format!("{sha}^{{commit}}")]).is_ok()
}

/// Whether `id` starts the name of a Claude Code transcript (`<projects>/*/<id>*.jsonl`) or of a Copilot session
/// folder (`<sessions>/<id>*`): a session id that looks like a sha. The roots are `$BOARD_CLAUDE_PROJECTS` and
/// `$BOARD_COPILOT_SESSIONS`, else `~/.claude/projects` and `~/.copilot/session-state`.
fn is_session_id(id: &str) -> bool {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let root = |var: &str, rel: &str| std::env::var_os(var).map_or_else(|| home.join(rel), PathBuf::from);
    let named = |dir: &Path, ext: &str| {
        fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
            let n = e.file_name();
            n.to_string_lossy().starts_with(id) && n.to_string_lossy().ends_with(ext)
        })
    };
    let projects = root("BOARD_CLAUDE_PROJECTS", ".claude/projects");
    fs::read_dir(projects).into_iter().flatten().flatten().any(|p| named(&p.path(), ".jsonl"))
        || named(&root("BOARD_COPILOT_SESSIONS", ".copilot/session-state"), "")
}

fn facts(top: &Path, r: &check::Refs, default: &str) -> Facts {
    let shas = r
        .shas
        .iter()
        .map(|s| {
            let on = in_clone(top, s).then(|| {
                run("git", top, &["branch", "-r", "--contains", s])
                    .unwrap_or_default()
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.contains(" -> "))
                    .collect()
            });
            (s.clone(), on)
        })
        .collect();
    let prs = r
        .prs
        .iter()
        .map(|p| {
            let n = p.n.to_string();
            let mut args = vec!["pr", "view", &n, "--json", "state,mergedAt,mergeCommit"];
            if let Some(r) = &p.repo {
                args.extend(["--repo", r]);
            }
            let st = run("gh", top, &args).map(|j| PrState {
                state: json_field(&j, "state"),
                merged_at: json_field(&j, "mergedAt"),
                merge: json_field(&j, "oid"),
            });
            (p.clone(), st)
        })
        .collect();
    let has = |r: String| run("git", top, &["rev-parse", "--verify", "--quiet", &r]).is_ok();
    let branches = r
        .branches
        .iter()
        .map(|b| (b.clone(), has(format!("refs/heads/{b}")), has(format!("refs/remotes/origin/{b}"))))
        .collect();
    Facts { shas, prs, branches, default: default.to_string() }
}

/// Whether `sha` is in `branch` of `repo` (`{owner}/{repo}` is the tree's own), from GitHub's compare;
/// `Ok(None)` when the repo has no such branch.
fn on_branch(top: &Path, repo: &str, branch: &str, sha: &str) -> Result<Option<bool>, String> {
    match run("gh", top, &["api", &format!("repos/{repo}/compare/{branch}...{sha}"), "--jq", ".status"]) {
        Ok(s) => Ok(Some(matches!(s.trim(), "behind" | "identical"))),
        Err(e) if e.contains("HTTP 404") => Ok(None),
        Err(e) => Err(e),
    }
}

fn cmd_check(a: &Args) -> Result<(), Fail> {
    a.allow(&["json", "wishlist", "repos", "repo", "at", "flagged"])?;
    // `--at` before the verb is one option, after it a list.
    let at: Vec<&str> = a.opt("at").into_iter().chain(a.all("at").iter().map(String::as_str)).collect();
    if let Some(w) = a.opt("wishlist") {
        if !at.is_empty() || a.flag("flagged") {
            return Err(Fail::Usage("board check: --at and --flagged check a board, not a wishlist".into()));
        }
        return check_wishlist(a, w);
    }
    if a.opt("repos").is_some() {
        return Err(Fail::Usage("board check: --repos goes with --wishlist".into()));
    }
    let aliases = a.all("repo").iter().map(|x| check::alias(x)).collect::<Result<Vec<_>, _>>().map_err(Fail::Usage)?;
    let mut cache: HashMap<(String, String, String), Result<Option<bool>, String>> = HashMap::new();
    let path = discover(a.opt("file"))?;
    let t = tree_of(&path).ok_or_else(|| Fail::Refused(format!("{} is not in a git repository; nothing to check against", path.display())))?;
    let default = run("git", &t.top, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"])
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "origin/main".into());
    let mut json = Vec::new();
    let mut text = Vec::new();
    let (mut items, mut flagged) = (0, 0);
    let mut open = check::open_items(&read(&path)?);
    if !at.is_empty() {
        open = check::select(open, &at).map_err(|e| Fail::Refused(format!("{e}\n  board: {}", path.display())))?;
    }
    for o in open {
        let mut r = check::refs(&o.text, &aliases);
        r.shas.retain(|s| in_clone(&t.top, s) || !is_session_id(s));
        // A named item is printed even without refs, so that no `--at` goes silent.
        let bare = r == check::Refs::default();
        if bare && at.is_empty() {
            continue;
        }
        items += usize::from(!bare);
        let f = facts(&t.top, &r, &default);
        // (index into f.prs, branch, whether its merge is on the branch)
        let mut tested: Vec<(usize, String, Result<bool, String>)> = Vec::new();
        let (mut spans, mut claim_flags) = (Vec::new(), Vec::new());
        for c in check::claims(&o.text, &r) {
            let (p, st) = &f.prs[c.pr];
            if let Ok(st) = st
                && !st.merge.is_empty()
            {
                let repo = p.repo.clone().unwrap_or_else(|| "{owner}/{repo}".into());
                let key = (repo, c.branch.clone(), st.merge.clone());
                let on = cache.entry(key).or_insert_with_key(|(r, b, m)| on_branch(&t.top, r, b, m)).clone();
                let done = tested.iter().any(|(k, b, _)| *k == c.pr && *b == c.branch);
                match on {
                    Ok(Some(on)) => {
                        claim_flags.extend(check::claim_flag(&c, &p.label(), &st.merge[..7], on));
                        spans.push(c.span.clone());
                        if !done {
                            tested.push((c.pr, c.branch, Ok(on)));
                        }
                    }
                    Err(e) if !done => tested.push((c.pr, c.branch, Err(e))),
                    _ => {}
                }
            }
        }
        let mut flags = check::contradictions(&check::blank(&o.text, &spans), &f);
        flags.extend(claim_flags);
        flagged += usize::from(!flags.is_empty());
        if a.flag("flagged") && flags.is_empty() {
            continue;
        }
        let mut lines = vec![format!("line {} \"{}\"", o.line, o.title)];
        if bare {
            lines.push("  names no sha, #PR or branch".into());
        }
        let mut js_shas = Vec::new();
        for (s, on) in &f.shas {
            lines.push(match on {
                None => format!("  {s}  not in this clone"),
                Some(b) if b.is_empty() => format!("  {s}  on no origin branch"),
                Some(b) => format!("  {s}  on {}", b.join(", ")),
            });
            let on = on.as_ref().map_or("null".into(), |b| format!("[{}]", b.iter().map(|x| js(x)).collect::<Vec<_>>().join(",")));
            js_shas.push(format!("{{\"sha\":{},\"on\":{on}}}", js(s)));
        }
        let mut js_prs = Vec::new();
        for (k, (p, st)) in f.prs.iter().enumerate() {
            let (pr, n) = (p.label(), p.n);
            let repo = p.repo.as_ref().map_or("null".into(), |r| js(r));
            lines.push(match st {
                Ok(s) if s.merged_at.is_empty() => format!("  {pr}  {}", s.state),
                Ok(s) => format!("  {pr}  {} {}", s.state, s.merged_at),
                Err(e) => format!("  {pr}  gh: {e}"),
            });
            let mine: Vec<_> = tested.iter().filter(|(i, ..)| *i == k).collect();
            if let Ok(s) = st
                && !mine.is_empty()
            {
                let on: Vec<_> = mine
                    .iter()
                    .map(|(_, b, on)| match on {
                        Ok(true) => format!("on {b}"),
                        Ok(false) => format!("not on {b}"),
                        Err(e) => format!("{b}: gh: {e}"),
                    })
                    .collect();
                lines.push(format!("  {pr}  merge {}: {}", &s.merge[..7], on.join(", ")));
            }
            let js_on = mine.iter().filter_map(|(_, b, on)| on.as_ref().ok().map(|on| format!("{}:{on}", js(b)))).collect::<Vec<_>>().join(",");
            js_prs.push(match st {
                Ok(s) if s.merged_at.is_empty() => {
                    format!("{{\"number\":{n},\"repo\":{repo},\"state\":{},\"merged_at\":null}}", js(&s.state))
                }
                Ok(s) => format!(
                    "{{\"number\":{n},\"repo\":{repo},\"state\":{},\"merged_at\":{},\"merge\":{},\"on\":{{{js_on}}}}}",
                    js(&s.state),
                    js(&s.merged_at),
                    js(&s.merge)
                ),
                Err(e) => format!("{{\"number\":{n},\"repo\":{repo},\"error\":{}}}", js(e)),
            });
        }
        let mut js_br = Vec::new();
        for (b, local, origin) in &f.branches {
            let yn = |x: &bool| if *x { "yes" } else { "no" };
            lines.push(format!("  {b}  branch: local {}, origin {}", yn(local), yn(origin)));
            js_br.push(format!("{{\"name\":{},\"local\":{local},\"origin\":{origin}}}", js(b)));
        }
        lines.extend(flags.iter().map(|x| format!("  ! {x}")));
        text.push(lines.join("\n"));
        json.push(format!(
            "{{\"line\":{},\"title\":{},\"shas\":[{}],\"prs\":[{}],\"branches\":[{}],\"flags\":[{}]}}",
            o.line,
            js(&o.title),
            js_shas.join(","),
            js_prs.join(","),
            js_br.join(","),
            flags.iter().map(|x| js(x)).collect::<Vec<_>>().join(",")
        ));
    }
    if a.flag("json") {
        println!("{}", escape::json(&format!("[{}]", json.join(",\n"))));
    } else {
        say!(
            "board: check {} — {items} open items name refs, {flagged} flagged (facts as of the last git fetch)",
            path.display()
        );
        for x in text {
            say!("{x}");
        }
    }
    Ok(())
}

fn check_wishlist(a: &Args, wishlist: &str) -> Result<(), Fail> {
    let text = read(Path::new(wishlist))?;
    let repos = match a.opt("repos") {
        Some(r) => PathBuf::from(r),
        None => PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("repos"),
    };
    let entries = check::wishlist_entries(&text);
    let mut json = Vec::new();
    let mut text = vec![format!("board: check {wishlist} — {} headings not marked BUILT (repos in {})", entries.len(), repos.display())];
    for e in &entries {
        let mut lines = vec![format!("line {} \"{}\"", e.line, e.heading)];
        let repo = e.names.iter().find(|n| repos.join(n).join(".git").exists());
        let (mut commits, mut bumps) = (Vec::new(), Vec::new());
        match (repo, &e.date) {
            (None, _) => lines.push(format!("  no tool repo (tried {})", e.names.join(", "))),
            (Some(_), None) => lines.push("  no date in the entry".into()),
            (Some(n), Some(d)) => {
                let dir = repos.join(n);
                let since = format!("--since={d} 00:00");
                let log = run("git", &dir, &["log", &since, "--format=%h%x09%ad%x09%s", "--date=short"]).unwrap_or_default();
                commits = log.lines().filter_map(|l| l.split_once('\t')).map(|(h, r)| (h.to_string(), r.replace('\t', " "))).collect();
                let vlog = run("git", &dir, &["log", &since, "--format=%h%x09%ad", "--date=short", "-G^version *= *\"", "--", "Cargo.toml"]).unwrap_or_default();
                for (h, date) in vlog.lines().filter_map(|l| l.split_once('\t')) {
                    let toml = run("git", &dir, &["show", &format!("{h}:Cargo.toml")]).unwrap_or_default();
                    let v = toml.lines().find_map(|l| l.strip_prefix("version = \"")).map(|v| v.trim_end_matches('"').to_string());
                    bumps.push((h.to_string(), date.to_string(), v.unwrap_or_default()));
                }
                let maybe: Vec<String> = bumps.iter().map(|(h, d, v)| format!("{n} {v} {h}, {d}")).collect();
                lines.push(match (commits.len(), maybe.is_empty()) {
                    (0, _) => format!("  {n}: no commits since {d}"),
                    (c, true) => format!("  {n}: {c} commits since {d}, no version bump"),
                    (c, false) => format!("  {n}: {c} commits since {d}; maybe done: {}", maybe.join("; ")),
                });
                lines.extend(commits.iter().map(|(h, r)| format!("    {h} {r}")));
            }
        }
        json.push(format!(
            "{{\"line\":{},\"heading\":{},\"tool\":{},\"date\":{},\"commits\":[{}],\"bumps\":[{}]}}",
            e.line,
            js(&e.heading),
            repo.map_or("null".into(), |n| js(n)),
            e.date.as_deref().map_or("null".into(), js),
            commits.iter().map(|(h, r)| format!("{{\"sha\":{},\"line\":{}}}", js(h), js(r))).collect::<Vec<_>>().join(","),
            bumps.iter().map(|(h, d, v)| format!("{{\"sha\":{},\"date\":{},\"version\":{}}}", js(h), js(d), js(v))).collect::<Vec<_>>().join(",")
        ));
        text.push(lines.join("\n"));
    }
    if a.flag("json") {
        println!("{}", escape::json(&format!("[{}]", json.join(",\n"))));
    } else {
        say!("{}", text.join("\n"));
    }
    Ok(())
}

fn list_triggers(a: &Args) -> Result<(), Fail> {
    let path = discover(a.opt("file"))?;
    let ts = verbs::open_triggers(&read(&path)?)?;
    say!("board: {} open triggers in {}", ts.len(), path.display());
    for (k, t) in ts.iter().enumerate() {
        say!("  {}. {t}", k + 1);
    }
    Ok(())
}

fn dispatch(a: &Args) -> Result<(), Fail> {
    match a.verb.as_str() {
        "next" => {
            a.allow(&["command", "note", "since", "at", "commit", "message"])?;
            let task = a.one_pos("next task")?;
            let command = a.need("command")?;
            run_edit(a, |t| {
                verbs::next(
                    t,
                    &NextArgs {
                        at: a.opt("at"),
                        task,
                        command,
                        note: a.opt("note"),
                        since: a.opt("since"),
                    },
                )
            })
        }
        "resume" => {
            let (olds, news) = (a.all("replace"), a.all("with"));
            if !olds.is_empty() || !news.is_empty() {
                a.allow(&["at", "replace", "with", "commit", "message"])?;
                if !a.pos.is_empty() || olds.len() != news.len() {
                    return Err(Fail::Usage("board resume: --replace <old> --with <new> in pairs, without a new text".into()));
                }
                let pairs: Vec<(&str, &str)> = olds.iter().map(String::as_str).zip(news.iter().map(String::as_str)).collect();
                return run_edit(a, |t| verbs::resume_replace(t, a.opt("at"), &pairs));
            }
            a.allow(&["since", "at", "commit", "message", "prepend", "append", "replace-all"])?;
            let all = a.flag("replace-all");
            let (body, mode) = match (a.pos.is_empty(), a.opt("prepend"), a.opt("append")) {
                (true, Some(x), None) if !all => (x, ResumeMode::Prepend),
                (true, None, Some(x)) if !all => (x, ResumeMode::Append),
                (_, None, None) => (a.one_pos("new Resume-here text")?, if all { ResumeMode::ReplaceAll } else { ResumeMode::Full }),
                _ => {
                    return Err(Fail::Usage(
                        "board resume: one of <text> [--replace-all], --prepend <text>, --append <text>, or --replace with --with".into(),
                    ));
                }
            };
            run_edit(a, |t| verbs::resume(t, a.opt("at"), body, a.opt("since"), mode))
        }
        "add" => {
            a.allow(&["source", "section", "before", "after", "first", "group", "stdin", "prefix", "skip", "commit", "message"])?;
            let source = a.need("source")?;
            let at = match (a.opt("before"), a.opt("after"), a.flag("first")) {
                (Some(b), None, false) => Where::Before(b),
                (None, Some(x), false) => Where::After(x),
                (None, None, true) => Where::First,
                (None, None, false) => Where::End,
                _ => return Err(Fail::Usage("board add: use one of --before, --after, --first".into())),
            };
            if a.flag("stdin") {
                return add_stdin(a, source, at);
            }
            if a.opt("prefix").is_some() || a.opt("skip").is_some() {
                return Err(Fail::Usage("board add: --prefix and --skip go with --stdin".into()));
            }
            let text = a.one_pos("item text")?;
            run_edit(a, |t| {
                verbs::add(
                    t,
                    &AddArgs {
                        text,
                        source,
                        section: a.opt("section"),
                        at,
                        group: a.flag("group"),
                    },
                )
            })
        }
        "section" => {
            a.allow(&["before", "after", "intro", "commit", "message"])?;
            let heading = a.one_pos("heading text (without the ##)")?;
            let at = match (a.opt("before"), a.opt("after")) {
                (Some(b), None) => SectionAt::Before(b),
                (None, Some(x)) => SectionAt::After(x),
                _ => return Err(Fail::Usage("board section: use exactly one of --before, --after".into())),
            };
            run_edit(a, |t| {
                verbs::section(
                    t,
                    &SectionArgs {
                        heading,
                        at,
                        intro: a.opt("intro"),
                    },
                )
            })
        }
        "section-intro" => {
            a.allow(&["as", "commit", "message"])?;
            let heading = a.one_pos("heading's leading text")?;
            let text = a.need("as")?;
            run_edit(a, |t| verbs::section_intro(t, heading, text))
        }
        "close" => {
            a.allow(&["why", "as", "delete", "commit", "message"])?;
            let lead = a.one_pos("item's leading text")?;
            let date = today();
            run_edit(a, |t| {
                verbs::close(
                    t,
                    &CloseArgs {
                        lead,
                        why: a.opt("why"),
                        as_text: a.opt("as"),
                        delete: a.flag("delete"),
                        date: &date,
                    },
                )
            })
        }
        "edit" => {
            a.allow(&["replace", "with", "append", "as", "commit", "message"])?;
            let lead = a.one_pos("item's leading text")?;
            let (r, w) = (a.all("replace"), a.all("with"));
            if r.len() > 1 || w.len() > 1 {
                return Err(Fail::Usage("board edit: --replace and --with once each".into()));
            }
            let op = match (r.first().map(String::as_str), w.first().map(String::as_str), a.opt("append"), a.opt("as")) {
                (Some(o), Some(n), None, None) => EditOp::Replace(o, n),
                (None, None, Some(x), None) => EditOp::Append(x),
                (None, None, None, Some(x)) => EditOp::As(x),
                _ => {
                    return Err(Fail::Usage(
                        "board edit: one of --replace <old> --with <new>, --append <text>, --as <text>".into(),
                    ));
                }
            };
            run_edit(a, |t| verbs::edit(t, lead, op))
        }
        "items" => {
            a.allow(&["count", "json"])?;
            let heading = a.one_pos("section heading's leading text")?;
            let path = discover(a.opt("file"))?;
            let its = verbs::items(&read(&path)?, heading).map_err(|e| Fail::Refused(format!("{e}\n  board: {}", path.display())))?;
            if a.flag("count") {
                say!("{}", its.len());
            } else if a.flag("json") {
                let rows: Vec<String> = its
                    .iter()
                    .enumerate()
                    .map(|(k, r)| format!("{{\"n\":{},\"line\":{},\"text\":{},\"raw\":{}}}", k + 1, r.line, js(&r.text), js(&r.raw)))
                    .collect();
                println!("{}", escape::json(&format!("[{}]", rows.join(","))));
            } else {
                for (k, r) in its.iter().enumerate() {
                    say!("{}\t{}", k + 1, r.text);
                }
            }
            Ok(())
        }
        "move" => {
            a.allow(&["section", "commit", "message"])?;
            let lead = a.one_pos("item's leading text")?;
            let section = a.need("section")?;
            run_edit(a, |t| verbs::move_item(t, lead, section))
        }
        "append" => {
            a.allow(&["section", "stdin", "commit", "message"])?;
            if !a.flag("stdin") || !a.pos.is_empty() {
                return Err(Fail::Usage("board append: --section <heading> --stdin, with `<n>\\t<text>` lines on stdin".into()));
            }
            let section = a.need("section")?;
            let mut input = String::new();
            std::io::stdin().read_to_string(&mut input).map_err(|e| format!("stdin: {e}"))?;
            run_edit(a, |t| verbs::append(t, section, &input))
        }
        "remap" => {
            a.allow(&["commit-map", "from", "to"])?;
            if !a.pos.is_empty() {
                return Err(Fail::Usage("board remap: no positional argument; use --commit-map or --from/--to".into()));
            }
            let pairs = match (a.opt("commit-map"), a.opt("from"), a.opt("to")) {
                (Some(f), None, None) => board::remap::parse_commit_map(&read(Path::new(f))?)?,
                (None, Some(o), Some(n)) => {
                    let ok = |h: &str| h.len() >= 7 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
                    if !ok(o) || !ok(n) {
                        return Err(Fail::Usage("board remap: --from and --to take a hash of 7 or more lowercase hex characters".into()));
                    }
                    vec![(o.to_string(), n.to_string())]
                }
                _ => return Err(Fail::Usage("board remap: give --commit-map <file>, or --from <old> --to <new>".into())),
            };
            run_edit(a, |t| board::remap::remap(t, &pairs))
        }
        "ask" => {
            a.allow(&["when"])?;
            if a.pos.is_empty() && a.opt("when").is_none() {
                return list_triggers(a);
            }
            let q = a.one_pos("question")?;
            let when = a.need("when")?;
            run_edit(a, |t| verbs::ask(t, q, when))
        }
        "asked" => {
            a.allow(&["ruling", "answer", "how", "title"])?;
            if a.pos.is_empty() {
                return list_triggers(a);
            }
            let id = a.one_pos("trigger (number, leading text or question id)")?;
            let ruling = a.need("ruling")?;
            let date = today();
            run_edit(a, |t| {
                verbs::asked(
                    t,
                    &AskedArgs {
                        id,
                        ruling,
                        answer: a.opt("answer"),
                        how: a.opt("how"),
                        title: a.opt("title"),
                        date: &date,
                    },
                )
            })
        }
        "init" => cmd_init(a),
        "commit" => cmd_commit(a),
        "where" => cmd_where(a),
        "check" => cmd_check(a),
        "help" => {
            say!("{USAGE}");
            Ok(())
        }
        "" => Err(Fail::Usage("no verb given".into())),
        v => Err(Fail::Usage(format!("unknown verb {v:?}"))),
    }
}

/// `hook`: Claude Code's PreToolUse payload on stdin. Exit 2 with the reason on stderr refuses the edit of a board;
/// every other outcome, an unreadable payload included, is exit 0 and silent.
fn cmd_hook() -> ExitCode {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    if std::env::var("BOARD_HOOK_OFF").is_ok_and(|v| v == "1") {
        return ExitCode::SUCCESS;
    }
    match board::hook::verdict(&input) {
        Some(reason) => {
            complain!("{reason}");
            ExitCode::from(2)
        }
        None => ExitCode::SUCCESS,
    }
}

fn main() -> ExitCode {
    // `board … | head`: the first print after head quits panics. Say nothing for that one panic; it still unwinds,
    // so every cleanup runs (restoring SIGPIPE's default would end the process before them).
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if !info.to_string().contains("failed printing to stdout") { default_hook(info) }
    }));
    // A hook must never fail a session: a usage error exits 2, which would block the edit, so `hook` skips `parse`.
    if std::env::args().nth(1).as_deref() == Some("hook") {
        return cmd_hook();
    }
    let a = match parse(std::env::args().skip(1).collect()) {
        Ok(a) => a,
        Err(Fail::Usage(m)) | Err(Fail::Refused(m)) => {
            complain!("board: {m}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if a.flag("version") {
        let notice = toolmanifest::notice("board", env!("CARGO_PKG_VERSION")).map_or(String::new(), |n| format!(" ({n})"));
        say!(
            "board {} ({}, built {}){notice}",
            env!("CARGO_PKG_VERSION"),
            option_env!("BOARD_BUILD_SHA").unwrap_or("unknown sha"),
            option_env!("BOARD_BUILD_DATE").unwrap_or("unknown date")
        );
        return ExitCode::SUCCESS;
    }
    if a.flag("help") {
        say!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match dispatch(&a) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Fail::Usage(m)) => {
            complain!("board: {m}\n(board help for usage)");
            ExitCode::from(2)
        }
        Err(Fail::Refused(m)) => {
            complain!("board: refused: {m}");
            ExitCode::from(1)
        }
    }
}
