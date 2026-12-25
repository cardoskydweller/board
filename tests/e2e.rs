//! End to end through the binary, in temp dirs: a scratch git repo and a board outside git.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const BOARD: &str = "# Board\n\n## Now\n\n- **Resume here (2026-10-12):** Task 1 done. **Next: Task 2**. First command: *Resume from Task 2.*\n\n## Deferred\n\n- Old finding. Task 0 review.\n\n## Next tracks\n\n1. Foundation\n";

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("board-e2e-{}-{name}", std::process::id()));
    if d.exists() {
        fs::remove_dir_all(&d).unwrap();
    }
    fs::create_dir_all(&d).unwrap();
    fs::canonicalize(d).unwrap()
}

fn board(dir: &Path, args: &[&str], trailer: Option<&str>) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_board"));
    c.current_dir(dir)
        .args(args)
        .env("BOARD_TODAY", "2026-10-12")
        .env_remove("BOARD_TRAILER");
    if let Some(t) = trailer {
        c.env("BOARD_TRAILER", t);
    }
    let o = c.output().unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).into(),
        String::from_utf8_lossy(&o.stderr).into(),
    )
}

fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git").current_dir(dir).args(args).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into()
}

#[test]
fn edits_guard_and_commit_in_a_git_repo() {
    let repo = tmp("git");
    git(&repo, &["init", "-q"]);
    git(&repo, &["config", "user.name", "t"]);
    git(&repo, &["config", "user.email", "t@example.com"]);
    fs::create_dir_all(repo.join("docs")).unwrap();
    fs::create_dir_all(repo.join("src/deep")).unwrap();
    let path = repo.join("docs/board.md");
    fs::write(&path, BOARD).unwrap();
    fs::write(repo.join("src/deep/keep.txt"), "x").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    let sub = repo.join("src/deep");

    // add, discovered from a subdirectory; the output names the file
    let (code, out, err) = board(
        &sub,
        &[
            "add",
            "New finding: `a|b` with $1",
            "--source",
            "Task 1 review",
            "--section",
            "Deferred",
        ],
        None,
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.contains(&format!("edited {}", path.display())), "{out}");
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("- Old finding. Task 0 review.\n- New finding: `a|b` with $1. Task 1 review.\n")
    );

    // dry run: a diff, nothing written
    let before = fs::read_to_string(&path).unwrap();
    let (code, out, _) = board(&sub, &["--dry-run", "close", "Old finding"], None);
    assert_eq!(code, 0);
    assert!(out.contains("dry run") && out.contains("-- Old finding. Task 0 review."), "{out}");
    assert_eq!(fs::read_to_string(&path).unwrap(), before);

    // another tracked path modified: the edit still goes through (no tree check since 0.10.0)
    fs::write(repo.join("src/deep/keep.txt"), "wip").unwrap();
    let (code, out, err) = board(&sub, &["where"], None);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("1 other uncommitted paths, not checked: edits allowed"), "{out}");

    // an untracked file does not block the edit
    fs::write(repo.join("src/deep/other.txt"), "wip").unwrap();
    let (code, _, err) = board(&sub, &["where"], None);
    assert_eq!(code, 0, "{err}");
    assert!(!err.contains("refusing"), "{err}");

    // a task close is one `board next … && board commit`
    let (code, _, err) = board(&sub, &["close", "Old finding"], None);
    assert_eq!(code, 0, "{err}");
    fs::remove_file(repo.join("src/deep/other.txt")).unwrap();
    let (code, _, err) = board(
        &sub,
        &["next", "Task 3", "--command", "Resume from Task 3.", "--note", "**Task 2 done.**"],
        None,
    );
    assert_eq!(code, 0, "{err}");
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("Task 1 done. **Task 2 done.** **Next: Task 3**. First command: *Resume from Task 3.*\n")
    );

    // commit: only the board, even with something else staged; trailer from the environment
    fs::write(repo.join("staged.txt"), "s").unwrap();
    git(&repo, &["add", "staged.txt"]);
    let (code, out, err) = board(&sub, &["commit"], Some("Co-Authored-By: Test <t@example.com>"));
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("committed"), "{out}");
    assert!(!err.contains("without a trailer"), "{err}");
    let msg = git(&repo, &["log", "-1", "--format=%B"]);
    assert!(
        msg.starts_with("board: next Task 3; add \"New finding\"; close \"Old finding\""),
        "{msg}"
    );
    assert!(msg.trim_end().ends_with("\n\nCo-Authored-By: Test <t@example.com>"), "{msg}");
    assert_eq!(git(&repo, &["show", "--name-only", "--format=", "HEAD"]).trim(), "docs/board.md");
    assert_eq!(git(&repo, &["diff", "--cached", "--name-only"]).trim(), "staged.txt");

    // nothing left to commit
    let (code, _, err) = board(&sub, &["commit"], None);
    assert_eq!(code, 1);
    assert!(err.contains("nothing to commit"), "{err}");
    fs::remove_dir_all(&repo).unwrap();
}

#[test]
fn a_board_outside_git_is_edited_but_never_committed() {
    let dir = tmp("plain");
    let path = dir.join("board.md");
    fs::write(
        &path,
        "# Plan\n\n## Waiting on the owner\n- [ ] Read the synthesis. Source: lead.\n\n## Next tracks, in order\n1. Brainstorm.\n",
    )
    .unwrap();
    let (code, out, err) = board(
        &dir,
        &["ask", "Q-A3: the design link", "--when", "Before any shared component"],
        None,
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.contains(&format!("edited {}", path.display())), "{out}");
    let (code, out, _) = board(&dir, &["ask"], None);
    assert_eq!(code, 0);
    assert!(out.contains("1. **Before any shared component** → Q-A3: the design link."), "{out}");
    let (code, _, err) = board(&dir, &["asked", "Q-A3", "--ruling", "62", "--answer", "a link"], None);
    assert_eq!(code, 0, "{err}");
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("- ~~**Before any shared component** → Q-A3: the design link.~~ — answered 2026-10-12 (ruling 62): a link.\n")
    );
    let (code, _, err) = board(&dir, &["commit"], None);
    assert_eq!(code, 1);
    assert!(err.contains("not in a git repository"), "{err}");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn refusals_and_usage_errors_have_distinct_exit_codes() {
    let dir = tmp("codes");
    fs::write(dir.join("board.md"), BOARD).unwrap();
    let (code, _, err) = board(&dir, &["close", "Nothing like this"], None);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("no item starts with"), "{err}");
    let (code, _, _) = board(&dir, &["add", "x"], None);
    assert_eq!(code, 2);
    let (code, _, _) = board(&dir, &["frobnicate"], None);
    assert_eq!(code, 2);
    let empty = tmp("nothing");
    let (code, _, err) = board(&empty, &["where"], None);
    assert_eq!(code, 1);
    assert!(err.contains("no board found"), "{err}");
    fs::remove_dir_all(&dir).unwrap();
    fs::remove_dir_all(&empty).unwrap();
}

