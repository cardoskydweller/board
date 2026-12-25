//! Verb tests on synthetic boards. The fixtures in `fixtures/` are made up (an "Example" project): `example_app.*`
//! has the shape of a board with a "Resume here" bullet and plain items, `example_heading.*` has a `## Resume here`
//! heading with a paragraph, `example_sections.*` has dated "Opened" sections, and `example_plan.md` has checkbox
//! items with two-space continuations and a trigger section.

mod common;

use board::verbs::*;
use common::*;

const APP: &str = include_str!("fixtures/example_app.before.md");
const APP_NEXT: &str = include_str!("fixtures/example_app.next.md");
const APP_RESUME: &str = include_str!("fixtures/example_app.resume.md");
const APP_CLOSE: &str = include_str!("fixtures/example_app.close.md");
const HEADING: &str = include_str!("fixtures/example_heading.before.md");
const HEADING_AFTER: &str = include_str!("fixtures/example_heading.after.md");
const SECTIONS: &str = include_str!("fixtures/example_sections.before.md");
const SECTIONS_AFTER: &str = include_str!("fixtures/example_sections.after.md");
const PLAN: &str = include_str!("fixtures/example_plan.md");

// ---------- next ----------

#[test]
fn next_with_plain_task_closes_the_bold_it_opened() {
    let d = "# B\n\n- **Resume here (2026-10-12):** Built X. **Next: Task 2**, then 3. First command: *Resume from Task 2.* Tail.\n";
    let o = next(
        d,
        &NextArgs {
            at: None,
            task: "Task 3",
            command: "Resume from Task 3.",
            note: None,
            since: None,
        },
    )
    .unwrap();
    assert_eq!(
        o.text,
        "# B\n\n- **Resume here (2026-10-12):** Built X. **Next: Task 3**. First command: *Resume from Task 3.* Tail.\n"
    );
}

#[test]
fn next_keeps_a_sentence_wide_bold() {
    let d = "- **Resume here:** Ready. **Next: merge into `main` (owner), then the brainstorm.**\n";
    let o = next(
        d,
        &NextArgs {
            at: None,
            task: "sub-project 2",
            command: "Start sub-project 2.",
            note: None,
            since: None,
        },
    )
    .unwrap();
    assert_eq!(
        o.text,
        "- **Resume here:** Ready. **Next: sub-project 2.** First command: *Start sub-project 2.*\n"
    );
}

#[test]
fn next_task_with_its_own_label_replaces_the_whole_sentence() {
    let d = "- **Resume here:** Done. Next: the app (20a–25), then 26–27. First command in the new session: *old*\n";
    let o = next(
        d,
        &NextArgs {
            at: None,
            task: "**Next: Task 20b**, then 21–25",
            command: "Resume from Task 20b.",
            note: None,
            since: None,
        },
    )
    .unwrap();
    assert_eq!(
        o.text,
        "- **Resume here:** Done. **Next: Task 20b**, then 21–25. First command: *Resume from Task 20b.* First command in the new session: *old*\n"
    );
}

#[test]
fn next_at_rewrites_the_last_label_of_another_block() {
    let d = "## Next — tracks\n\n1. **v2 conversation.** Asked: X. **Next:** M2. Done M2. **Next:** M3 (data rights) — its spec; questions first.\n";
    let o = next(
        d,
        &NextArgs {
            at: Some("**v2 conversation"),
            task: "M4 — its spec",
            command: "Ask M4's gate questions.",
            note: Some("M3 merged."),
            since: None,
        },
    )
    .unwrap();
    assert_eq!(
        o.text,
        "## Next — tracks\n\n1. **v2 conversation.** Asked: X. **Next:** M2. Done M2. M3 merged. **Next:** M4 — its spec. First command: *Ask M4's gate questions.*\n"
    );
}

#[test]
fn next_since_rewrites_or_adds_the_parenthetical() {
    let d = "- **Resume here (2026-10-11, after session 2):** X. **Next: A**. First command: *a*\n";
    let o = next(
        d,
        &NextArgs {
            at: None,
            task: "B",
            command: "b",
            note: None,
            since: Some("2026-10-12, after session 3"),
        },
    )
    .unwrap();
    assert_eq!(
        o.text,
        "- **Resume here (2026-10-12, after session 3):** X. **Next: B**. First command: *b*\n"
    );
    let d = "- **Resume here:** X. **Next: A**. First command: `a`\n";
    let o = next(
        d,
        &NextArgs {
            at: None,
            task: "B",
            command: "b",
            note: None,
            since: Some("2026-10-12"),
        },
    )
    .unwrap();
    assert_eq!(o.text, "- **Resume here (2026-10-12):** X. **Next: B**. First command: `b`\n");
}

#[test]
fn next_refuses_two_resume_blocks() {
    let d = "- **Resume here:** a. Next: x.\n- **Resume here (old):** b. Next: y.\n";
    let e = next(
        d,
        &NextArgs {
            at: None,
            task: "z",
            command: "c",
            note: None,
            since: None,
        },
    )
    .err()
    .unwrap();
    assert!(e.contains("2 blocks") && e.contains("line 1") && e.contains("line 2"), "{e}");
}

#[test]
fn next_refuses_an_unlabelled_next_sentence_it_would_leave_stale() {
    // An older phrasing: "Next is Task 19 (…)", no `Next:` label to rewrite.
    let d = "- **Resume here (2026-10-11):** Done. Next is Task 19 (the Dart package), then the app. Ask first.\n";
    let e = next(
        d,
        &NextArgs {
            at: None,
            task: "Task 20",
            command: "go",
            note: None,
            since: None,
        },
    )
    .err()
    .unwrap();
    assert!(e.contains("Next is Task 19") && e.contains("board resume"), "{e}");
}

#[test]
fn next_writes_note_and_command_literally() {
    let d = "- **Resume here:** X. **Next: A**. First command: *a*\n";
    let note = r"Fixed `a|b` with $1 and \d — **bold**.";
    let o = next(
        d,
        &NextArgs {
            at: None,
            task: "B",
            command: r"grep -E 'x|y' $HOME\n",
            note: Some(note),
            since: None,
        },
    )
    .unwrap();
    assert_eq!(
        o.text,
        format!("- **Resume here:** X. {note} **Next: B**. First command: *grep -E 'x|y' $HOME\\n*\n")
    );
}

