//! `board hook` through the binary: the PreToolUse payload on stdin, exit 2 and a message on stderr to refuse.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("board-hook-{}-{name}", std::process::id()));
    if d.exists() {
        fs::remove_dir_all(&d).unwrap();
    }
    fs::create_dir_all(&d).unwrap();
    fs::canonicalize(d).unwrap()
}

/// A project with a `.git` directory (no git needed: the hook only looks for the entry) and a board.
fn project(name: &str, with_board: bool) -> PathBuf {
    let d = tmp(name);
    fs::create_dir_all(d.join(".git")).unwrap();
    fs::create_dir_all(d.join("docs")).unwrap();
    if with_board {
        fs::write(d.join("docs/board.md"), "# Board\n").unwrap();
    }
    d
}

fn js(p: &Path) -> String {
    format!("{:?}", p.to_str().unwrap())
}

fn payload(tool: &str, field: &str, file: &str, cwd: &Path) -> String {
    format!(
        r#"{{"session_id":"s","cwd":{},"hook_event_name":"PreToolUse","tool_name":"{tool}","tool_input":{{"{field}":{file},"old_string":"a","new_string":"b"}}}}"#,
        js(cwd)
    )
}

fn hook(input: &str, off: Option<&str>) -> (i32, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_board"));
    c.arg("hook").env_remove("BOARD_HOOK_OFF").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(v) = off {
        c.env("BOARD_HOOK_OFF", v);
    }
    let mut child = c.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let _ = stdin.write_all(input.as_bytes());
    drop(stdin);
    let o = child.wait_with_output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into())
}

fn passes(r: (i32, String, String)) {
    assert_eq!(r, (0, String::new(), String::new()), "a pass is exit 0 and silent");
}

#[test]
fn an_edit_of_a_board_is_refused_and_names_board_edit() {
    let d = project("edit", true);
    let board = d.join("docs/board.md");
    let (code, out, err) = hook(&payload("Edit", "file_path", &js(&board), &d), None);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.contains("is a project board"), "{err}");
    assert!(err.contains("board edit \"<lead>\" --replace \"<old>\" --with \"<new>\""), "{err}");
    assert!(err.contains("BOARD_HOOK_OFF=1"), "{err}");
    // A session in another repo must act on this board: every verb example carries --file.
    for verb in ["board add", "board close", "board edit", "board resume", "board section", "board commit"] {
        let line = err.split('`').find(|s| s.starts_with(verb)).unwrap_or_else(|| panic!("no {verb} in {err}"));
        assert!(line.ends_with(&format!("--file {}", js(&board))), "{line}");
    }
    let (code, _, _) = hook(&payload("MultiEdit", "file_path", &js(&board), &d), None);
    assert_eq!(code, 2);
}

#[test]
fn a_write_over_a_board_is_refused() {
    let d = project("write", true);
    let (code, _, err) = hook(&payload("Write", "file_path", &js(&d.join("docs/board.md")), &d), None);
    assert_eq!(code, 2);
    assert!(err.contains("is a project board"), "{err}");
    assert!(err.contains("board add \"<text>\" --source \"<src>\" --section \"<heading>\""), "{err}");
}

#[test]
fn a_write_that_creates_a_board_is_refused_and_names_board_init() {
    let d = project("create", false);
    let (code, _, err) = hook(&payload("Write", "file_path", &js(&d.join("docs/board.md")), &d), None);
    assert_eq!(code, 2);
    assert!(err.contains(&format!("board init [--title \"<project>\"] --file {}", js(&d.join("docs/board.md")))), "{err}");
}