#[test]
fn beside_names_the_files_allowed_dirty_with_the_board_and_commits_them_together() {
    let repo = tmp("beside");
    git(&repo, &["init", "-q"]);
    git(&repo, &["config", "user.name", "t"]);
    git(&repo, &["config", "user.email", "t@example.com"]);
    fs::create_dir_all(repo.join("docs/learning")).unwrap();
    fs::create_dir_all(repo.join("src/deep")).unwrap();
    let path = repo.join("docs/board.md");
    let ledger = repo.join("docs/learning/decision-ledger.md");
    fs::write(&path, BOARD).unwrap();
    fs::write(&ledger, "# Ledger\n").unwrap();
    fs::write(repo.join("notes.txt"), "x").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    let sub = repo.join("src/deep");

    // a ruling has just written the ledger: a plain edit goes through, and so does one that names it
    fs::write(&ledger, "# Ledger\n\n## A1 — a ruling\n").unwrap();
    let (code, _, err) = board(&repo, &["close", "Old finding"], None);
    assert_eq!(code, 0, "{err}");
    assert!(!fs::read_to_string(&path).unwrap().contains("Old finding"));

    // --beside paths are relative to the current directory
    let (code, _, err) = board(&sub, &["edit", "Foundation", "--append", "y", "--beside", "../../docs/learning/decision-ledger.md"], None);
    assert_eq!(code, 0, "{err}");

    // other dirty files do not block an add; `where` counts the files it does not check, less the --beside ones
    fs::write(repo.join("notes.txt"), "wip").unwrap();
    let (code, _, err) = board(
        &repo,
        &["add", "x", "--source", "y", "--section", "Deferred", "--beside", "docs/learning/decision-ledger.md"],
        None,
    );
    assert_eq!(code, 0, "{err}");
    let (code, out, _) = board(&repo, &["where", "--beside", "docs/learning/decision-ledger.md"], None);
    assert_eq!(code, 0);
    assert!(out.contains("1 other uncommitted paths, not checked: edits allowed"), "{out}");
    let (code, out, _) = board(&repo, &["where", "--beside", "docs/learning/decision-ledger.md", "--beside", "notes.txt"], None);
    assert_eq!(code, 0);
    assert!(out.contains("clean apart from the board: edits allowed"), "{out}");

    // usage: outside the tree, the board itself, outside git
    let outside = tmp("beside-outside");
    fs::write(outside.join("x.md"), "x").unwrap();
    let ox = outside.join("x.md");
    for bad in [ox.to_str().unwrap(), "docs/board.md"] {
        let (code, _, err) = board(&repo, &["edit", "Foundation", "--append", "z", "--beside", bad], None);
        assert_eq!(code, 2, "{bad}: {err}");
    }
    fs::write(outside.join("board.md"), BOARD).unwrap();
    let (code, _, err) = board(&outside, &["close", "Old finding", "--beside", "x.md"], None);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("not in a git repository"), "{err}");

    // commit --beside: the board and the named files in one commit, nothing else; a staged file stays staged
    fs::write(repo.join("staged.txt"), "s").unwrap();
    git(&repo, &["add", "staged.txt"]);
    fs::write(repo.join("docs/new-spec.md"), "new\n").unwrap();
    let (code, out, err) = board(
        &sub,
        &[
            "commit",
            "-m",
            "A1 recorded",
            "--beside",
            "../../docs/learning/decision-ledger.md",
            "--beside",
            "../../docs/new-spec.md",
        ],
        None,
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("committed") && out.contains("docs/learning/decision-ledger.md"), "{out}");
    assert!(err.contains("board: committed without a trailer (BOARD_TRAILER unset, no git config board.trailer)"), "{err}");
    let files = git(&repo, &["show", "--name-only", "--format=", "HEAD"]);
    let mut files: Vec<&str> = files.lines().collect();
    files.sort();
    assert_eq!(files, ["docs/board.md", "docs/learning/decision-ledger.md", "docs/new-spec.md"]);
    assert_eq!(git(&repo, &["diff", "--cached", "--name-only"]).trim(), "staged.txt");
    assert!(git(&repo, &["status", "--porcelain"]).contains(" M notes.txt"));

    // a --beside file with nothing to commit is refused before anything is committed
    let head = git(&repo, &["rev-parse", "HEAD"]);
    fs::write(repo.join("notes.txt"), "x").unwrap();
    git(&repo, &["reset", "-q", "--", "staged.txt"]);
    fs::remove_file(repo.join("staged.txt")).unwrap();
    let (code, _, err) = board(&repo, &["edit", "Foundation", "--append", "z"], None);
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = board(&repo, &["commit", "--beside", "docs/learning/decision-ledger.md"], None);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("docs/learning/decision-ledger.md") && err.contains("nothing to commit"), "{err}");
    assert_eq!(git(&repo, &["rev-parse", "HEAD"]), head);
    fs::remove_dir_all(&repo).unwrap();
    fs::remove_dir_all(&outside).unwrap();
}

#[test]
fn a_beside_path_is_one_literal_file_never_a_pattern() {
    let repo = tmp("beside-glob");
    git(&repo, &["init", "-q"]);
    git(&repo, &["config", "user.name", "t"]);
    git(&repo, &["config", "user.email", "t@example.com"]);
    fs::create_dir_all(repo.join("docs")).unwrap();
    fs::write(repo.join("docs/board.md"), BOARD).unwrap();
    fs::write(repo.join("docs/a.md"), "0").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    fs::write(repo.join("docs/a.md"), "a").unwrap();
    // a file really named `*.md` is committed alone, not with every .md file the pattern matches
    fs::write(repo.join("docs/*.md"), "star").unwrap();
    let (code, _, err) = board(
        &repo,
        &["edit", "Foundation", "--append", "z", "--beside", "docs/*.md", "--beside", "docs/a.md"],
        None,
    );
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = board(&repo, &["commit", "--beside", "docs/*.md"], None);
    assert_eq!(code, 0, "{err}");
    let files = git(&repo, &["show", "--name-only", "--format=", "HEAD"]);
    let mut files: Vec<&str> = files.lines().collect();
    files.sort();
    assert_eq!(files, ["docs/*.md", "docs/board.md"]);
    assert!(git(&repo, &["status", "--porcelain"]).contains(" M docs/a.md"));
    fs::remove_dir_all(&repo).unwrap();
}