// ---------- resume ----------

#[test]
fn resume_refuses_a_labelled_block_beside_a_resume_here_heading() {
    let d = "## Resume here\n\nIntro.\n\n- **Resume here:** a. Next: x.\n";
    let e = resume(d, None, "b", None, ResumeMode::Full).err().unwrap();
    assert!(e.contains("2 blocks") && e.contains("line 3") && e.contains("line 5"), "{e}");
    // a heading whose paragraph is the labelled block is one block
    let d = "## Resume here\n\n**Resume here (x):** old.\n";
    assert_eq!(
        resume(d, None, "new.", None, ResumeMode::ReplaceAll).unwrap().text,
        "## Resume here\n\n**Resume here (x):** new.\n"
    );
}

#[test]
fn resume_refuses_text_that_carries_its_own_label() {
    // The text carried the label, and the board kept both labels.
    let d = "## Resume here\n\n- **Resume here (2026-10-22, session a):** old.\n";
    for body in ["**Resume here (2026-10-23, session b):** new.", "Resume here: new."] {
        let e = resume(d, None, body, None, ResumeMode::Full).err().unwrap();
        assert!(e.contains("--since"), "{e}");
    }
    assert_eq!(
        resume(d, None, "new.", Some("2026-10-23, session b"), ResumeMode::ReplaceAll).unwrap().text,
        "## Resume here\n\n- **Resume here (2026-10-23, session b):** new.\n"
    );
}

const HANDOFF: &str = "## Now\n\n- **Resume here (2026-10-12):** **Parser** merged. Cache next; `docs/plan.md` holds the steps.\n";

#[test]
fn a_full_resume_that_drops_more_than_half_of_the_words_is_refused_with_the_size() {
    // Eight words in the block. One new line keeps none of them.
    let e = resume(HANDOFF, None, "Ship on Monday", None, ResumeMode::Full).err().unwrap();
    assert!(e.contains("drops 8 of the 8 words (46 characters of words)"), "{e}");
    assert!(e.contains("line 3") && e.contains("--replace-all") && e.contains("--prepend"), "{e}");
    let t = resume(HANDOFF, None, "Ship on Monday", None, ResumeMode::ReplaceAll).unwrap().text;
    assert_eq!(t, "## Now\n\n- **Resume here (2026-10-12):** Ship on Monday\n");
    // Half of the words stay (marks, punctuation and case do not count), so this is an edit, not a loss.
    let d = "## Now\n\n- **Resume here:** one two three four.\n";
    resume(d, None, "ONE, **two**", None, ResumeMode::Full).unwrap();
    let e = resume(d, None, "one", None, ResumeMode::Full).err().unwrap();
    assert!(e.contains("drops 3 of the 4 words (12 characters of words)"), "{e}");
    // A word that the block holds two times needs two in the new text.
    let e = resume("- **Resume here:** go go go.\n", None, "go", None, ResumeMode::Full).err().unwrap();
    assert!(e.contains("drops 2 of the 3 words"), "{e}");
}

#[test]
fn prepend_and_append_keep_the_block() {
    let t = resume(HANDOFF, None, "Monday: call the bank.", Some("2026-10-13"), ResumeMode::Prepend).unwrap().text;
    assert_eq!(
        t,
        "## Now\n\n- **Resume here (2026-10-13):** Monday: call the bank. **Parser** merged. Cache next; `docs/plan.md` holds the steps.\n"
    );
    let t = resume(HANDOFF, None, "Then the docs.", None, ResumeMode::Append).unwrap().text;
    assert_eq!(t, HANDOFF.replace("the steps.\n", "the steps. Then the docs.\n"));
    // A block that starts on the line after its label keeps its lines.
    let d = "- **Resume here:**\n  Old line one\n  and two.\n";
    assert_eq!(resume(d, None, "New.", None, ResumeMode::Prepend).unwrap().text, "- **Resume here:** New.\n  Old line one\n  and two.\n");
    assert_eq!(resume(d, None, "New.", None, ResumeMode::Append).unwrap().text, "- **Resume here:**\n  Old line one\n  and two. New.\n");
    // The paragraph under a heading has no label.
    let d = "## Resume here\n\nOld text.\n\n## Open\n";
    assert_eq!(resume(d, None, "New.", None, ResumeMode::Prepend).unwrap().text, "## Resume here\n\nNew. Old text.\n\n## Open\n");
    assert_eq!(resume(d, None, "New.", None, ResumeMode::Append).unwrap().text, "## Resume here\n\nOld text. New.\n\n## Open\n");
}

#[test]
fn the_first_resume_after_init_is_not_refused() {
    let new = init("demo", "2026-10-12", &[]).unwrap();
    let t = resume(&new, None, "Task 1 is done.", None, ResumeMode::Full).unwrap().text;
    assert!(t.contains("- **Resume here (2026-10-12):** Task 1 is done."), "{t}");
}

// ---------- close ----------

#[test]
fn close_deletes_a_multi_line_plain_item_and_its_empty_group() {
    let d = "## A\n\n- one\n\n- two\n  cont\n\n- three\n";
    let o = close(
        d,
        &CloseArgs {
            lead: "two",
            why: None,
            as_text: None,
            delete: false,
            date: "2026-10-12",
        },
    )
    .unwrap();
    assert_eq!(o.text, "## A\n\n- one\n\n- three\n");
}

const BOXES: &str = "## A\n\n- [ ] Synthesis of the first part\n- [ ] Second item\n- [ ] - [x] Doubled item\n";

fn close_boxes<'a>(lead: &'a str, as_text: Option<&'a str>) -> Res {
    close(
        BOXES,
        &CloseArgs {
            lead,
            why: None,
            as_text,
            delete: false,
            date: "2026-10-14",
        },
    )
}

#[test]
fn close_as_does_not_double_a_checkbox_prefix() {
    let o = close_boxes("Synthesis", Some("- [x] **Synthesis** done")).unwrap();
    assert!(o.text.contains("\n- [x] **Synthesis** done\n"), "{}", o.text);
}

#[test]
fn a_lead_may_start_with_the_checkbox() {
    let o = close_boxes("[ ] Second", None).unwrap();
    assert!(o.text.contains("\n- [x] Second item\n"), "{}", o.text);
}