#[test]
fn any_other_file_is_allowed() {
    let d = project("other", true);
    passes(hook(&payload("Edit", "file_path", &js(&d.join("docs/notes.md")), &d), None));
    passes(hook(&payload("Write", "file_path", &js(&d.join("board.md")), &d), None));
    passes(hook(&payload("Edit", "file_path", &js(&d.join("src/docs/board.md.bak")), &d), None));
    let bash = format!(r#"{{"cwd":{},"tool_name":"Bash","tool_input":{{"command":"echo x > docs/board.md"}}}}"#, js(&d));
    passes(hook(&bash, None));
    let read = payload("Read", "file_path", &js(&d.join("docs/board.md")), &d);
    passes(hook(&read, None));
}

#[test]
fn a_new_docs_board_below_the_git_top_is_not_the_project_board() {
    // `board init` writes at the git top, so a new docs/board.md in a subdirectory is not the board `board where` finds.
    let d = project("nested", true);
    fs::create_dir_all(d.join("sub/docs")).unwrap();
    passes(hook(&payload("Write", "file_path", &js(&d.join("sub/docs/board.md")), &d), None));
    // An existing one is a board wherever it is: `board where` finds it from its own directory first.
    fs::write(d.join("sub/docs/board.md"), "# Board\n").unwrap();
    let (code, _, _) = hook(&payload("Edit", "file_path", &js(&d.join("sub/docs/board.md")), &d), None);
    assert_eq!(code, 2);
    // Outside git, a new board is where `board init` would write it: the directory itself.
    let loose = tmp("loose");
    fs::create_dir_all(loose.join("docs")).unwrap();
    let (code, _, err) = hook(&payload("Write", "file_path", &js(&loose.join("docs/board.md")), &loose), None);
    assert_eq!(code, 2);
    assert!(err.contains("board init"), "{err}");
}

#[test]
fn a_notebook_path_is_read_too() {
    let d = project("notebook", true);
    let (code, _, err) = hook(&payload("NotebookEdit", "notebook_path", &js(&d.join("docs/board.md")), &d), None);
    assert_eq!(code, 2);
    assert!(err.contains("is a project board"), "{err}");
}

#[test]
fn a_relative_path_is_read_against_the_cwd() {
    let d = project("relative", true);
    let (code, _, err) = hook(&payload("Edit", "file_path", "\"docs/board.md\"", &d), None);
    assert_eq!(code, 2);
    assert!(err.contains("is a project board"), "{err}");
}

#[test]
fn the_payload_is_read_as_json_and_not_searched_for_text() {
    let d = project("json", true);
    // The text being written names a board before the real path does.
    let tricky = format!(
        r#"{{"cwd":{},"tool_name":"Edit","tool_input":{{"old_string":"\"file_path\":\"{}\"","file_path":{},"new_string":"x"}}}}"#,
        js(&d),
        js(&d.join("docs/board.md")).trim_matches('"').replace('"', "\\\""),
        js(&d.join("docs/notes.md"))
    );
    passes(hook(&tricky, None));
}

#[test]
fn a_payload_the_hook_cannot_read_passes_silently() {
    passes(hook("", None));
    passes(hook("not json", None));
    passes(hook(r#"{"tool_name":"Edit"}"#, None));
    passes(hook(r#"{"tool_name":"Edit","tool_input":{"file_path":7}}"#, None));
    passes(hook(r#"{"tool_name":"Edit","tool_input":{"file_path":"/docs/board.md""#, None));
    passes(hook(&format!("{}{}", "[".repeat(5000), "]".repeat(5000)), None));
}

#[test]
fn board_hook_off_set_to_1_lets_every_edit_through() {
    let d = project("off", true);
    let p = payload("Edit", "file_path", &js(&d.join("docs/board.md")), &d);
    passes(hook(&p, Some("1")));
    let (code, _, _) = hook(&p, Some("0"));
    assert_eq!(code, 2, "only 1 is an opt-out");
    let (code, _, _) = hook(&p, Some(""));
    assert_eq!(code, 2, "an empty value is not an opt-out");
}

/// A JSON `\uXXXX` escape: the backslash is built here so no tool turns it into the character.
fn esc(hex: &str) -> String {
    format!("{}u{hex}", '\\')
}

#[test]
fn an_escaped_non_ascii_path_and_a_surrogate_pair_are_read() {
    let d = project("escapes", false);
    for (dir, escaped) in [("\u{e9}", esc("00e9")), ("\u{1F600}", esc("d83d") + &esc("de00"))] {
        fs::create_dir_all(d.join(dir).join("docs")).unwrap();
        fs::write(d.join(dir).join("docs/board.md"), "# Board\n").unwrap();
        let p = format!(r#"{{"cwd":{},"tool_name":"Edit","tool_input":{{"file_path":"{}/{escaped}/docs/board.md"}}}}"#, js(&d), d.to_str().unwrap());
        let (code, _, err) = hook(&p, None);
        assert_eq!(code, 2, "{escaped}: {err}");
        assert!(err.contains(dir), "{err}");
    }
}

#[test]
fn a_lone_surrogate_is_a_replacement_character_and_not_a_crash() {
    let d = project("surrogate", true);
    let board = js(&d.join("docs/board.md"));
    for odd in [esc("d800") + &esc("0001"), esc("d800") + &esc("d83d") + &esc("de00"), esc("dc00"), esc("d800")] {
        let p = format!(r#"{{"cwd":{},"tool_name":"Edit","tool_input":{{"old_string":"{odd}","file_path":{board}}}}}"#, js(&d));
        let (code, _, err) = hook(&p, None);
        assert_eq!(code, 2, "{odd}: {err}");
        assert!(err.contains("is a project board"), "{err}");
    }
}

#[test]
fn a_board_md_outside_git_is_a_board_and_one_inside_git_is_not() {
    let loose = tmp("loose-board-md");
    fs::write(loose.join("board.md"), "# Board\n").unwrap();
    let (code, _, err) = hook(&payload("Edit", "file_path", &js(&loose.join("board.md")), &loose), None);
    assert_eq!(code, 2);
    assert!(err.contains(&format!("--file {}", js(&loose.join("board.md")))), "{err}");
    // A board.md that does not exist yet is not refused: `board init` writes docs/board.md.
    passes(hook(&payload("Write", "file_path", &js(&loose.join("sub/board.md")), &loose), None));
    let d = project("board-md-in-git", true);
    fs::create_dir_all(d.join("tests/fixtures")).unwrap();
    fs::write(d.join("tests/fixtures/board.md"), "# Fixture\n").unwrap();
    passes(hook(&payload("Edit", "file_path", &js(&d.join("tests/fixtures/board.md")), &d), None));
    passes(hook(&payload("Write", "file_path", &js(&d.join("board.md")), &d), None));
}

#[test]
fn names_are_compared_without_case_and_a_dotdot_path_is_resolved() {
    let d = tmp("case");
    fs::create_dir_all(d.join(".git")).unwrap();
    fs::create_dir_all(d.join("Docs/sub")).unwrap();
    fs::write(d.join("Docs/Board.md"), "# Board\n").unwrap();
    let (code, _, err) = hook(&payload("Edit", "file_path", &js(&d.join("Docs/Board.md")), &d), None);
    assert_eq!(code, 2, "{err}");
    let (code, _, err) = hook(&payload("Edit", "file_path", &js(&d.join("Docs/sub/../Board.md")), &d), None);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains(&format!("--file {}", js(&d.join("Docs/Board.md")))), "the resolved path is named: {err}");
    // A new board under another spelling of the name is still a new board.
    let (code, _, err) = hook(&payload("Write", "file_path", &js(&d.join("DOCS/BOARD.MD")), &d), None);
    assert_eq!(code, 2, "{err}");
}

#[test]
fn a_dotdot_path_through_a_directory_that_does_not_exist_is_resolved_from_its_text() {
    // Write creates `docs/x`, then writes `docs/x/../board.md`, which is `docs/board.md`.
    let d = project("dotdot-missing", true);
    let through = d.join("docs/x/../board.md");
    let (code, _, err) = hook(&payload("Write", "file_path", &js(&through), &d), None);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains(&format!("--file {}", js(&d.join("docs/board.md")))), "the resolved path is named: {err}");
    // the same, relative to the cwd, and with a `.` in it
    let (code, _, err) = hook(&payload("Edit", "file_path", &js(Path::new("./docs/x/../board.md")), &d), None);
    assert_eq!(code, 2, "{err}");
    // `..` that climbs out of docs lands on another file, which passes
    passes(hook(&payload("Write", "file_path", &js(&d.join("docs/x/../../notes.md")), &d), None));
    // a board that does not exist, reached through a missing directory, is still a new board
    let fresh = project("dotdot-missing-new", false);
    let (code, _, err) = hook(&payload("Write", "file_path", &js(&fresh.join("docs/x/../board.md")), &fresh), None);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("a new project board"), "{err}");
}

#[test]
fn a_dotdot_after_a_link_is_the_parent_of_what_the_link_points_to() {
    use std::os::unix::fs::symlink;
    // `docs/link` points outside the project: `docs/link/../board.md` is `<else>/board.md`, not a board.
    let d = project("dotdot-link", false);
    let outside = tmp("dotdot-link-else");
    fs::create_dir_all(outside.join("a")).unwrap();
    symlink(outside.join("a"), d.join("docs/link")).unwrap();
    passes(hook(&payload("Write", "file_path", &js(&d.join("docs/link/../board.md")), &d), None));
    // The other way: `x/link` points into docs, so `x/link/../board.md` is `docs/board.md`, a new board.
    fs::create_dir_all(d.join("docs/sub")).unwrap();
    fs::create_dir_all(d.join("x")).unwrap();
    symlink(d.join("docs/sub"), d.join("x/link")).unwrap();
    let (code, _, err) = hook(&payload("Write", "file_path", &js(&d.join("x/link/../board.md")), &d), None);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains(&format!("--file {}", js(&d.join("docs/board.md")))), "the resolved path is named: {err}");
    assert!(err.contains("a new project board"), "{err}");
}

#[test]
fn a_new_path_through_a_link_is_read_from_the_real_folder_of_the_link() {
    use std::os::unix::fs::symlink;
    // `x/dl` points to `docs`, and there is no board yet: Write makes `docs/board.md`, a new board.
    let d = project("new-through-link", false);
    fs::create_dir_all(d.join("x")).unwrap();
    symlink(d.join("docs"), d.join("x/dl")).unwrap();
    for through in ["x/dl/board.md", "x/dl/new/../board.md"] {
        let (code, _, err) = hook(&payload("Write", "file_path", &js(&d.join(through)), &d), None);
        assert_eq!(code, 2, "{through}: {err}");
        assert!(err.contains(&format!("--file {}", js(&d.join("docs/board.md")))), "the real path is named: {err}");
        assert!(err.contains("a new project board"), "{err}");
    }
    // A link to a folder that is not `docs` makes the same name a plain file.
    fs::create_dir_all(d.join("other")).unwrap();
    symlink(d.join("other"), d.join("x/ol")).unwrap();
    passes(hook(&payload("Write", "file_path", &js(&d.join("x/ol/board.md")), &d), None));
}

#[test]
fn a_new_docs_board_is_refused_when_docs_is_a_link_to_a_folder_with_another_name() {
    use std::os::unix::fs::symlink;
    // `board init` writes `<proj>/docs/board.md` here, whatever the link points to: the text of the path says "new
    // board" (0.13.1 refused it), and the real folder of the link does not.
    let git_top = |name: &str| {
        let q = tmp(name);
        fs::create_dir_all(q.join(".git")).unwrap();
        q
    };
    // The link points to a folder of another repo's top (Q/notes), inside another repo (Q2/sub/docs), or outside git.
    let q = git_top("link-to-notes-q");
    fs::create_dir_all(q.join("notes")).unwrap();
    let q2 = git_top("link-to-notes-q2");
    fs::create_dir_all(q2.join("sub/docs")).unwrap();
    let ext = tmp("link-to-notes-ext");
    fs::create_dir_all(ext.join("e")).unwrap();
    for (name, target) in [("r", q.join("notes")), ("u", q2.join("sub/docs")), ("v", ext.join("e"))] {
        let p = git_top(&format!("link-to-notes-{name}"));
        symlink(target, p.join("docs")).unwrap();
        let (code, _, err) = hook(&payload("Write", "file_path", &js(&p.join("docs/board.md")), &p), None);
        assert_eq!(code, 2, "{name}: {err}");
        assert!(err.contains("a new project board"), "{name}: {err}");
    }
}

#[test]
fn an_existing_board_md_is_a_fixture_when_git_says_so_whatever_path_names_it() {
    use std::os::unix::fs::symlink;
    // `outfx` is in a folder with no git and links to `P/tests/fx`, so git puts `outfx/a/board.md` in P: a fixture.
    let p = project("outfx-p", true);
    fs::create_dir_all(p.join("tests/fx/a")).unwrap();
    fs::write(p.join("tests/fx/a/board.md"), "# Fixture\n").unwrap();
    let outside = tmp("outfx-outside");
    symlink(p.join("tests/fx"), outside.join("outfx")).unwrap();
    let through = outside.join("outfx/a/board.md");
    passes(hook(&payload("Edit", "file_path", &js(&through), &outside), None));
    passes(hook(&payload("Edit", "file_path", "\"board.md\"", through.parent().unwrap()), None));
    passes(hook(&payload("Edit", "file_path", &js(&p.join("tests/fx/a/board.md")), &p), None));
}

#[test]
fn a_dotdot_over_a_missing_folder_names_the_real_path_of_an_existing_board() {
    use std::os::unix::fs::symlink;
    // `pl` links to the project; the board exists, so the message names its real path, not the spelling with the link.
    let p = project("dotdot-name", true);
    let holder = tmp("dotdot-name-holder");
    symlink(&p, holder.join("pl")).unwrap();
    let (code, _, err) = hook(&payload("Edit", "file_path", &js(&holder.join("pl/docs/x/../board.md")), &holder), None);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains(&format!("--file {}", js(&p.join("docs/board.md")))), "the real path is named: {err}");
}

#[test]
fn an_existing_docs_board_is_refused_when_docs_is_a_link_to_a_folder_with_another_name() {
    use std::os::unix::fs::symlink;
    // `board where` in the project names `<proj>/docs/board.md`, whatever `docs` links to. The real path
    // (`Q/notes/board.md`) is a file of a repo, so only the path as written says "board". Same cases as the new board.
    let git_top = |name: &str| {
        let q = tmp(name);
        fs::create_dir_all(q.join(".git")).unwrap();
        q
    };
    let q = git_top("existing-link-q");
    fs::create_dir_all(q.join("notes")).unwrap();
    let q2 = git_top("existing-link-q2");
    fs::create_dir_all(q2.join("sub/docs")).unwrap();
    let ext = tmp("existing-link-ext");
    fs::create_dir_all(ext.join("e")).unwrap();
    for (name, target) in [("r", q.join("notes")), ("u", q2.join("sub/docs")), ("v", ext.join("e"))] {
        fs::write(target.join("board.md"), "# Board\n").unwrap();
        let p = git_top(&format!("existing-link-{name}"));
        symlink(&target, p.join("docs")).unwrap();
        // The message names the real path when that is a board (U and V), else the path as written (R).
        let named = if name == "r" { p.join("docs/board.md") } else { target.join("board.md") };
        for tool in ["Edit", "Write"] {
            let (code, _, err) = hook(&payload(tool, "file_path", &js(&p.join("docs/board.md")), &p), None);
            assert_eq!(code, 2, "{name} {tool}: {err}");
            assert!(err.contains("is a project board"), "{name} {tool}: {err}");
            assert!(err.contains(&format!("--file {}", js(&named))), "{name} {tool}: {err}");
        }
    }
    // The real path alone is a board too: `x/dl` links to `docs`, so `x/dl/board.md` is `docs/board.md`.
    let d = project("existing-link-real", true);
    fs::create_dir_all(d.join("x")).unwrap();
    symlink(d.join("docs"), d.join("x/dl")).unwrap();
    let (code, _, err) = hook(&payload("Edit", "file_path", &js(&d.join("x/dl/board.md")), &d), None);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains(&format!("--file {}", js(&d.join("docs/board.md")))), "the real path is named: {err}");
    // A link to a folder with another name is not a board when neither reading is a board position.
    let p = git_top("existing-link-other");
    fs::create_dir_all(p.join("other")).unwrap();
    fs::write(p.join("other/board.md"), "# Fixture\n").unwrap();
    symlink(p.join("other"), p.join("ol")).unwrap();
    passes(hook(&payload("Edit", "file_path", &js(&p.join("ol/board.md")), &p), None));
}