#[test]
fn a_beside_directory_names_its_changed_files_only() {
    let repo = tmp("beside-dir");
    git(&repo, &["init", "-q"]);
    git(&repo, &["config", "user.name", "t"]);
    git(&repo, &["config", "user.email", "t@example.com"]);
    fs::create_dir_all(repo.join("docs/mockups")).unwrap();
    fs::write(repo.join("docs/board.md"), BOARD).unwrap();
    fs::write(repo.join("docs/mockups/a.html"), "0").unwrap();
    fs::write(repo.join("docs/mockups/b.html"), "0").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    // a directory with no changed file is refused
    let (code, _, err) = board(&repo, &["edit", "Foundation", "--append", "z", "--beside", "docs/mockups"], None);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("docs/mockups") && err.contains("no changed file"), "{err}");
    // a modified file and a new file in a new subdirectory pass; the unchanged file is not taken
    fs::write(repo.join("docs/mockups/a.html"), "a").unwrap();
    fs::create_dir_all(repo.join("docs/mockups/sub")).unwrap();
    fs::write(repo.join("docs/mockups/sub/c.html"), "c").unwrap();
    let (code, _, err) = board(&repo, &["edit", "Foundation", "--append", "z", "--beside", "docs/mockups"], None);
    assert_eq!(code, 0, "{err}");
    // a directory that holds the board: the board is committed as the board
    let (code, out, err) = board(&repo, &["commit", "-m", "mockups", "--beside", "docs"], None);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("docs/mockups/sub/c.html"), "{out}");
    let files = git(&repo, &["show", "--name-only", "--format=", "HEAD"]);
    let mut files: Vec<&str> = files.lines().collect();
    files.sort();
    assert_eq!(files, ["docs/board.md", "docs/mockups/a.html", "docs/mockups/sub/c.html"]);
    fs::remove_dir_all(&repo).unwrap();
}

#[test]
fn init_takes_each_section_flag_and_other_verbs_still_take_one() {
    let dir = tmp("init-sections");
    let (code, _, err) = board(&dir, &["init", "--title", "demo", "--section", "Ideas", "--section", "Lessons"], None);
    assert_eq!(code, 0, "{err}");
    let text = fs::read_to_string(dir.join("docs/board.md")).unwrap();
    assert!(text.ends_with("## Open\n\n## Ideas\n\n## Lessons\n"), "{text}");
    assert!(!text.contains("software factory"), "{text}");
    let (code, _, err) = board(&dir, &["add", "x", "--source", "s", "--section", "Ideas", "--section", "Lessons"], None);
    assert_eq!(code, 2, "{err}");
    let (code, _, err) = board(&dir, &["init", "--file", "x.md", "--title", "t", "--section", "Open"], None);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("exists already"), "{err}");
    let (code, _, err) = board(&dir, &["--section", "Ideas", "init", "--file", "x.md", "--title", "t"], None);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("after init"), "{err}");
    assert!(!dir.join("x.md").exists());
    fs::remove_dir_all(&dir).unwrap();
}

fn init_repo(dir: &Path) {
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["config", "user.name", "t"]);
    git(dir, &["config", "user.email", "t@example.com"]);
}

#[test]
fn check_reports_each_ref_and_flags_words_the_facts_contradict() {
    let root = tmp("check");
    let (origin, repo, bin) = (root.join("origin.git"), root.join("repo"), root.join("bin"));
    git(&root, &["init", "-q", "--bare", "-b", "main", origin.to_str().unwrap()]);
    fs::create_dir_all(repo.join("docs")).unwrap();
    init_repo(&repo);
    fs::write(repo.join("a.txt"), "a").unwrap();
    git(&repo, &["add", "a.txt"]);
    git(&repo, &["commit", "-q", "-m", "a"]);
    let sha = git(&repo, &["rev-parse", "--short=8", "HEAD"]).trim().to_string();
    git(&repo, &["remote", "add", "origin", origin.to_str().unwrap()]);
    git(&repo, &["push", "-q", "origin", "main", "main:fix/km-away"]);
    git(&repo, &["fetch", "-q", "origin"]);
    git(&repo, &["remote", "set-head", "origin", "main"]);
    let b = format!(
        "# Board\n\n## Open\n\n- {sha} is not in main yet.\n- PR #12 OPEN.\n- fix/km-away NOT pushed.\n- [x] PR #12 OPEN, closed.\n- No refs here.\n"
    );
    fs::write(repo.join("docs/board.md"), b).unwrap();
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("gh"), "#!/bin/sh\necho '{\"mergedAt\":\"2026-10-13T18:19:00Z\",\"state\":\"MERGED\"}'\n").unwrap();
    Command::new("chmod").args(["+x", bin.join("gh").to_str().unwrap()]).status().unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let o = Command::new(env!("CARGO_BIN_EXE_board")).current_dir(&repo).arg("check").env("PATH", &path).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(out.contains("3 open items name refs, 3 flagged"), "{out}");
    assert!(out.contains(&format!("  {sha}  on origin/fix/km-away, origin/main\n  ! says \"not in\" but {sha} is on origin/main")), "{out}");
    assert!(out.contains("  #12  MERGED 2026-10-13T18:19:00Z\n  ! says \"OPEN\" but #12 is MERGED"), "{out}");
    assert!(out.contains("  fix/km-away  branch: local no, origin yes\n  ! says \"not pushed\" but branch fix/km-away is on origin"), "{out}");
}