#[test]
fn a_lead_matches_after_a_doubled_checkbox() {
    let o = close_boxes("Doubled", Some("Doubled, fixed")).unwrap();
    assert!(o.text.contains("\n- [x] Doubled, fixed\n"), "{}", o.text);
}

// ---------- ask / asked ----------

#[test]
fn ask_creates_the_section_before_the_next_tracks_heading() {
    let compact = "# B\n## Waiting\n- [ ] a\n\n## Next tracks\n1. x\n";
    let o = ask(compact, "Q1?", "Spec ready").unwrap();
    assert_eq!(
        o.text,
        "# B\n## Waiting\n- [ ] a\n\n## Ask the owner when the moment arrives\nAsk each question when its moment arrives, not before. Each line is a trigger; when the work reaches\nit, ask (AskUserQuestion), record the ruling, strike the line.\n- **Spec ready** → Q1?\n\n## Next tracks\n1. x\n"
    );
    let spaced = "# B\n\n## Now\n\n- a\n\n## Next tracks, in order\n\n1. x\n";
    let o = ask(spaced, "Q1?", "Spec ready").unwrap();
    assert_eq!(
        o.text,
        "# B\n\n## Now\n\n- a\n\n## Ask the owner when the moment arrives\n\nAsk each question when its moment arrives, not before. Each line is a trigger; when the work reaches\nit, ask (AskUserQuestion), record the ruling, strike the line.\n\n- **Spec ready** → Q1?\n\n## Next tracks, in order\n\n1. x\n"
    );
}

// ---------- section ----------

#[test]
fn section_after_the_last_section_goes_to_the_end() {
    let spaced = "# B\n\n## Now\n\n- a\n\n## Last\n\n- z\n";
    let o = section(spaced, &sec("Added", SectionAt::After("Last"))).unwrap();
    assert_eq!(o.text, "# B\n\n## Now\n\n- a\n\n## Last\n\n- z\n\n## Added\n");
    let compact = "# B\n## Last\n- z";
    let o = section(compact, &sec("Added", SectionAt::After("Last"))).unwrap();
    assert_eq!(o.text, "# B\n## Last\n- z\n\n## Added");
}

#[test]
fn section_keeps_a_subsection_inside_the_section_it_follows() {
    let t = "## A\n\n- a\n\n### A1\n\n- a1\n\n## B\n\n- b\n";
    let o = section(t, &sec("C", SectionAt::After("A"))).unwrap();
    assert_eq!(o.text, "## A\n\n- a\n\n### A1\n\n- a1\n\n## C\n\n## B\n\n- b\n");
}

#[test]
fn section_intro_follows_the_boards_blank_line_style() {
    let spaced = "# B\n\n## Now\n\n- a\n\n## Last\n\n- z\n";
    let mut a = sec("Added", SectionAt::Before("Last"));
    a.intro = Some("Why this exists.\nSecond line.");
    let o = section(spaced, &a).unwrap();
    assert_eq!(
        o.text,
        "# B\n\n## Now\n\n- a\n\n## Added\n\nWhy this exists.\nSecond line.\n\n## Last\n\n- z\n"
    );
    let compact = "# B\n## Now\n- a\n\n## Last\n- z\n";
    let o = section(compact, &a).unwrap();
    assert_eq!(
        o.text,
        "# B\n## Now\n- a\n\n## Added\nWhy this exists.\nSecond line.\n\n## Last\n- z\n"
    );
}

// ---------- commit message ----------

#[test]
fn section_intro_rewrites_the_paragraph_under_a_heading_and_refuses_when_there_is_none() {
    let b = "# B\n\n## Opened by a review\n\nOld intro line\nwrapped.\n\n- Item. Src.\n\n## Next\n\n- Other. Src.\n";
    let o = section_intro(b, "Opened by", "New intro.").unwrap();
    assert_eq!(o.text, "# B\n\n## Opened by a review\n\nNew intro.\n\n- Item. Src.\n\n## Next\n\n- Other. Src.\n");
    let e = section_intro(b, "Next", "x").err().unwrap();
    assert!(e.contains("no intro paragraph directly under line 10: Next"), "{e}");
}

#[test]
fn init_writes_a_board_every_verb_takes() {
    let t = init("demo", "2026-10-20", &["Lessons".to_string()]).unwrap();
    assert!(t.starts_with("# Board\n\nEverything open in demo, in one place."), "{t}");
    resume(&t, None, "Task 1 is done.", None, ResumeMode::Full).unwrap();
    let n = NextArgs {
        at: None,
        task: "Task 2",
        command: "Resume from Task 2.",
        note: None,
        since: None,
    };
    next(&t, &n).unwrap();
    add(&t, &add_end("A finding", "a review", "Open", false)).unwrap();
    add(&t, &add_end("A lesson", "session x", "Lessons", false)).unwrap();
}

#[test]
fn init_writes_now_and_open_and_then_each_named_section_empty() {
    let none = init("demo", "2026-10-20", &[]).unwrap();
    assert_eq!(
        none,
        "# Board\n\nEverything open in demo, in one place. An item leaves when it is done; a new one arrives with its source.\n\n\
         ## Now\n\n- **Resume here (2026-10-20):** The board is new.\n\n## Open\n"
    );
    let two = init("demo", "2026-10-20", &["Ideas".to_string(), "Lessons".to_string()]).unwrap();
    assert_eq!(two, format!("{none}\n## Ideas\n\n## Lessons\n"));
}

#[test]
fn init_checks_each_section_heading_as_the_section_verb_does() {
    let s = |v: &[&str]| init("demo", "2026-10-20", &v.iter().map(|x| x.to_string()).collect::<Vec<_>>());
    assert!(s(&[""]).err().unwrap().contains("empty"));
    assert!(s(&["##  "]).err().unwrap().contains("empty"));
    for taken in ["Open", "now", "Board"] {
        assert!(s(&[taken]).err().unwrap().contains("exists already"), "{taken}");
    }
    assert!(s(&["Ideas", "ideas"]).err().unwrap().contains("exists already"));
    // Trimmed of `#`, spaces collapsed, one line.
    let t = s(&["## Big   ideas", "X\n## Now"]).unwrap();
    assert!(t.ends_with("\n## Big ideas\n\n## X ## Now\n"), "{t}");
}

#[test]
fn resume_replace_refuses_a_phrase_not_found_once_and_names_the_block() {
    let d = "- **Resume here (x):** a b a.\n";
    let e = resume_replace(d, None, &[("a", "c")]).err().unwrap();
    assert!(e.contains("occurs 2 times") && e.contains("a b a."), "{e}");
    let e = resume_replace(d, None, &[("z", "c")]).err().unwrap();
    assert!(e.contains("occurs 0 times"), "{e}");
    // a labelled block: the label may be replaced too
    assert_eq!(
        resume_replace(d, None, &[("(x)", "(y)"), (" b", " c")]).unwrap().text,
        "- **Resume here (y):** a c a.\n"
    );
}

const CLOSED_ANCHOR: &str = "# B\n\n## Open\n\n- **Closed 2026-11-03 — (deferral 2) Old title.** why\n- (deferral 3) Other. Src.\n";

#[test]
fn add_after_or_before_a_closed_item_finds_it_by_its_title() {
    let after = AddArgs { text: "New", source: "Src", section: None, at: Where::After("(deferral 2)"), group: false };
    assert_eq!(
        add(CLOSED_ANCHOR, &after).unwrap().text,
        "# B\n\n## Open\n\n- **Closed 2026-11-03 — (deferral 2) Old title.** why\n- New. Src.\n- (deferral 3) Other. Src.\n"
    );
    let before = AddArgs { at: Where::Before("(deferral 2)"), ..after };
    assert!(add(CLOSED_ANCHOR, &before).unwrap().text.contains("\n- New. Src.\n- **Closed 2026-11-03"));
    // close and edit still do not find a closed item by its title
    assert!(edit(CLOSED_ANCHOR, "(deferral 2)", EditOp::Append("x")).is_err());
}

#[test]
fn summary_calls_an_edit_that_rewords_the_title_an_edit_not_a_close() {
    let before = "# B\n\n## Open\n\n- (re-walk 1) On the owner's iPhone: D1 and D2. Src.\n";
    let o = edit(before, "(re-walk 1)", EditOp::Replace("On the owner's iPhone: D1", "Walked on the owner's iPhone: D1")).unwrap();
    let s = summarize(before, &o.text);
    assert!(s.contains("edit \"(re-walk 1)") && !s.contains("close"), "{s}");
    // two different items with the same words before their number are not one item
    let s = summarize("## Open\n\n- (deferral 1) A. Src.\n", "## Open\n\n- (deferral 2) B. Src.\n");
    assert!(s.contains("close") && s.contains("add"), "{s}");
}

#[test]
fn summarize_ops_names_each_recorded_verb_in_the_order_of_a_subject() {
    let op = |v: &str, n: &str| (v.to_string(), n.to_string());
    let s = summarize_ops(&[op("close", "Fix the login"), op("add", "Add a dark mode toggle"), op("move", "**Beta**")]);
    assert_eq!(s, "board: add \"Add a dark mode toggle\"; close \"Fix the login\"; move \"Beta\"");
    let s = summarize_ops(&[op("edit", "A"), op("edit", "B"), op("next", "**Task 3**"), op("intro", "Board")]);
    assert_eq!(s, "board: next Task 3; edit 2 items; intro \"Board\"");
}

#[test]
fn a_hand_edit_is_summarized_from_the_diff_by_the_0_12_0_rules() {
    // a close and an add in the same place that share their source: the diff cannot call it an edit
    let before = "## Open\n\n- Fix the login. retro of 2026-11-13, the housekeeping pass.\n";
    let after = "## Open\n\n- Add a dark mode toggle to settings. retro of 2026-11-13, the housekeeping pass.\n";
    let s = summarize(before, after);
    assert!(s.contains("add \"Add a dark mode toggle") && s.contains("close \"Fix the login"), "{s}");
}

const FACTORY: &str = "# B\n\n## For the software factory\n\nIntro.\n\n- **One:** a\n  wrapped line.\n  - nested, not counted\n- [x] `Two`.\n\n### Later\n\n- Three.\n\n## For the board\n\n- Other.\n";

#[test]
fn items_lists_a_sections_top_level_items_in_board_order() {
    let rows = items(FACTORY, "For the software").unwrap();
    let texts: Vec<&str> = rows.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(texts, ["**One:** a wrapped line. - nested, not counted", "`Two`.", "Three."]);
}

#[test]
fn items_give_each_items_file_line_and_raw_lines_with_the_sub_bullets() {
    let rows = items(FACTORY, "For the software").unwrap();
    let got: Vec<(usize, &str)> = rows.iter().map(|r| (r.line, r.raw.as_str())).collect();
    // lines as `rg -n` numbers them
    assert_eq!(
        got,
        [(7, "- **One:** a\n  wrapped line.\n  - nested, not counted"), (10, "- [x] `Two`."), (14, "- Three.")]
    );
    for r in &rows {
        assert_eq!(FACTORY.lines().nth(r.line - 1), r.raw.lines().next());
    }
}

const MOVABLE: &str = "# B\n\n## Open\n\n- Alpha. Src.\n- **Beta:** b\n  wrapped\n  - sub bullet\n- Gamma. Src.\n\n## Later\n\n- Delta. Src.\n\n## Empty\n\n## Last\n\n- Omega. Src.\n";

#[test]
fn move_item_puts_the_items_lines_at_the_end_of_another_section_untouched() {
    let o = move_item(MOVABLE, "**Beta", "Later").unwrap();
    assert_eq!(
        o.text,
        "# B\n\n## Open\n\n- Alpha. Src.\n- Gamma. Src.\n\n## Later\n\n- Delta. Src.\n- **Beta:** b\n  wrapped\n  - sub bullet\n\n## Empty\n\n## Last\n\n- Omega. Src.\n"
    );
    // an empty section takes it with the board's blank line after the heading
    let o = move_item(MOVABLE, "Alpha", "Empty").unwrap();
    assert!(o.text.contains("## Empty\n\n- Alpha. Src.\n\n## Last"), "{}", o.text);
    // the last section, which ends the file
    let o = move_item(MOVABLE, "Alpha", "Last").unwrap();
    assert!(o.text.ends_with("- Omega. Src.\n- Alpha. Src.\n"), "{}", o.text);
}