#[test]
fn check_takes_named_items_and_flagged_ones_and_shows_hidden_characters_as_escapes() {
    let root = tmp("check-at");
    let (repo, bin, calls) = (root.join("repo"), root.join("bin"), root.join("calls"));
    fs::create_dir_all(repo.join("docs")).unwrap();
    init_repo(&repo);
    let b = "# Board\n\n## Open\n\n- Alpha: PR #11 OPEN.\n- Beta: PR #12 merged, a question not in the ask.\n- Gamma \u{1b}[2J\u{202e} PR #13 OPEN.\n- Delta: no refs here.\n";
    fs::write(repo.join("docs/board.md"), b).unwrap();
    fs::create_dir_all(&bin).unwrap();
    let gh = format!("#!/bin/sh\necho \"$3\" >> {}\necho '{{\"mergedAt\":\"2026-10-13T18:19:00Z\",\"state\":\"MERGED\"}}'\n", calls.display());
    fs::write(bin.join("gh"), gh).unwrap();
    Command::new("chmod").args(["+x", bin.join("gh").to_str().unwrap()]).status().unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let check = |args: &[&str]| {
        let _ = fs::remove_file(&calls);
        let o = Command::new(env!("CARGO_BIN_EXE_board")).current_dir(&repo).arg("check").args(args).env("PATH", &path).output().unwrap();
        let asked = fs::read_to_string(&calls).unwrap_or_default();
        (o.status.code(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap(), asked)
    };
    // Only the named items, and gh is asked about no other; an item without refs is not silent.
    let (code, out, err, asked) = check(&["--at", "Delta", "--at=Beta"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(out.contains("1 open items name refs, 0 flagged"), "{out}");
    assert!(out.contains("line 6 \"Beta\"\n  #12  MERGED") && out.contains("line 8 \"Delta\"\n  names no sha"), "{out}");
    assert!(!out.contains("Alpha") && !out.contains("Gamma"), "{out}");
    assert_eq!(asked, "12\n");
    // Only the flagged items; "not in the ask" is no flag.
    let (code, out, _, _) = check(&["--flagged"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("3 open items name refs, 2 flagged"), "{out}");
    assert!(out.contains("Alpha") && out.contains("Gamma") && !out.contains("Beta") && !out.contains("Delta"), "{out}");
    // Board text reaches the terminal as escapes, and JSON still decodes to it.
    assert!(out.contains("\\u{1b}[2J\\u{202e}") && !out.contains(['\u{1b}', '\u{202e}']), "{out:?}");
    let (_, out, _, _) = check(&["--json", "--at", "Gamma"]);
    assert!(out.contains("\\u001b[2J\\u202e") && !out.contains(['\u{1b}', '\u{202e}']), "{out:?}");
    // The other three ways out: a refusal on stderr, the diff of a dry run and the JSON of `items`.
    let (code, _, err, _) = check(&["--at", "PR #13"]);
    assert_eq!(code, Some(1), "{err}");
    assert!(err.contains("\\u{1b}[2J\\u{202e}") && !err.contains(['\u{1b}', '\u{202e}']), "{err:?}");
    let (code, out, err) = board(&repo, &["edit", "Delta", "--append", "More.", "--dry-run"], None);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("\\u{1b}[2J\\u{202e}") && !out.contains(['\u{1b}', '\u{202e}']), "{out:?}");
    let (code, out, err) = board(&repo, &["items", "Open", "--json"], None);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("\\u001b[2J\\u202e") && !out.contains(['\u{1b}', '\u{202e}']), "{out:?}");
    // A lead that names nothing stops the run before any question to gh; `--at` before the verb works too.
    let (code, _, err, asked) = check(&["--at", "Alpha", "--at", "Omega"]);
    assert_eq!((code, asked.as_str()), (Some(1), ""), "{err}");
    assert!(err.contains("no open item starts with \"Omega\""), "{err}");
    let (code, out, _) = board(&repo, &["--at", "Delta", "check"], None);
    assert!(code == 0 && out.contains("Delta") && !out.contains("Alpha"), "{out}");
    let (code, _, err) = board(&repo, &["check", "--flagged", "--wishlist", "w.md"], None);
    assert_eq!(code, 2, "{err}");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_resume_that_drops_the_block_writes_nothing_and_prepend_keeps_it() {
    let repo = ops_repo_with("resume-guard", BOARD);
    let path = repo.join("docs/board.md");
    let (code, out, err) = board(&repo, &["resume", "Monday only."], None);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("words") && err.contains("--replace-all"), "{err}");
    assert_eq!(fs::read_to_string(&path).unwrap(), BOARD);
    ok(&repo, &["resume", "--prepend", "Monday first.", "--commit"]);
    let t = fs::read_to_string(&path).unwrap();
    assert!(t.contains("- **Resume here (2026-10-12):** Monday first. Task 1 done. **Next: Task 2**."), "{t}");
    ok(&repo, &["resume", "--append=Friday last."]);
    let t = fs::read_to_string(&path).unwrap();
    assert!(t.contains("Resume from Task 2.* Friday last.\n"), "{t}");
    for bad in [
        &["resume", "x", "--prepend", "y"][..],
        &["resume", "--prepend", "x", "--append", "y"],
        &["resume", "--append", "x", "--replace-all"],
        &["resume", "--replace", "a", "--with", "b", "--prepend", "x"],
        &["edit", "Old finding", "--prepend", "x"],
    ] {
        let (code, _, err) = board(&repo, bad, None);
        assert_eq!(code, 2, "{bad:?}: {err}");
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), t);
    ok(&repo, &["resume", "Monday only.", "--replace-all"]);
    assert!(fs::read_to_string(&path).unwrap().contains("- **Resume here (2026-10-12):** Monday only.\n"));
    fs::remove_dir_all(&repo).unwrap();
}

#[test]
fn check_tests_branch_claims_against_the_prs_merge_in_its_own_repo() {
    let root = tmp("check-claims");
    let (repo, bin) = (root.join("repo"), root.join("bin"));
    fs::create_dir_all(repo.join("docs")).unwrap();
    init_repo(&repo);
    let b = "# Board\n\n## Open\n\n- Backend PR #12 is merged into dev. It is not in qa, nor in production.\n- PR #13 is not in dev.\n";
    fs::write(repo.join("docs/board.md"), b).unwrap();
    fs::create_dir_all(&bin).unwrap();
    // pr view: merged; compare: dev holds the merge, qa does not, production is no branch (404)
    let gh = r#"#!/bin/sh
case "$*" in
  "pr view 12 "*"--repo o/backend") echo '{"mergeCommit":{"oid":"1111111aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},"mergedAt":"2026-11-03T08:07:15Z","state":"MERGED"}' ;;
  "pr view 13 "*) echo '{"mergeCommit":{"oid":"2222222bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"},"mergedAt":"2026-11-03T08:07:15Z","state":"MERGED"}' ;;
  *compare/dev...*) echo behind ;;
  *compare/qa...*) echo diverged ;;
  *compare/*) echo 'gh: Not Found (HTTP 404)' >&2; exit 1 ;;
  *) echo "unexpected: $*" >&2; exit 1 ;;
esac
"#;
    fs::write(bin.join("gh"), gh).unwrap();
    Command::new("chmod").args(["+x", bin.join("gh").to_str().unwrap()]).status().unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let o = Command::new(env!("CARGO_BIN_EXE_board"))
        .current_dir(&repo)
        .args(["check", "--repo", "backend=o/backend"])
        .env("PATH", &path)
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "{out}{}", String::from_utf8_lossy(&o.stderr));
    assert!(out.contains("2 open items name refs, 1 flagged"), "{out}");
    assert!(out.contains("  o/backend#12  merge 1111111: on dev, not on qa\n"), "{out}");
    assert!(out.contains("  #13  merge 2222222: on dev\n  ! says \"not in dev\" but #13's merge 2222222 is on dev"), "{out}");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn check_takes_a_token_that_names_a_transcript_or_a_session_folder_for_a_session_id() {
    let root = tmp("check-sessions");
    let repo = root.join("repo");
    fs::create_dir_all(repo.join("docs")).unwrap();
    init_repo(&repo);
    fs::write(repo.join("a.txt"), "a").unwrap();
    git(&repo, &["add", "a.txt"]);
    git(&repo, &["commit", "-q", "-m", "a"]);
    let sha = git(&repo, &["rev-parse", "--short=8", "HEAD"]).trim().to_string();
    // a Claude Code transcript for each id, one of them named like the real commit, and a Copilot session folder
    let (claude, copilot) = (root.join("claude"), root.join("copilot"));
    fs::create_dir_all(claude.join("-proj")).unwrap();
    for id in ["1a2b3c4d", sha.as_str()] {
        fs::write(claude.join(format!("-proj/{id}-0000-4000-8000-000000000000.jsonl")), "").unwrap();
    }
    fs::create_dir_all(copilot.join("5e6f7a8b-0000-4000-8000-000000000000")).unwrap();
    // The word is built apart, so that a text scan for session ids finds no id in this file.
    let word = "session";
    let b = format!(
        "# Board\n\n## Open\n\n- Seen in {word} 1a2b3c4d and again in the retro of 1a2b3c4d, plus owner 5e6f7a8b, {word} 9c0d1e2f. Built in {sha}, not in deadbee1.\n"
    );
    fs::write(repo.join("docs/board.md"), b).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_board"))
        .current_dir(&repo)
        .arg("check")
        .env("BOARD_CLAUDE_PROJECTS", &claude)
        .env("BOARD_COPILOT_SESSIONS", &copilot)
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "{out}{}", String::from_utf8_lossy(&o.stderr));
    assert!(out.contains(&format!("  {sha}  on no origin branch\n")), "a sha in the clone stays a sha: {out}");
    assert!(out.contains("  deadbee1  not in this clone\n"), "a token with no transcript stays a sha: {out}");
    assert!(!out.contains("  1a2b3c4d  ") && !out.contains("  5e6f7a8b  "), "a session id is no sha: {out}");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn check_wishlist_lists_the_tool_repos_commits_and_bumps_since_the_entry() {
    let root = tmp("check-wishlist");
    let tool = root.join("repos/alpha");
    fs::create_dir_all(&tool).unwrap();
    init_repo(&tool);
    for (v, date) in [("0.1.0", "2026-10-01T12:00:00"), ("0.2.0", "2026-10-15T12:00:00")] {
        fs::write(tool.join("Cargo.toml"), format!("[package]\nname = \"alpha\"\nversion = \"{v}\"\n")).unwrap();
        git(&tool, &["add", "Cargo.toml"]);
        let o = Command::new("git")
            .current_dir(&tool)
            .args(["commit", "-q", "-m", &format!("alpha {v}")])
            .env("GIT_AUTHOR_DATE", date)
            .env("GIT_COMMITTER_DATE", date)
            .status()
            .unwrap();
        assert!(o.success());
    }
    let w = "# W\n\n## 1. `alpha` — BUILT 2026-10-01\n\n## Evidence added to 1 (`alpha`), 2026-10-14 — a new verb\n\nbody\n\n## 2. `gamma`: no repo, 2026-10-14\n";
    fs::write(root.join("w.md"), w).unwrap();
    let (code, out, err) = board(&root, &["check", "--wishlist", "w.md", "--repos", "repos"], None);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("— 2 headings not marked BUILT"), "{out}");
    let sha = git(&tool, &["rev-parse", "--short", "HEAD"]).trim().to_string();
    assert!(out.contains(&format!("  alpha: 1 commits since 2026-10-14; maybe done: alpha 0.2.0 {sha}, 2026-10-15\n    {sha} 2026-10-15 alpha 0.2.0")), "{out}");
    assert!(out.contains("  no tool repo (tried gamma)"), "{out}");
}

#[test]
fn add_stdin_puts_each_open_ledger_deferral_on_the_board_in_one_edit() {
    let dir = tmp("stdin");
    fs::write(dir.join("board.md"), "# B\n\n## Deferred\n\n- Old. Src.\n\n## Next\n").unwrap();
    let input = "## Plan (p.md)\n\n1. FIX-WAVE CANDIDATE First thing\n2. Done thing [resolved: fixed]\n4. process: controller note\n5. Fifth thing.\n";
    let mut c = Command::new(env!("CARGO_BIN_EXE_board"))
        .current_dir(&dir)
        .args(["add", "--stdin", "--section", "Deferred", "--prefix", "(P deferral {n})", "--source", "plan p, deferral {n}", "--skip", "process:"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stdout));
    assert_eq!(
        fs::read_to_string(dir.join("board.md")).unwrap(),
        "# B\n\n## Deferred\n\n- Old. Src.\n- (P deferral 1) First thing. plan p, deferral 1.\n- (P deferral 5) Fifth thing. plan p, deferral 5.\n\n## Next\n"
    );
}

#[test]
fn init_then_resume_and_commit_in_an_empty_repo_and_init_refuses_an_existing_board() {
    let repo = tmp("init");
    init_repo(&repo);
    let (code, out, err) = board(&repo, &["init", "--title", "demo"], None);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("docs/board.md"), "{out}");
    let (code, _, err) = board(&repo, &["resume", "Task 1 is done."], None);
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = board(&repo, &["commit", "-m", "board"], None);
    assert_eq!(code, 0, "{err}");
    let before = fs::read_to_string(repo.join("docs/board.md")).unwrap();
    let (code, _, err) = board(&repo, &["init"], None);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("already exists"), "{err}");
    assert_eq!(fs::read_to_string(repo.join("docs/board.md")).unwrap(), before);
    fs::remove_dir_all(&repo).unwrap();
}

#[test]
fn commit_takes_its_trailer_from_git_config_when_the_environment_has_none() {
    let repo = tmp("trailer");
    init_repo(&repo);
    fs::create_dir_all(repo.join("docs")).unwrap();
    fs::write(repo.join("docs/board.md"), BOARD).unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    git(&repo, &["config", "board.trailer", "Co-Authored-By: A <a@example.com>\nClaude-Session: s1"]);
    board(&repo, &["edit", "Foundation", "--append", "x"], None);
    let (code, _, err) = board(&repo, &["commit", "-m", "one"], None);
    assert_eq!(code, 0, "{err}");
    assert!(!err.contains("without a trailer"), "{err}");
    assert_eq!(git(&repo, &["log", "-1", "--format=%B"]).trim(), "one\n\nCo-Authored-By: A <a@example.com>\nClaude-Session: s1");
    // the environment still wins
    board(&repo, &["edit", "Foundation", "--append", "y"], None);
    let (code, _, err) = board(&repo, &["commit", "-m", "two"], Some("Co-Authored-By: B <b@example.com>"));
    assert_eq!(code, 0, "{err}");
    assert_eq!(git(&repo, &["log", "-1", "--format=%B"]).trim(), "two\n\nCo-Authored-By: B <b@example.com>");
    fs::remove_dir_all(&repo).unwrap();
}

#[test]
fn remap_rewrites_cited_hashes_from_a_commit_map_and_reports_each() {
    let repo = tmp("remap");
    init_repo(&repo);
    fs::create_dir_all(repo.join("docs")).unwrap();
    let cited = "## Open\n\n- [ ] Fix in dedebc9 (was a28756d).\n";
    fs::write(repo.join("docs/board.md"), cited).unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    let map = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/filter-repo.commit-map");
    let (code, out, err) = board(&repo, &["remap", "--commit-map", map, "--dry-run"], None);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("line 3: dedebc9 → 619a380") && out.contains("+- [ ] Fix in 619a380 (was a28756d)."), "{out}");
    assert_eq!(fs::read_to_string(repo.join("docs/board.md")).unwrap(), cited);
    let (code, out, err) = board(&repo, &["remap", "--commit-map", map], None);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("line 3: a28756d was pruned"), "{out}");
    assert_eq!(fs::read_to_string(repo.join("docs/board.md")).unwrap(), "## Open\n\n- [ ] Fix in 619a380 (was a28756d).\n");
    let (code, _, err) = board(&repo, &["remap", "--from", "619a380"], None);
    assert_eq!(code, 2, "{err}");
    fs::remove_dir_all(&repo).unwrap();
}

#[test]
fn an_unrelated_dirty_file_blocks_no_edit_and_commit_takes_only_the_board() {
    let repo = tmp("gate");
    init_repo(&repo);
    fs::create_dir_all(repo.join("docs")).unwrap();
    fs::write(repo.join("docs/board.md"), BOARD).unwrap();
    fs::write(repo.join("tracked.txt"), "0").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    // one modified tracked file and one untracked file, neither of them the board
    fs::write(repo.join("tracked.txt"), "wip").unwrap();
    fs::write(repo.join("scratch.txt"), "wip").unwrap();

    let (code, _, err) = board(&repo, &["add", "New finding", "--source", "Task 1 review", "--section", "Deferred"], None);
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = board(&repo, &["commit", "-m", "board: add"], None);
    assert_eq!(code, 0, "{err}");

    assert_eq!(git(&repo, &["show", "--name-only", "--format=", "HEAD"]).trim(), "docs/board.md");
    let status = git(&repo, &["status", "--porcelain"]);
    assert!(status.contains(" M tracked.txt") && status.contains("?? scratch.txt"), "{status}");
    assert_eq!(fs::read_to_string(repo.join("tracked.txt")).unwrap(), "wip");
    fs::remove_dir_all(&repo).unwrap();
}

const FACTORY: &str = "# B\n\n## For the software factory\n\n- **One:** a\n  \"wrapped\".\n- Two.\n\n## Other\n\n- Three.\n";

#[test]
fn items_prints_numbered_lines_the_count_and_json() {
    let dir = tmp("items");
    fs::write(dir.join("board.md"), FACTORY).unwrap();
    let (code, out, err) = board(&dir, &["items", "For the software"], None);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "1\t**One:** a \"wrapped\".\n2\tTwo.\n");
    let (_, out, _) = board(&dir, &["items", "For the software", "--count"], None);
    assert_eq!(out, "2\n");
    let (_, out, _) = board(&dir, &["items", "For the software", "--json"], None);
    assert_eq!(
        out,
        "[{\"n\":1,\"line\":5,\"text\":\"**One:** a \\\"wrapped\\\".\",\"raw\":\"- **One:** a\\n  \\\"wrapped\\\".\"},{\"n\":2,\"line\":7,\"text\":\"Two.\",\"raw\":\"- Two.\"}]\n"
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn move_puts_an_item_under_another_heading_with_its_text_byte_for_byte() {
    let dir = tmp("move");
    fs::write(dir.join("board.md"), FACTORY).unwrap();
    let (code, out, err) = board(&dir, &["move", "**One:**", "--section", "Other"], None);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("move"), "{out}");
    assert_eq!(
        fs::read_to_string(dir.join("board.md")).unwrap(),
        "# B\n\n## For the software factory\n\n- Two.\n\n## Other\n\n- Three.\n- **One:** a\n  \"wrapped\".\n"
    );
    let (code, _, err) = board(&dir, &["move", "Two"], None);
    assert_eq!(code, 2, "{err}");
    fs::remove_dir_all(&dir).unwrap();
}

/// `board` with stdin; (exit code, stdout, stderr).
fn board_stdin(dir: &Path, args: &[&str], input: &str) -> (i32, String, String) {
    use std::io::Write;
    let mut c = Command::new(env!("CARGO_BIN_EXE_board"))
        .current_dir(dir)
        .args(args)
        .env_remove("BOARD_TRAILER")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into())
}

#[test]
fn append_stdin_with_commit_marks_the_items_and_commits_only_the_board() {
    let repo = tmp("append-commit");
    init_repo(&repo);
    fs::create_dir_all(repo.join("docs")).unwrap();
    fs::write(repo.join("docs/board.md"), FACTORY).unwrap();
    fs::write(repo.join("other.txt"), "0").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    fs::write(repo.join("other.txt"), "wip").unwrap();
    let args = ["append", "--section", "For the software", "--stdin", "--commit", "-m", "mark"];
    let (code, out, err) = board_stdin(&repo, &args, "2\t(harvested)\n");
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("append: 1 item of \"For the software factory\"") && out.contains("committed"), "{out}");
    assert!(fs::read_to_string(repo.join("docs/board.md")).unwrap().contains("- Two. (harvested)\n"));
    assert_eq!(git(&repo, &["show", "--name-only", "--format=%s", "HEAD"]).trim(), "mark\n\ndocs/board.md");
    assert_eq!(git(&repo, &["status", "--porcelain"]), " M other.txt\n");
    fs::remove_dir_all(&repo).unwrap();
}

#[test]
fn commit_flag_refuses_a_dirty_board_before_editing() {
    let repo = tmp("commit-dirty");
    init_repo(&repo);
    fs::create_dir_all(repo.join("docs")).unwrap();
    fs::write(repo.join("docs/board.md"), FACTORY).unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    let theirs = FACTORY.replace("- Three.", "- Three. (another session's mark)");
    fs::write(repo.join("docs/board.md"), &theirs).unwrap();
    let (code, _, err) = board(&repo, &["edit", "Two", "--append", "x", "--commit"], None);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("uncommitted changes"), "{err}");
    assert_eq!(fs::read_to_string(repo.join("docs/board.md")).unwrap(), theirs);
    assert_eq!(git(&repo, &["rev-list", "--count", "HEAD"]).trim(), "1");
    fs::remove_dir_all(&repo).unwrap();
}

// ---------- the commit subject comes from the ops the verbs recorded ----------

const OPS_BOARD: &str = "# B\n\n## Open\n\n- Fix the login. retro of 2026-11-13, the housekeeping pass.\n- Keep this one. Src.\n- Last one, a long enough line to hold forty characters of its own text. Src.\n\n## Later\n\n- Parked. Src.\n";
const OPS_SRC: &str = "retro of 2026-11-13, the housekeeping pass";

/// A repo with `OPS_BOARD` committed.
fn ops_repo(name: &str) -> PathBuf {
    ops_repo_with(name, OPS_BOARD)
}

fn ops_repo_with(name: &str, board: &str) -> PathBuf {
    let repo = tmp(name);
    init_repo(&repo);
    fs::create_dir_all(repo.join("docs")).unwrap();
    fs::write(repo.join("docs/board.md"), board).unwrap();
    git(&repo, &["add", "docs/board.md"]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    repo
}

fn subject(repo: &Path) -> String {
    git(repo, &["log", "-1", "--format=%s"]).trim().to_string()
}

/// Run `board`, which must exit 0.
fn ok(repo: &Path, args: &[&str]) {
    let (code, _, err) = board(repo, args, None);
    assert_eq!(code, 0, "{args:?}: {err}");
}

#[test]
fn a_close_and_an_add_with_the_same_source_are_committed_as_close_and_add() {
    // the case of the review: the diff cannot tell this from an edit of the closed item
    let repo = ops_repo("ops-close-add");
    ok(&repo, &["close", "Fix the login", "--delete"]);
    ok(&repo, &["add", "Add a dark mode toggle to settings.", "--source", OPS_SRC, "--section", "Open"]);
    ok(&repo, &["commit"]);
    assert_eq!(subject(&repo), "board: add \"Add a dark mode toggle to settings\"; close \"Fix the login\"");
    fs::remove_dir_all(&repo).unwrap();
}

#[test]
fn an_edit_that_rewrites_the_lead_is_committed_as_edit_whatever_the_lead() {
    // the shape of three commits of a real board, replayed as verb calls
    let repo = ops_repo("ops-edit");
    ok(&repo, &["edit", "Last one", "--replace", "Last one, a long", "--with", "Final one, a long"]);
    ok(&repo, &["commit"]);
    assert_eq!(subject(&repo), "board: edit \"Final one, a long enough line to hold forty charac…\"");
    // a short item whose lead is all of its words
    ok(&repo, &["edit", "Parked", "--as", "Shelved. Src."]);
    ok(&repo, &["commit"]);
    assert_eq!(subject(&repo), "board: edit \"Shelved\"");
    // --commit names its own op the same way
    ok(&repo, &["edit", "Keep this one", "--as", "Kept. Other.", "--commit"]);
    assert_eq!(subject(&repo), "board: edit \"Kept\"");
    fs::remove_dir_all(&repo).unwrap();
}

#[test]
fn an_edit_that_changes_the_title_is_named_as_the_same_change_by_hand_is() {
    // the probe of the 0.13.0 review: the verb named the old title, the hand edit the new one
    let board = "# B\n\n## Open\n\n- (tagx) Old words here. Src.\n";
    let (by_verb, by_hand) = (ops_repo_with("ops-title-verb", board), ops_repo_with("ops-title-hand", board));
    ok(&by_verb, &["edit", "(tagx)", "--replace", "Old words", "--with", "New words"]);
    ok(&by_verb, &["commit"]);
    fs::write(by_hand.join("docs/board.md"), board.replace("Old words", "New words")).unwrap();
    ok(&by_hand, &["commit"]);
    assert_eq!(subject(&by_verb), "board: edit \"(tagx) New words here\"");
    assert_eq!(subject(&by_verb), subject(&by_hand));
    fs::remove_dir_all(&by_verb).unwrap();
    fs::remove_dir_all(&by_hand).unwrap();
}

#[test]
fn a_move_is_named_in_the_subject() {
    let repo = ops_repo("ops-move");
    ok(&repo, &["move", "Parked", "--section", "Open"]);
    ok(&repo, &["commit"]);
    assert_eq!(subject(&repo), "board: move \"Parked\"");
    ok(&repo, &["move", "Fix the login", "--section", "Later", "--commit"]);
    assert_eq!(subject(&repo), "board: move \"Fix the login\"");
    fs::remove_dir_all(&repo).unwrap();
}

#[test]
fn add_stdin_and_init_are_named_too() {
    let repo = ops_repo("ops-stdin");
    let (code, _, err) = board_stdin(&repo, &["add", "--stdin", "--source", "s", "--section", "Open"], "1. First new\n2. Second new\n");
    assert_eq!(code, 0, "{err}");
    ok(&repo, &["commit"]);
    assert_eq!(subject(&repo), "board: add 2 items");
    let fresh = tmp("ops-init");
    init_repo(&fresh);
    ok(&fresh, &["init", "--title", "x"]);
    ok(&fresh, &["commit"]);
    assert_eq!(subject(&fresh), "board: init \"x\"");
    fs::remove_dir_all(&repo).unwrap();
    fs::remove_dir_all(&fresh).unwrap();
}

#[test]
fn a_hand_edit_with_no_ops_is_summarized_from_the_diff() {
    let repo = ops_repo("ops-hand");
    let hand = OPS_BOARD.replace("- Fix the login.", "- Add a dark mode toggle to settings.");
    fs::write(repo.join("docs/board.md"), hand).unwrap();
    ok(&repo, &["commit"]);
    let s = subject(&repo);
    assert!(s.contains("add \"Add a dark mode toggle") && s.contains("close \"Fix the login"), "{s}");
    fs::remove_dir_all(&repo).unwrap();
}

#[test]
fn ops_left_by_an_edit_that_never_reached_a_commit_are_ignored_and_cleared_at_the_next_commit() {
    let repo = ops_repo("ops-stale");
    let record = repo.join(".git/board-ops");
    ok(&repo, &["add", "Reverted item.", "--source", "s", "--section", "Open"]);
    assert!(record.is_file());
    git(&repo, &["checkout", "--", "docs/board.md"]);
    // the record is still there, and nothing changed: there is nothing to commit
    let (code, _, err) = board(&repo, &["commit"], None);
    assert_eq!(code, 1, "{err}");
    assert!(record.is_file());
    // a hand edit now is not what the record says
    fs::write(repo.join("docs/board.md"), OPS_BOARD.replace("- Keep this one. Src.", "- Hand edited. Src.")).unwrap();
    ok(&repo, &["commit"]);
    let s = subject(&repo);
    assert!(s.contains("Hand edited") && !s.contains("Reverted"), "{s}");
    assert!(!record.exists(), "the commit clears the record");
    // junk in the record is no record either
    fs::write(&record, "not\ta\trecord\n1\t2\t3\n").unwrap();
    ok(&repo, &["close", "Parked", "--delete"]);
    ok(&repo, &["commit"]);
    assert_eq!(subject(&repo), "board: close \"Parked\"");
    fs::remove_dir_all(&repo).unwrap();
}

#[test]
fn each_repo_keeps_its_own_ops_in_its_own_git_dir() {
    let (a, b) = (ops_repo("ops-a"), ops_repo("ops-b"));
    ok(&a, &["close", "Keep this one", "--delete"]);
    ok(&b, &["add", "Only in b.", "--source", "s", "--section", "Open"]);
    let (ra, rb) = (fs::read_to_string(a.join(".git/board-ops")).unwrap(), fs::read_to_string(b.join(".git/board-ops")).unwrap());
    assert!(ra.contains("\tclose\t") && !ra.contains("\tadd\t"), "{ra}");
    assert!(rb.contains("\tadd\t") && !rb.contains("\tclose\t"), "{rb}");
    ok(&b, &["commit"]);
    ok(&a, &["commit"]);
    assert_eq!(subject(&a), "board: close \"Keep this one\"");
    assert_eq!(subject(&b), "board: add \"Only in b\"");
    fs::remove_dir_all(&a).unwrap();
    fs::remove_dir_all(&b).unwrap();
}

#[test]
fn the_subject_names_the_item_that_was_acted_on_not_the_prefix_that_was_typed() {
    let repo = ops_repo("ops-names");
    // close, through --commit
    ok(&repo, &["close", "Ke", "--delete", "--commit"]);
    assert_eq!(subject(&repo), "board: close \"Keep this one\"");
    // edit by a prefix
    ok(&repo, &["edit", "Last", "--append", "Extra."]);
    ok(&repo, &["commit"]);
    let s = subject(&repo);
    assert!(s.starts_with("board: edit \"Last one, a long enough line to hold forty charact"), "{s}");
    // move by a prefix, through --commit
    ok(&repo, &["move", "Park", "--section", "Open", "--commit"]);
    assert_eq!(subject(&repo), "board: move \"Parked\"");
    // asked by its number
    ok(&repo, &["ask", "Q-1: which one?", "--when", "before release"]);
    ok(&repo, &["commit"]);
    assert_eq!(subject(&repo), "board: ask \"before release\"");
    // a second trigger goes into the section that now exists
    ok(&repo, &["ask", "Q-2: next?", "--when", "after release"]);
    ok(&repo, &["commit"]);
    assert_eq!(subject(&repo), "board: ask \"after release\"");
    ok(&repo, &["asked", "1", "--ruling", "96"]);
    ok(&repo, &["commit"]);
    assert_eq!(subject(&repo), "board: asked \"before release\"");
    fs::remove_dir_all(&repo).unwrap();
}

#[test]
fn the_same_add_twice_with_a_revert_between_is_one_add() {
    // two writes between the same two board texts: the record holds both, and only the second is in this commit
    let repo = ops_repo("ops-twice");
    let add = ["add", "Gamma item.", "--source", "s", "--section", "Open"];
    ok(&repo, &add);
    git(&repo, &["checkout", "--", "docs/board.md"]);
    ok(&repo, &add);
    ok(&repo, &["commit"]);
    assert_eq!(subject(&repo), "board: add \"Gamma item\"");
    fs::remove_dir_all(&repo).unwrap();
}