#[test]
fn move_item_refuses_a_nested_item_and_a_missing_section() {
    let e = move_item(MOVABLE, "sub bullet", "Later").err().unwrap();
    assert!(e.contains("nested in the item at line 6"), "{e}");
    let e = move_item(MOVABLE, "Alpha", "Nowhere").err().unwrap();
    assert!(e.contains("no heading starts with"), "{e}");
}

const STRUCK: &str = "## Open\n\n- ~~Old~~ — done.\n- [x] Boxed.\n- Live.\n";

fn closing<'a>(lead: &'a str, delete: bool) -> CloseArgs<'a> {
    CloseArgs { lead, why: None, as_text: None, delete, date: "2026-11-13" }
}

#[test]
fn close_delete_removes_an_item_that_is_already_struck_or_ticked_and_plain_close_still_refuses() {
    assert_eq!(close(STRUCK, &closing("Old", true)).unwrap().text, "## Open\n\n- [x] Boxed.\n- Live.\n");
    assert_eq!(close(STRUCK, &closing("[x] Boxed", true)).unwrap().text, "## Open\n\n- ~~Old~~ — done.\n- Live.\n");
    let e = close(STRUCK, &closing("Old", false)).err().unwrap();
    assert!(e.contains("already closed"), "{e}");
}

#[test]
fn an_init_boards_opening_paragraph_is_a_section_intro_of_the_title_heading() {
    let board = init("example-app", "2026-11-13", &[]).unwrap();
    let o = section_intro(&board, "Board", "Everything open in Example, in one place.").unwrap();
    assert!(o.text.starts_with("# Board\n\nEverything open in Example, in one place.\n\n## Now\n"), "{}", o.text);
}

#[test]
fn items_refuses_an_ambiguous_heading_naming_the_candidates() {
    let e = items(FACTORY, "For the").unwrap_err();
    assert!(e.contains("2 headings") && e.contains("For the software factory") && e.contains("For the board"), "{e}");
}

#[test]
fn append_adds_each_text_to_its_numbered_item_as_edit_append_does() {
    let one = edit(FACTORY, "`Two`", EditOp::Append("(m 2)")).unwrap().text;
    let both = edit(&one, "Three", EditOp::Append("(m 3)")).unwrap().text;
    assert_eq!(append(FACTORY, "For the software", "2\t(m 2)\n3\t(m 3)\n").unwrap().text, both);
}

#[test]
fn append_refuses_the_whole_run_on_a_bad_number_or_a_malformed_line() {
    for input in ["1\tok\n4\tno such item\n", "1\tok\nno tab\n", "1\tok\n0\tzero\n", "1\tok\n2\t \n"] {
        assert!(append(FACTORY, "For the software", input).is_err(), "{input:?}");
    }
}

// ---------- ask items share a moment ----------

/// Four `board ask` items with one `--when`.
const SHARED: &str = "# B\n\n## Ask the owner when the moment arrives\n\n- **when the owner is next present, before the spec is approved** → Billing, spec §6 Q1 (changes decision 31): keep one number per account?\n- **when the owner is next present, before the spec is approved** → Billing, spec §6 Q4: a broadcast short of balance.\n- **when the owner is next present, before the spec is approved** → Billing, spec §6 Q2 and Q3 (calls to confirm): keep, or change the numbers?\n- **when the owner is next present, before the spec is approved** → Billing, VAT: is the company registered for VAT?\n";

fn close_why<'a>(lead: &'a str, why: &'a str) -> CloseArgs<'a> {
    CloseArgs { lead, why: Some(why), as_text: None, delete: false, date: "2026-12-01" }
}

#[test]
fn edit_reaches_an_ask_item_by_its_question() {
    let o = edit(SHARED, "Billing, VAT", EditOp::Append("Asked in person.")).unwrap();
    assert!(o.text.contains("→ Billing, VAT: is the company registered for VAT? Asked in person.\n"), "{}", o.text);
    assert_eq!(o.name.as_deref(), Some("Billing, VAT"));
}

#[test]
fn a_question_lead_that_names_several_ask_items_is_refused() {
    let e = edit(SHARED, "Billing, spec", EditOp::Append("x")).err().unwrap();
    assert!(e.contains("3 items start with"), "{e}");
}

#[test]
fn a_shared_moment_is_refused_with_each_items_question() {
    let e = edit(SHARED, "when the owner is next present", EditOp::Append("x")).err().unwrap();
    assert!(e.contains("4 items start with"), "{e}");
    assert!(e.contains("→ Billing, spec §6 Q4"), "{e}");
    assert!(e.contains("→ Billing, VAT"), "{e}");
}

#[test]
fn close_why_on_an_ask_item_strikes_it_and_keeps_the_question() {
    let o = close(SHARED, &close_why("Billing, spec §6 Q4", "decision 44: warn early, then send what fits")).unwrap();
    assert!(
        o.text.contains("\n- ~~**when the owner is next present, before the spec is approved** → Billing, spec §6 Q4: a broadcast short of balance.~~ — closed 2026-12-01: decision 44: warn early, then send what fits.\n"),
        "{}",
        o.text
    );
    assert_eq!(o.name.as_deref(), Some("Billing, spec §6 Q4"));
    // Closed, it is not an open trigger any more.
    assert_eq!(open_triggers(&o.text).unwrap().len(), 3);
}

#[test]
fn a_question_lead_ends_on_a_word_boundary() {
    // One open trigger, Q-A10: the lead Q-A1 must not reach it.
    let b = "# B\n\n## Ask the owner when the moment arrives\n\n- **Phase 1** → Q-A10: where.\n";
    let a = AskedArgs { id: "Q-A1", ruling: "9", answer: None, how: None, title: None, date: "2026-12-01" };
    assert!(asked(b, &a).is_err());
    assert!(edit(b, "Q-A1", EditOp::Append("x")).is_err());
    assert!(edit(b, "Q-A10", EditOp::Append("x")).unwrap().text.contains("Q-A10: where. x\n"));
}

#[test]
fn close_why_on_a_plain_item_keeps_the_closed_form() {
    let o = close("# B\n\n## Now\n\n- **Fix the thing.** It breaks.\n", &close_why("Fix the thing", "done in abc123")).unwrap();
    assert!(o.text.contains("- **Closed 2026-12-01 — Fix the thing.** done in abc123\n"), "{}", o.text);
}

// ---------- the behaviours that tests/private_replay.rs proves on real boards ----------
// Each test below proves one of them again on the synthetic boards in `fixtures/`, so that a clone that holds
// only the public files still tests it.

fn next_to<'a>(task: &'a str, command: &'a str, note: Option<&'a str>) -> NextArgs<'a> {
    NextArgs {
        at: None,
        task,
        command,
        note,
        since: None,
    }
}

fn close_on<'a>(lead: &'a str, why: Option<&'a str>, as_text: Option<&'a str>, delete: bool) -> CloseArgs<'a> {
    CloseArgs {
        lead,
        why,
        as_text,
        delete,
        date: "2026-10-12",
    }
}

fn asked_id<'a>(id: &'a str, ruling: &'a str) -> AskedArgs<'a> {
    AskedArgs {
        id,
        ruling,
        answer: None,
        how: None,
        title: None,
        date: "2026-10-12",
    }
}

#[test]
fn next_then_add_before_a_bold_anchor() {
    let o = next(
        APP,
        &next_to(
            "Task 26, then 27 (devices)",
            "Resume the build from Task 26: read docs/board.md in the build worktree.",
            Some("**Task 25 (console shell) done** — review clean."),
        ),
    )
    .unwrap();
    let (text, source) = split_source(line_starting(APP_NEXT, "- Console origin"));
    let at = Where::Before("**Decision — web URLs.**");
    let o = add(&o.text, &AddArgs { text: &text, source: &source, section: None, at, group: false }).unwrap();
    assert_eq!(o.text, APP_NEXT);
}

#[test]
fn next_refuses_a_board_without_a_resume_block() {
    let e = next(PLAN, &next_to("x", "y", None)).err().unwrap();
    assert!(e.contains("Resume here") && e.contains("--at"), "{e}");
}

#[test]
fn resume_and_adds_in_a_new_group_and_at_the_top_of_a_section() {
    let body = line_starting(APP_RESUME, "- **Resume here").split_once(":** ").unwrap().1;
    let mut t = resume(APP, None, body, Some("2026-10-11, after the final review"), ResumeMode::ReplaceAll).unwrap().text;
    let start = APP_RESUME.lines().position(|l| l.starts_with("- A job that dead-letters")).unwrap();
    for (k, line) in APP_RESUME.lines().skip(start).take(3).enumerate() {
        let (text, source) = split_source(line);
        t = add(&t, &add_end(&text, &source, "From the final review", k == 0)).unwrap().text;
    }
    let (text, source) = split_source(line_starting(APP_RESUME, "- The cleanup jobs"));
    let at = Where::First;
    t = add(&t, &AddArgs { text: &text, source: &source, section: Some("Before the first deploy"), at, group: false })
        .unwrap()
        .text;
    assert_eq!(t, APP_RESUME);
}

#[test]
fn resume_rewrites_the_paragraph_under_a_resume_here_heading() {
    let body = HEADING_AFTER.lines().nth(6).unwrap();
    assert_eq!(resume(HEADING, None, body, None, ResumeMode::Full).unwrap().text, HEADING_AFTER);
    let e = resume(HEADING, None, body, Some("today"), ResumeMode::Full).err().unwrap();
    assert!(e.contains("--since"), "{e}");
}

#[test]
fn next_edit_close_and_adds_together() {
    let o = next(
        APP,
        &next_to(
            "**Next: Task 25b**, then 26–27",
            "Resume the build from Task 25b: read docs/board.md in the build worktree.",
            Some("**Task 25a (console shell) done the same session** after one fix round. Session 3 stopped at the weekly limit."),
        ),
    )
    .unwrap();
    let o = edit(
        &o.text,
        "**Resume here",
        EditOp::Replace(
            "in the build worktree.* First command in the new session:",
            "in the build worktree.* Review rule: no verify fan-outs. First command in the new session:",
        ),
    )
    .unwrap();
    let o = close(&o.text, &close_on("Tooling: `examplectl gate --dir", None, None, false)).unwrap();
    let (t1, s1) = split_source(line_starting(APP_CLOSE, "- Native sign-out"));
    let o = add(&o.text, &add_end(&t1, &s1, "Deferred code findings", true)).unwrap();
    let (t2, s2) = split_source(line_starting(APP_CLOSE, "- `ExampleClient` still puts"));
    let o = add(&o.text, &add_end(&t2, &s2, "Deferred code findings", false)).unwrap();
    assert_eq!(o.text, APP_CLOSE);
}

#[test]
fn summary_names_next_adds_closes_and_asked() {
    let s = summarize(APP, APP_CLOSE);
    assert!(s.starts_with("board: next Task 25b, then 26–27"), "{s}");
    assert!(s.contains("add 2 items") && s.contains("close \"Tooling\""), "{s}");
    let s = summarize(PLAN, &asked(PLAN, &asked_id("Q-A3", "58")).unwrap().text);
    assert!(s.contains("asked"), "{s}");
}

#[test]
fn close_ticks_a_checkbox_item() {
    let o = close(PLAN, &close_on("When the first report", None, None, false)).unwrap();
    assert!(
        o.text.contains("\n- [x] When the first report exists (Phase 0): seed it with the sample, unmerged.\n"),
        "{}",
        o.text
    );
}

#[test]
fn close_with_why_strikes_a_checkbox_title() {
    let o = close(PLAN, &close_on("When the first report", Some("seeded 2026-10-12."), None, false)).unwrap();
    assert!(o.text.contains("\n- [x] ~~When the first report exists (Phase 0)~~ — seeded 2026-10-12.\n"), "{}", o.text);
}

#[test]
fn close_with_why_marks_a_plain_item_closed() {
    let args = CloseArgs { date: "2026-10-11", ..close_on("Accessibility: the home screen", Some("A localised tooltip (R64)."), None, false) };
    let o = close(APP, &args).unwrap();
    assert!(o.text.contains("\n- **Closed 2026-10-11 — Accessibility.** A localised tooltip (R64).\n"), "{}", o.text);
}

#[test]
fn close_as_rewrites_and_ticks() {
    let o = close(PLAN, &close_on("`checkdiff`", None, Some("`checkdiff` — BUILT 2026-10-13\n(0.1.0)."), false)).unwrap();
    assert!(o.text.contains("\n- [x] `checkdiff` — BUILT 2026-10-13\n  (0.1.0).\n- [ ] `check --against"), "{}", o.text);
}

#[test]
fn close_delete_removes_a_checkbox_item() {
    let o = close(PLAN, &close_on("Read the decisions", None, None, true)).unwrap();
    assert!(!o.text.contains("Read the decisions"));
    assert!(o.text.contains("## Waiting on the owner\n- [x] 2026-10-12: the first report"));
}

#[test]
fn close_refuses_an_ambiguous_lead_naming_the_candidates() {
    let e = close(APP, &close_on("Vendor", None, None, false)).err().unwrap();
    assert!(e.contains("Vendor revocation") && e.contains("Vendor events") && e.contains("line "), "{e}");
}

#[test]
fn close_refuses_a_missing_lead_naming_near_candidates() {
    let e = close(APP, &close_on("settings icon", None, None, false)).err().unwrap();
    assert!(e.contains("no item starts with") && e.contains("Accessibility"), "{e}");
}

#[test]
fn close_refuses_an_item_already_closed() {
    let e = close(PLAN, &close_on("2026-10-12: the first report", None, None, false)).err().unwrap();
    assert!(e.contains("already closed"), "{e}");
}

#[test]
fn close_matches_multi_line_items_across_the_wrap() {
    let lead = "Probes owed by rulings: P-1 (the first service, ruling 22); the error code (ruling 33)";
    let o = close(PLAN, &close_on(lead, None, None, true)).unwrap();
    assert!(!o.text.contains("Probes owed") && !o.text.contains("code (ruling 33)"), "{}", o.text);
}

#[test]
fn edit_replace_is_scoped_to_one_item() {
    let o = edit(PLAN, "Copy the candidate defects", EditOp::Replace("still open.", "still open — fix it in both.")).unwrap();
    assert!(o.text.contains("`bbbbbbbb`) still open — fix it in both.\n"), "{}", o.text);
}

#[test]
fn edit_replace_refuses_a_non_unique_old_text() {
    let e = edit(PLAN, "Copy the candidate defects", EditOp::Replace("2026-10-12", "x")).err().unwrap();
    assert!(e.contains("2 times"), "{e}");
    let e = edit(PLAN, "Copy the candidate defects", EditOp::Replace("not there", "x")).err().unwrap();
    assert!(e.contains("0 times"), "{e}");
}

#[test]
fn edit_append_and_as() {
    let o = edit(PLAN, "When the first report", EditOp::Append("Ruling 39.")).unwrap();
    assert!(o.text.contains("seed it with the sample, unmerged. Ruling 39.\n"));
    let o = edit(PLAN, "When the first report", EditOp::As("Seed the report.")).unwrap();
    assert!(o.text.contains("\n- [ ] Seed the report.\n"));
}

const CHECKBOXES: &str = "# Board\n\n## Later\n\n- [ ] **Recover the ingest cost.** The first measurement was slow;\n      measure again.\n      Do it when the launch targets are set (X4).\n- [ ] **Second item.** Text.\n";

#[test]
fn add_copies_checkbox_and_continuation_indent_from_its_neighbour() {
    let at = Where::After("**Recover the ingest cost");
    let o = add(
        CHECKBOXES,
        &AddArgs { text: "**`board` verbs** — next, add, close;\nask and asked", source: "wishlist #9", section: None, at, group: false },
    )
    .unwrap();
    assert!(
        o.text.contains("(X4).\n- [ ] **`board` verbs** — next, add, close;\n      ask and asked. wishlist #9.\n- [ ] **Second item.**"),
        "{}",
        o.text
    );
}

#[test]
fn add_continues_a_numbered_list() {
    let o = add(PLAN, &add_end("Phase 1", "ruling 5", "Next tracks", false)).unwrap();
    assert!(
        o.text.contains("4. Probes P-1–P-6 (the spec's §9.9) as their phases require.\n5. Phase 1. ruling 5.\n\n## Tooling"),
        "{}",
        o.text
    );
}

#[test]
fn add_writes_text_literally() {
    let t = r"Regex `a|b` and $1 \n — **x** | y";
    let o = add(PLAN, &add_end(t, "Task 9 review", "Tooling", false)).unwrap();
    assert!(o.text.ends_with(&format!("(the variant).\n- [ ] {t}. Task 9 review.\n")), "{}", o.text);
}

#[test]
fn add_refuses_an_empty_source() {
    let e = add(PLAN, &add_end("x", " ", "Tooling", false)).err().unwrap();
    assert!(e.contains("--source"), "{e}");
}

#[test]
fn add_refuses_an_ambiguous_or_missing_section() {
    let e = add(APP, &add_end("x", "y", "Decisions", false)).err().unwrap();
    assert!(e.contains("Decisions owed") && e.contains("Decisions taken"), "{e}");
    let e = add(APP, &add_end("x", "y", "Nope", false)).err().unwrap();
    assert!(e.contains("no heading") && e.contains("Legal"), "{e}");
}

#[test]
fn add_refuses_an_anchor_outside_the_named_section() {
    let at = Where::After("Read the decisions");
    let e = add(PLAN, &AddArgs { text: "x", source: "y", section: Some("Tooling"), at, group: false }).err().unwrap();
    assert!(e.contains("not in section"), "{e}");
}

#[test]
fn add_needs_a_section_or_an_anchor() {
    let e = add(PLAN, &AddArgs { text: "x", source: "y", section: None, at: Where::End, group: false }).err().unwrap();
    assert!(e.contains("--section"), "{e}");
}

#[test]
fn ask_appends_a_trigger_in_the_boards_format() {
    let o = ask(PLAN, "Q-X1: which flags are on", "Phase 1 begins").unwrap();
    assert!(
        o.text.contains("decided with the team (ruling 36).\n- **Phase 1 begins** → Q-X1: which flags are on.\n\n## Next tracks"),
        "{}",
        o.text
    );
}

#[test]
fn open_triggers_are_numbered_without_the_struck_ones() {
    let t = open_triggers(PLAN).unwrap();
    assert_eq!(t.len(), 6);
    assert!(t[0].starts_with("**Spec ready for owner review**"));
    assert!(t[2].starts_with("**Phase 0, before the baseline is measured**"));
}

#[test]
fn asked_strikes_by_question_id_with_ruling_and_answer() {
    let args = AskedArgs { answer: Some("the link is L99"), ..asked_id("Q-A3", "58") };
    let o = asked(PLAN, &args).unwrap();
    assert!(
        o.text.contains("\n- ~~**Phase 0 step F, before any shared component is built** → Q-A3: the link to the shared library (ruling 7).~~ — answered 2026-10-12 (ruling 58): the link is L99.\n"),
        "{}",
        o.text
    );
}

#[test]
fn asked_by_number_strikes_a_multi_line_trigger() {
    let o = asked(PLAN, &asked_id("3", "41")).unwrap();
    assert!(
        o.text.contains("\n- ~~**Phase 0, before the baseline is measured** → Q-A1: which devices (the named\n  devices); Q-A1b: which environment and account.~~ — answered 2026-10-12 (ruling 41).\n"),
        "{}",
        o.text
    );
}

#[test]
fn asked_with_title_and_how_matches_the_plan_boards_struck_line() {
    let args = AskedArgs {
        answer: Some("two weeks"),
        how: Some("ruled by the team"),
        title: Some("Q-D2 freeze length"),
        date: "2026-10-20",
        ..asked_id("Q-D2", "77")
    };
    let o = asked(PLAN, &args).unwrap();
    assert!(o.text.contains("\n- ~~Q-D2 freeze length~~ — ruled by the team 2026-10-20 (ruling 77): two weeks.\n"), "{}", o.text);
}

#[test]
fn asked_refuses_struck_ambiguous_and_missing_section() {
    let e = asked(PLAN, &asked_id("Q-A10", "1")).err().unwrap();
    assert!(e.contains("already"), "{e}");
    let e = asked(PLAN, &asked_id("**Phase 0", "1")).err().unwrap();
    assert!(e.contains("3 triggers") || e.contains("matches 3"), "{e}");
    let e = asked(APP, &asked_id("Q1", "1")).err().unwrap();
    assert!(e.contains("Ask the owner"), "{e}");
}

const S_HEADING: &str = "Opened 2026-10-14 by the owner: feature flags, for the next milestone";
const S_AFTER_GATE: &str = "Opened 2026-10-12 by the gate questions";

/// The after file's item, passed through `add` the way the controller would: the checkbox rides in
/// the text because a new, empty section has no neighbour to copy it from.
fn add_flags_item(text: &str) -> String {
    let (t, source) = split_source(line_starting(SECTIONS_AFTER, "- [ ] **Feature flags"));
    add(
        text,
        &AddArgs {
            text: &t.replacen("[ ] ", "", 1).replacen("**Feature", "[ ] **Feature", 1),
            source: &source,
            section: Some("Opened 2026-10-14"),
            at: Where::End,
            group: false,
        },
    )
    .unwrap()
    .text
}

#[test]
fn section_after_then_add_gives_the_expected_board() {
    let o = section(SECTIONS, &sec(S_HEADING, SectionAt::After(S_AFTER_GATE))).unwrap();
    assert!(o.summary.contains("Opened 2026-10-14"), "{}", o.summary);
    assert_eq!(add_flags_item(&o.text), SECTIONS_AFTER);
}

#[test]
fn section_before_the_next_heading_gives_the_same_result() {
    let o = section(SECTIONS, &sec(S_HEADING, SectionAt::Before("Contract items"))).unwrap();
    assert_eq!(add_flags_item(&o.text), SECTIONS_AFTER);
    let a = section(SECTIONS, &sec(S_HEADING, SectionAt::After(S_AFTER_GATE))).unwrap();
    assert_eq!(a.text, o.text);
}

#[test]
fn section_refuses_a_heading_that_already_exists() {
    let e = section(SECTIONS, &sec("Opened 2026-10-12 by the gate", SectionAt::Before("Contract items"))).err().unwrap();
    assert!(e.contains("already") && e.contains(S_AFTER_GATE), "{e}");
}

#[test]
fn section_refuses_an_ambiguous_or_missing_anchor() {
    let e = section(SECTIONS, &sec("New", SectionAt::After("Opened 2026-10-10"))).err().unwrap();
    assert!(e.contains("headings start with") && e.contains("device loops") && e.contains("browser loop"), "{e}");
    let e = section(SECTIONS, &sec("New", SectionAt::Before("Nope"))).err().unwrap();
    assert!(e.contains("no heading starts with") && e.contains("Contract items"), "{e}");
}

#[test]
fn section_summary_names_the_added_section() {
    let o = section(SECTIONS, &sec(S_HEADING, SectionAt::Before("Contract items"))).unwrap();
    let s = summarize(SECTIONS, &o.text);
    assert!(s.starts_with("board: section \"Opened 2026-10-14"), "{s}");
}

#[test]
fn resume_replace_changes_a_few_phrases_of_an_unlabelled_paragraph_round_after_round() {
    type Round<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)]);
    let rounds: [Round; 2] = [
        (
            "## Resume here\n\nTrack 1 is merged. Track 2 is built, unmerged; plan written but NOT yet approved (docs/plan.md). **Next, in order:** (1) the owner approves the plan, the mockups and the ten overnight rulings; (2) the device loop.\n",
            "## Resume here\n\nTrack 1 is merged. Track 2 is built, unmerged; plan approved on 2026-10-27, unchanged (docs/plan.md). **Next, in order:** (1) the owner approves the mockups and the ten overnight rulings; (2) the device loop.\n",
            &[("plan written but NOT yet approved (", "plan approved on 2026-10-27, unchanged ("), ("approves the plan, the", "approves the")],
        ),
        (
            "## Resume here\n\nTrack 1 is merged. Track 2 is built, unmerged; plan approved on 2026-10-27, unchanged (docs/plan.md). **Next, in order:** (1) the owner approves the mockups and the ten overnight rulings; (2) the device loop.\n",
            "## Resume here\n\nTrack 1 is merged. Track 2 is built, unmerged; plan approved on 2026-10-27, unchanged (docs/plan.md). **Next, in order:** (1) the owner approves the mockups and the two additions; the ten overnight calls are accepted (rulings 74, 75); (2) the device loop.\n",
            &[("the ten", "the two additions; the ten"), ("overnight rulings;", "overnight calls are accepted (rulings 74, 75);")],
        ),
    ];
    for (before, after, pairs) in rounds {
        assert_eq!(resume_replace(before, None, pairs).unwrap().text, after);
    }
}
