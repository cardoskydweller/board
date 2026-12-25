# board
<!-- tool: scope=any | when=the moment an item on a project's docs/board.md opens or closes, or a task finishes: edit the board by verb instead of a heredoc, then commit it; after a history rewrite, remap the commit hashes it cites; as Claude Code's PreToolUse hook on Edit, Write, MultiEdit and NotebookEdit, to refuse a hand edit of a board | run=board add "<text>" --source "<src>" --section <heading>; board close "<lead>" [--why "<why>"]; board edit "<lead>" --replace "<old>" --with "<new>" [--beside <file>]; board resume --replace "<old>" --with "<new>" (one phrase of the Resume-here block); board resume --prepend|--append "<text>" (add to the block, keep the old text); board check --at "<lead>"... (only the items you just edited) or --flagged; board next "<task>" --command "<cmd>"; board commit [--beside <file>]; an edit in another session's repo: add --commit (refuses a dirty board); board items "<heading>" [--count|--json] [--file <board>] (a section's items, numbered; --json adds each item's file line and raw lines); board move "<lead>" --section "<h>" (an item's lines, untouched, to the end of another section); board section-intro "Board" --as "<text>" (the opening paragraph); board items "<h>" | awk -F'\t' '{print $1 "\t<mark>"}' | board append --section "<h>" --stdin [--commit]; regesta deferred --plans <p> --open | board add --stdin --section "<heading>" --prefix "(<plan> deferral {n})" --source "<…{n}…>"; board check [--repo "<words>=<owner/repo>"]... (a PR of another repo; "merged into dev", "not in qa" tested against the PR's merge) [--wishlist <file>]; after a git filter-repo rewrite: board remap --commit-map .git/filter-repo/commit-map; a new board: board init [--title "<t>"] [--section "<h>"]...; a new section: board section "<heading>" --after "<lead>"; the hook (Claude Code settings, payload on stdin; exit 2 refuses an Edit or Write of docs/board.md): board hook; a deliberate hand edit: BOARD_HOOK_OFF=1 in the environment of Claude Code -->

This tool edits a project board by verb. The board is `docs/board.md` in a repo, or a `board.md` in a folder outside git.
The tool prints which file it edited. It replaces the `python3 - <<EOF … assert t.count(old) == 1;
t.replace(old, new) …` heredocs. Each of those heredocs began with a read, to copy the exact old text.

    board init [--title "<project>"] [--section "<heading>"]...   a new docs/board.md: Now, Open, then each --section, empty; refuses if one exists
    board next "<task>" --command "<first command>" [--note "<what closed>"] [--since "<when>"] [--at "<lead>"]
    board resume "<new Resume-here text>" [--since "<when>"] [--at "<lead>"] [--replace-all]
    board resume (--prepend | --append) "<text>" [--since "<when>"] [--at "<lead>"]
    board resume --replace "<old>" --with "<new>" [--replace … --with …] [--at "<lead>"]
    board add "<text>" --source "<task/review>" (--section <heading> [--first] | --before <lead> | --after <lead>) [--group]
    board add --stdin --source "<…{n}…>" [--prefix "(<plan> deferral {n})"] [--skip "<lead>"] (--section <heading> | …)
    board section "<heading text>" (--before "<heading lead>" | --after "<heading lead>") [--intro "<text>"]
    board section-intro "<heading lead>" --as "<text>"
    board close "<lead>" [--why "<…>" | --as "<new text>"] [--delete]
    board edit "<lead>" (--replace "<old>" --with "<new>" | --append "<text>" | --as "<new text>")
    board move "<lead>" --section "<heading lead>"   the item's lines, untouched, to the end of another section
    board items "<heading lead>" [--count | --json]   the top-level items of a section, numbered from 1
    board append --section "<heading lead>" --stdin  each `<n>\t<text>` line appends text to item n; all or nothing
    board remap (--commit-map <file> | --from <old> --to <new>)   every cited hash after a history rewrite
    board ask ["<question>" --when "<moment>"]      without a question: the open triggers, numbered
    board asked <number|lead|question id> --ruling N [--answer "<…>"] [--how "<phrase>"] [--title "<struck text>"]
    board commit [-m "<message>"]                   the board (and each --beside file); trailer from $BOARD_TRAILER or git config board.trailer; refuses outside git
    board where                                     which board would be edited, and its tree's state
    board check [--at "<lead>"]... [--flagged] [--json] [--repo <words>=<owner/repo>]...
                                                    each open item's shas, #PRs and branches against git and gh
    board check --wishlist <file> [--repos <dir>]   each entry not marked BUILT: its tool repo's commits since its date
    board hook                                      Claude Code PreToolUse hook: refuses a hand edit of a board

A task close is `board next … && board commit`. An item is `board add … && board commit`. A change that goes with
another file, such as a decision record, is `board edit … --beside <file> && board commit --beside <file>`.

Every verb takes `--file <path>` and `--beside <path>` (repeatable). The verbs that change a board take `--dry-run`. It
prints a unified diff and writes nothing.

`add`, `edit`, `close`, `move`, `next`, `resume`, `section`, `section-intro` and `append` take `--commit [-m "<message>"]`
(0.11.0; `move` 0.13.0). The verb edits, then commits as `board commit` does. Use it for an edit in another session's repo.

Exit 0 means done. Exit 1 means refused or nothing to commit. Exit 2 means wrong usage. The tool is in Rust. It has
two dependencies (see "Extending").

## What it decides, and how

The same rules serve every board style that the tool has met. One style has a "Resume here" bullet and single-line
items. One has checkbox items with six-space continuations and numbered lists. One has two-space continuations and a
trigger section. There is no code or configuration for each project.

- **Which file.** The tool uses `--file`, else `./docs/board.md`, `./board.md`, then `docs/board.md` in each parent up to the git
  top (or `$HOME` outside git). The tool prints the absolute path on every edit, because the board of a worktree and the board of the main
  checkout are different.
- **No tree check** (0.10.0). An edit does not check the state of the git tree. The board and the `--beside` files can
  be dirty. Other files can be dirty too, tracked or untracked.
  - Before 0.10.0, any other modified tracked file blocked the edit. That rule is gone. The board is a docs file, and
    unrelated work in the tree is not a reason to lose a board item.
  - An edit changes only the board file. `commit` stages and commits only the board and the `--beside` files. The other
    dirty files stay dirty and are not committed.
  - Outside git, `commit` refuses. `where` still reports the other dirty files, as `N other uncommitted paths, not checked: edits allowed`.
- **`--beside <path>`** (repeatable, on every verb) names a file that belongs with this edit. It goes in the same
  commit as the board. Examples are a decision record that another tool has just written, or a spec that someone marks as approved.
  - An edit does not need `--beside` to pass (0.10.0). The tool checks the path anyway and refuses a bad one.
  - The tool takes a path relative to the current directory. The path must be inside the git tree of the board. It
    must not be the board itself. Outside git, the option is a usage error.
  - A directory (0.6.0) names its changed files. The tool runs `git status --porcelain -uall -- <dir>` and passes each
    modified or untracked file on as one literal path. A file that changes after the run is not let through. The tool
    refuses a directory with no changed file (exit 1).
  - On `commit`, the tool commits each named file with the board in the same path-scoped commit. If one file has no
    change, the tool refuses the commit before it writes anything. That means a typo or a write that did not happen.
  - Paths are literal (`GIT_LITERAL_PATHSPECS=1` on every git call). So `docs/*.md` names a file called `*.md`, never
    every Markdown file.
  - The tool writes to a temp file in the same directory, runs fsync, then renames. The tool does not overwrite a
    board that changed between the read and the write.
- **init.** (0.6.0) The tool writes `docs/board.md` at the git top (or in the current directory outside git, or at
  `--file`). It refuses when the file exists (exit 1).
  - The board has a title line, an intro, `## Now` with a labelled `- **Resume here (<date>):** The board is new.`,
    and an empty `## Open` section. The default board has no other section.
  - Each `--section "<heading>"` (0.15.0, repeatable) adds one more empty section after `## Open`, in the order that you
    give. The tool trims `#` from the start of each heading and collapses spaces, as `board section` does. It refuses
    an empty heading, and a heading that `Board`, `Now`, `Open` or an earlier `--section` already starts with. Put the
    option after `init`: before it, the tool refuses.
  - `--title` names the project in the intro. The default is the name of the git top or the current directory.
    `--dry-run` prints the board.
- **Literal.** The tool inserts user text as given (`**`, backticks, `|`, `$1`, `\`, `—`). It compares plain text, or a
  prefix of it, to find old text. There are no regexes anywhere.
- **Items and leads.** An item is a bullet (`-`, `*`, `+`, `N.`, `N)`, optional `[ ]`/`[x]`) plus its continuation
  lines, nested bullets included. A `<lead>` matches the start of the text of the item with the wrap joined, so you need
  only the first words.
  - The tool tries an exact prefix first. Then it tries a prefix with `*`, `~` and `` ` `` dropped, with case ignored.
  - The tool refuses an ambiguous or missing lead, and it shows the candidates and line numbers.
  - A lead can start with the box (`[ ] Synthesis`, `- [x] Synthesis`). An item whose own text starts with a second box
    (`- [ ] - [x] Title`) is named by `Title` (0.4.0).
  - A lead that starts with `-` needs `--` before it.
- **next.** The tool picks the one item or paragraph that starts "Resume here" (or `--at <lead>`). In it, the tool
  rewrites the *last* `Next:` sentence (`**Next:**`, `**Next**:`, `**Next:`, `Next:`). It keeps the bold of the label balanced.
  - `board next "Task 3"` gives `**Next: Task 3**.` A task that starts with its own `Next:` label replaces the whole
    sentence. `--note` goes in front of the new sentence.
  - The `First command:` after it gets a new value inside its existing `*…*`, `` `…` `` or `**…**`. If the block has no
    such text, the tool inserts one after the Next sentence.
  - `--since` rewrites "Resume here (…)".
  - The tool refuses two Resume-here blocks. It also refuses a next sentence without a label ("Next is Task 19 (…)").
    A new sentence would leave the old one stale.
- **resume.** The tool replaces everything after the `**Resume here (…):**` label (a full rewrite at a phase boundary).
  - The tool refuses a full rewrite that drops more than half of the words of the old block (0.16.0). The message
    gives the number of dropped words and the number of characters in those words. Pass `--replace-all` to rewrite the
    block.
  - The new text keeps a word when it holds that word, one time for each time. Case, punctuation and marks (`**`, backticks)
    do not count.
  - A full rewrite can always drop the text that `init` writes ("The board is new.").
  - `--prepend "<text>"` puts the text directly after the label, before the old text. `--append "<text>"` puts it
    after the old text, as `edit --append` does. Both keep every old word. `--since` works with both.
  - If the text of `--prepend` ends in a list, the old text follows the last list item on the same line.
  - A board can have a `## Resume here` heading with a plain paragraph under it, and no labelled block (0.6.0). Then
    `resume` replaces that paragraph, as `section-intro "Resume here" --as` does. That block has no label, so `--since`
    is refused.
  - If the board also has a labelled block, the tool refuses two blocks and names both. A heading whose paragraph is
    the labelled block is one block.
  - `resume --replace "<old>" --with "<new>"` changes one phrase of that block and keeps the rest (0.8.0). You can give
    more than one pair. The tool applies the pairs in order.
  - Each old phrase must occur exactly one time in the block, or the tool refuses and shows the block. The label is
    part of the block, so a pair can change the date in it.
- **add.** The tool writes `<text>. <source>.` and adds the full stops only where they are missing. `--source` is required, because a new
  item comes with its source. Placement:
  - `--section` alone puts the item at the end of the section, just above the next heading of the same or a higher
    level. The heredocs used this as their anchor.
  - `--first` puts it at the top of the section.
  - `--before`/`--after <lead>` put it next to an item. If you also give `--section`, the anchor must be inside that
    section. A closed item of the form `**Closed <date> — <title>.** …` is also an anchor, by its title (0.10.0).
    Before 0.10.0, the tool refused such an anchor ("no item starts with …") and listed the closed item as a near
    match. `close` and `edit` still do not find a closed item by its title.
  - `--group` starts a new group that blank lines separate.

  The tool copies the marker, checkbox and continuation indent from the item next to it, and numbered lists continue.
- **add --stdin** (0.5.0) reads the output of `regesta deferred --open` and adds one item for each `N. text` line, all
  in one edit. Then one `board commit` records them.
  - The tool replaces `{n}` with `N` in `--prefix` and in `--source`. The prefix goes in front of the text:
    `(M3 track 2 deferral 7) <text>. <source>.`
  - The tool ignores other lines (the `## <plan>` heading, blank lines, `(no open deferrals)`). It also ignores a line
    with ` [resolved: `.
  - It removes a `FIX-WAVE CANDIDATE ` or `BOARD ` tag from the start of the text. It ignores a line whose text starts
    with `--skip`.
  - The items keep their input order at every placement. `--group` and an item argument are usage errors.
- **items** (0.11.0) prints the top-level items of one section, in board order, one item on each line:
  `<n>\t<text>`. The numbers start at 1.
  - The text is the full text of the item on one line, with its marks (`**`, backticks) and its nested bullets.
  - The section ends at the next heading of the same or a higher level, so the items of its subsections are included.
  - `--count` prints the number only. `--json` prints `[{"n":1,"line":7,"text":"…","raw":"…"},…]` (0.13.0).
  - `line` is the number of the item's first line in the file, the number that `rg -n` prints.
  - `raw` is the item's lines as written, with the bullet, the continuation lines and the nested bullets, joined by newlines.
  - The tool matches the heading lead as `add --section` does. It refuses a missing or ambiguous heading and names the
    candidates. Use `--file` to read the board of another repo.
- **move** (0.13.0) takes the lines of one item and puts them, untouched, at the end of another section: `board move
  "<lead>" --section "<heading lead>"`. The tool does not write a source.
  - It does not change the marker, the box or the wrap, so the item keeps its text byte for byte.
  - The item goes where `add --section` puts a new item: after the last item of the section, with the blank lines that
    the section already has.
  - The tool refuses a lead that names a nested bullet (move the parent item). It also refuses a missing or ambiguous
    heading. In both cases it writes nothing.
  - The section can be the one that already holds the item. Then the item goes to the end of it.
  - The commit subject names the move: `board: move "<lead>"`.
- **append --stdin** (0.11.0) reads `<n>\t<text>` lines and appends each text to item n of `--section`, as
  `edit "<lead>" --append "<text>"` does. The numbers are the numbers of `items`, so
  `board items "<h>" | awk -F'\t' '{print $1 "\t(mark)"}' | board append --section "<h>" --stdin` marks each item.
  The tool checks all lines first. A number that is not an item, a line without a tab, or an empty text refuses the
  whole run, and the tool writes nothing. The tool prints one summary line: `append: N items of "<heading>"`.
- **--commit** (0.11.0) on a verb that changes a board commits the board after the edit, as `board commit [-m]` does.
  It commits each `--beside` file too. Before the edit, the tool refuses if the board file already has uncommitted changes
  (exit 1, nothing edited).
  - `board commit` stages the whole board file. Without this guard, one session's commit can take the uncommitted edits
    of another session. It can also leave its own edits for the next commit of another session.
  - Outside git, `--commit` refuses. `-m` without `--commit` is a usage error on such a verb.
- **section.** (0.3.0) The tool inserts a new heading. Give the text without the `## `. The new heading has the level of
  the heading that you name.
  - `--before`/`--after` take the first words of an existing heading, as `add --section` does. The tool refuses a
    missing or ambiguous heading and names the candidates. Exactly one of the two is required.
  - `--after X` puts the new section after the whole section of X (its subsections included). It goes just above the
    next heading of the same or a higher level. It does not put the section directly under the X line. After the last
    section, the section goes to the end of the file.
  - The tool puts the new section after the last content line above that boundary. One blank line goes before the
    heading. If the board puts a blank line after its headings, `--intro` follows after one blank line. If not (the plan
    board), the intro follows directly. A blank line goes after the section when other content follows.
  - The tool refuses a heading when an existing heading starts with the same text, and names that heading.
  - Without `--intro`, the section is the heading alone. Put items in with `board add … --section "<heading lead>"`.
    A new section has no item to copy from, so `add` writes a plain `- `. For a checkbox item, start the item text with `[ ] `.
  - `board commit` names the section in the summary: `board: section "Opened 2026-10-14 …"`.
- **section-intro.** (0.5.0) The tool replaces the plain paragraph directly under a heading (the intro that
  `section --intro` writes) with `--as`. You name the heading as `section` does. The tool refuses a section with no
  paragraph directly under its heading. A heading is not an item, so `edit` does not find it.
  - The title line is a heading too. `board section-intro "Board" --as "<text>"` rewrites the first paragraph under
    `# Board` (the line that `init` writes with the project name). This needs no verb of its own (0.13.0).
- **close.** The tool uses the own idiom of each board:
  - It deletes a plain bullet. If this leaves two blank lines, the tool makes them one.
  - It ticks a checkbox item (`[x]`).
  - `--why` keeps a trace: `- [x] ~~<title>~~ — <why>` (a checkbox board) or `- **Closed <date> — <title>.** <why>`
    (a board of plain bullets).
  - `--as` rewrites the text of the item (and ticks a checkbox). On a checkbox item, the tool removes a `- [ ] `,
    `- [x] ` or `[x] ` from the start of the new text (0.4.0). So the item never gets two boxes.
  - `--delete` removes any item. Since 0.13.0 this includes an item that has a ticked box or a struck-through title.
  - Without `--delete`, the tool refuses an item that is already closed.
  - The title in `--why` is the first sentence of the item, cut at the first `: ` or ` — `. A colon inside the bold
    lead does not cut it (0.5.0): `**Owner question: which export?** …` closes as
    `**Closed <date> — Owner question: which export.**`, not as `Owner question`.
    An item with a bold lead closes as that lead alone, without its final colon (0.5.1). Before, `**x:** y; z.` closed as
    `x: y; z`. A bold lead of one or two words that ends in a colon is a tag, not a title (0.5.2): `**Track 5:** the
    receipt prints neither x.` closes as `Track 5: the receipt prints neither x`. With 0.5.1, two such closes both read
    `Track 5`.
- **edit.** A literal `--replace` for one item. The text must match exactly once in that item. You can also use `--append` or `--as`.
- **ask / asked.** The section is "Ask the owner when the moment arrives". It holds the questions that wait for a
  moment, not for an answer now. `ask` writes `- **<moment>** → <question>`.
  - If the section does not exist, the tool creates it before the first `## Next…` heading. It writes a fixed intro
    and uses the blank-line style of the board.
  - `asked` strikes the line in the way of the plan board: `~~<trigger or --title>~~ — <how, default "answered"> <date> (ruling N): <answer>`.
  - You choose the trigger by its number among the open triggers (`board ask` lists them), or by its lead.
    A question id also works, as a bounded token. `Q-A1` never matches `Q-A10` or `Q-A1b`.
  - The struck lines stay in place.
- **A trigger by its question (0.14.0).** Many triggers can have the same moment. Thus `edit`, `close`, `move`,
  `asked` and the anchor of `add` also find a trigger by the start of its question (the text after `→`). A refusal and the subject of `commit` show the question of each trigger. `close --why` on
  a trigger strikes it as `asked` does and adds ` — closed <date>: <why>`, so the moment and the question stay.
- **commit.** `git add -- <board> [<beside>…] && git commit -m <msg> -- <board> [<beside>…]`. The commit has only the board and
  the `--beside` files, also when other paths are staged (they stay staged).
  - The message is the text of `-m`. Without it, the tool builds a summary from the board at HEAD and the working
    board, for example `board: next Task 3; add "New finding"; close "Old finding"`.
  - Take an item that starts with a tag in parentheses, such as `(re-walk 1)`. After an edit it is the same item when
    its tag is the same (0.10.0). So a reworded title gives `edit "(re-walk 1) …"` and not `close` plus `add`.
  - Those rules are a guess from the diff. Since 0.13.0 they serve only a change that no verb made (a hand edit).
  - The tool appends `$BOARD_TRAILER` after a blank line. If `BOARD_TRAILER` is not set or empty, the tool uses
    `git config board.trailer` (0.6.0; it can have more than one line).
  - If neither is set, the tool commits and writes `board: committed without a trailer (BOARD_TRAILER unset, no git
    config board.trailer)` to stderr (0.5.0). "Nothing to commit" gives exit 1.
  - Since 0.13.0, each verb records what it did, and `commit` names that:
  - **The record** is the file `board-ops` in the git dir of the checkout (`.git/board-ops`). A worktree has its own.
    Each verb that writes a board appends one line for each op: `<write id>\t<hash before>\t<hash after>\t<verb>\t<name>`.
    The verbs are `add`, `close`, `edit`, `move`, `next`, `resume`, `section`, `section-intro`, `append`, `remap`, `ask`,
    `asked` and `init`. The write id is the process, a counter and the clock. The rows of one write share it, and two
    writes between the same two board texts stay two writes. The hashes are FNV-1a over the text of the board. The
    name is the title of the item that the verb acted on. The lead can be a short prefix of it, or a number for
    `asked`. For `add` it is the title of the new text. For `edit` it is the title after the change (0.13.1), the
    title that `commit` gives to the same change made by hand. A tab or newline in a name becomes a space. `add --stdin`
    writes one line for each item. The tool skips a line with another number of columns, so a line from a version
    before the write id is stale.
  - **The use.** `commit` takes the ops that lead from the board at HEAD to the board as it is now. The subject names
    them, for example `board: add "New finding"; close "Old finding"`. The other words are `edit`, `move`, `intro`
    (for `section-intro`), `append`, `remap` and `init`. Then `commit` deletes the file. A verb with `--commit` does
    the same at once.
  - **The fallback.** Suppose the ops do not lead from HEAD to the board as it is. This happens after a hand edit, or
    when an edit was reverted. Then `commit` uses the diff rules above for the whole change. The tool ignores ops that
    do not lead there, and the next commit deletes them. The tool skips a damaged line. If the tool cannot write the
    record, it warns, and the commit falls back.
  - **Why.** A diff cannot tell an edit of an item from a close and an add of another item with the same source.
    A review of 0.13.0 found it. The verb knows what it did.
- **check.** (0.5.0) Read-only. For each open item (not `[x]`, not struck, not `**Closed …`, outermost only), the tool
  finds the shas, the `#N` pull requests and the branch names.
  - A sha is 7 to 40 lowercase hex characters with a digit and a letter.
  - A branch name starts with `fix/`, `feat/`, `feature/`, `hotfix/`, `bugfix/`, `release/`, `chore/` or `sdd/`. An
    `origin/` in front is removed.
  - An 8-character token after the word "session" or "sessions" is not a sha (0.13.0). A Claude session id looks like one.
  - The word can come before a list of such tokens (`sessions 0a1b2c3d, 4e5f6a7b and 8c9d0e1f`).
  - A token with no such word before it stays a sha, with one exception (see "check, session files" below).

  It prints each item that has one of them:
  - for a sha, the origin branches that contain it (`git branch -r --contains`), or `not in this clone`;
  - for a pull request, its state and merge time (`gh pr view N --json state,mergedAt,mergeCommit`, run in the tree),
    or gh's error. The pull request is in the repo of the tree, or in the repo of a `--repo` alias (0.9.0, below);
  - for a branch, whether it exists locally and on origin.

  Then it flags words that the facts contradict, as `! says "…" but …`:
  - "OPEN", "awaiting", "waiting for review", "not merged" or "unmerged" with a merged pull request.
  - "not in" or "not on" with a sha on the default branch (`origin/HEAD`) or a merged pull request. A branch name must
    follow (0.16.0): `dev`, `qa`, `preprod`, `master`, `main`, `origin`, `origin/…`, a branch with one of the prefixes
    above, or the default branch. The name can follow a quote mark or `[`, and `dev/qa` also counts. So "not in the
    ask" and "not yet in production" give no flag.
  - "not pushed" or "unpushed" with the branch or a sha on origin.

  A flag is a hint. A person reads the item and decides. The facts are as of the last `git fetch`; the tool does not fetch.

- **check --at and --flagged** (0.16.0). `--at "<lead>"` (repeatable) checks only the open items that start with the
  lead. The tool asks git and gh about these items only. It refuses a lead that names no open item, or more than one,
  before it asks. A named item with no sha, pull request or branch prints `names no sha, #PR or branch`.
  - `--flagged` prints only the items that have a `!` line. The first line still counts all the items.
  - You can use the two together. They do not apply with `--wishlist`.
- **Hidden characters** (0.16.0). Board text, git and gh answers and paths can hold characters that drive a terminal
  or hide text. The tool writes each one as a visible escape (`\u{1b}`). In JSON output it writes `\u001b`, so the
  JSON still gives the same value.
- **check, session files** (0.13.1). A token is a session id, not a sha, when two things hold. The commit is not in
  this clone. A name starts with the token: a Claude Code transcript (`~/.claude/projects/*/<token>*.jsonl`) or a
  Copilot session folder (`~/.copilot/session-state/<token>*`). A commit of this clone stays a sha, also when a session
  file has the same start. `$BOARD_CLAUDE_PROJECTS` and `$BOARD_COPILOT_SESSIONS` replace the two folders, for the tests.
- **check --repo "<words>=<owner/repo>"** (0.9.0, repeatable). A `#N` is in the alias repo when its sentence has the
  words before the `#N`. A sentence ends at a `.` followed by a space or a line end.
  - The words match as whole words and case does not matter, so `app` does not match in "appointment".
  - When two aliases match, the one nearer to the `#N` wins. A `#N` with no alias is in the repo of the tree.
  - The output names the repo: `<owner>/<repo>#386  OPEN`.
- **Branch claims** (0.9.0). The tool reads "merged into X", "in X", "not in X" and "not yet in X", and a list such
  as "in dev, qa and preprod" (`, `, ` and `, `, and `).
  - The claim is about the nearest `#N` before it in the item, else the first `#N` after it.
  - For a merged pull request, the tool asks GitHub if the merge commit is in branch X:
    `gh api repos/<owner>/<repo>/compare/X...<merge>` (`behind` or `identical`: in X).
  - A 404 means that X is not a branch ("in production"), and the tool ignores the claim.
  - It prints `#N  merge 09a9e5c: on dev, not on qa` and flags only a mismatch: `says "not in qa" but #N's merge
    09a9e5c is on qa`. These facts are live, not as of the last fetch.
  - A tested claim replaces the "not in" word rule above for its words, so "merged into dev. It is not in qa" gives no
    "not in" flag.
  - `--json` prints one object for each item. Exit 0, also with flags.
- **check --wishlist <file>** (0.5.0) reads a wishlist of tools. An entry is a `## ` heading, or a `### Evidence added …`
  heading inside another entry.
  - For each entry whose heading does not contain `BUILT`, the tool finds the tool repo. It takes the first word of each
    backticked span in the heading, else the first word of the heading, as `<repos>/<name>` (`--repos`, default `~/repos`).
  - The date is the first `YYYY-MM-DD` in the heading, else in the body.
  - The tool lists the commits of the repo's checked-out branch since that date, and each `Cargo.toml` version change
    as `maybe done: <tool> <version> <sha>, <date>`. A person decides if a commit does what the entry asks.
- **remap.** (0.7.0) After a history rewrite, the tool rewrites the commit hashes that the board cites.
  - `--commit-map <file>` reads the `commit-map` of `git filter-repo` (`.git/filter-repo/commit-map`: an `old new`
    header, then one pair of full hashes on each line). `--from <old> --to <new>` gives one pair (7 or more hex
    characters each).
  - A citation is a word of 7 to 64 lowercase hex characters. It names a pair when it is the start of the old hash, or
    when the old hash is the start of it.
  - The tool replaces the citation with the new hash, cut to the length of the citation, so a short hash stays short.
  - It reads the whole board, closed items and the Resume-here block too. It prints one line for each change
    (`line 9: 5bd53a6 → 3c1f811`).
  - A commit that the rewrite pruned maps to zeros: the tool prints `was pruned` and does not change the citation.
  - A citation that names two commits in the map is refused (exit 1), with the line and the hashes. `--dry-run` prints
    the diff and writes nothing.
- **Dates** come from `date +%Y-%m-%d`, or from `$BOARD_TODAY` for replays and tests.
- **hook** (0.12.0): `board hook` is a Claude Code PreToolUse hook. It stops a hand edit of a board, because a
  board changes only through `board` verbs. Claude Code sends the payload on stdin.
  The hook acts on `Edit`, `Write`, `MultiEdit` and `NotebookEdit`. It reads `tool_input.file_path`
  (`tool_input.notebook_path` for `NotebookEdit`). A relative path is read against `cwd`.
  - **Path rules.** The hook resolves an existing file to its real path, so `docs/sub/../board.md` and a link to a
    board are the board. It compares the names `docs` and `board.md` without case, because APFS does.
    The hook reads `.` and `..` from the text of a path that does not exist yet (0.13.0). A `Write` makes the
    missing directories first. So `docs/x/../board.md` with no `docs/x` is `docs/board.md`. A `..` after a directory
    that exists is the parent of the real path of that directory (0.13.1), as the file system reads it. So
    `docs/link/../board.md`, where `docs/link` is a link to a folder outside the project, is `board.md` in that folder.
    It is not a board.
    The hook reads a path in two ways: a path that does not exist yet (0.13.2), and a file that exists (0.13.3). It
    refuses when one of the two is a board. The first way is the text, as above. The second way finds the longest part of the path that exists and resolves that
    part to its real path. Then it reads the rest from its text. So `x/dl/board.md`, where `x/dl` is a link to `docs`
    and there is no board yet, is a new `docs/board.md` in the second way. Take `docs/board.md`, where `docs` is a
    link to a folder with another name. Its text is a new board in the first way, as in 0.13.1. `board init` writes
    `docs/board.md` there. The refusal names the path of the way that refused it. The second way names the real path
    (for example `/private/tmp/…` in place of `/tmp/…`).
    For a file that exists, the second way is the real path of the file, and the refusal names it first. The text
    counts only as a `docs/board.md`. Take `docs/board.md`, where `docs` is a link to a folder with another name (for
    example `notes`). Its real path is `notes/board.md`, which is a file of a project. Its text is the board that
    `board where` finds in the project. So the hook refuses it, and names the path as written. Git finds the `.git`
    above a file from its real path, so the hook does the same. Take a link to a folder of a repo, from a folder
    with no git. A `board.md` there is a file of that repo. It is not a board outside git.
  - **Refused (exit 2).** Any of the four tools on a `docs/board.md` that exists, by its text or real path. The
    same for a `board.md` that exists with no `.git` above its real path. That is a board outside git. `board where`
    also finds it. A `Write` that would create a
    `docs/board.md` where `board init` writes: the git top, or a directory with no git above it. Claude Code shows the
    message on stderr to the model. The message is one paragraph. It names `board add`, `board close`, `board edit`,
    `board resume`, `board section` and `board commit`, or `board init` for a new board, and the opt-out.
    Each example verb ends with `--file "<the board>"`. A verb without it edits the board of the current directory,
    and the refused board can be in another repo.
  - **Passed (exit 0, no output).** Any other file. A `board.md` inside a git repo that is not `docs/board.md`, for
    example a test fixture. Any other tool. A `Write` of a new `docs/board.md` below the git top:
    `board init` does not write there, and `board where` would find the board of the git top. An `Edit` of a
    file that does not exist (the tool fails by itself). A payload that is not JSON, or that has no tool name or
    no path. The hook never fails a session, so an error in the hook is a pass.
  - **Board resolution.** The hook uses the first rule of `board where`: a `docs/board.md` that exists is the board of
    its directory, in git or not. It does not start `git`. It looks for a `.git` entry (a directory, or the file
    of a worktree) above the path. It makes no network call. One call took about 4 ms with the process start
    included (100 calls in 0.4 s, release build).
  - **Parse the payload, do not search it.** The text of an edit can quote `"file_path":"…/docs/board.md"`. A search for
    the key would stop an edit of another file, or let one through. The hook has its own small JSON reader.
  - **The opt-out is an environment variable.** `BOARD_HOOK_OFF=1` in the environment of the hook lets every edit
    through. Only the value `1` counts: an empty value or `0` is not an opt-out. The hook runs in the environment of
    Claude Code, so the variable must be set before Claude Code starts. An Edit or Write call cannot carry an
    opt-out of its own. For one hand edit, use the shell with the variable set, or start the session with it.
  - **No arguments.** `board hook` skips the argument parser. A usage error exits 2, and exit 2 blocks the edit.

### Wiring the hook

`board` does not change a settings file. Add this entry to the `PreToolUse` list in
`~/.claude/settings.json` and keep the hooks that are already there. The matcher and the command are the ones of
`machina hook`:

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Edit|Write|MultiEdit|NotebookEdit",
        "hooks": [{ "type": "command", "command": "$HOME/.local/bin/board hook", "timeout": 5 }]
      }
    ]
  }
}
```

The hook needs board 0.12.0 or later. `./install.sh` puts the copy at `~/.local/bin/board`. To test the hook, ask
Claude Code to edit a `docs/board.md`. The call must fail with the message that names the verbs.

## Why it exists

A project board is one Markdown list of everything that is open. People and agents change it all day. They add an
item with its source. They close an item. They rewrite the line that says where to resume.

A hand edit, or a script that replaces text, starts with a read to copy the exact old text. An edit that someone
writes from memory can change the wrong item. It can also leave an old sentence in place.

`board` makes the edit by verb. A verb finds its item by its first words. It refuses a lead that is ambiguous or
missing. It writes the new text as given, and it prints the file that it changed. `board commit` then records the
board and the files that go with it, and nothing else.

## Install

You need Rust 1.88 or later to build from source. `board` runs on macOS and Linux.

    git clone https://github.com/cardoskydweller/board
    cd board
    ./install.sh            # cargo install a copy into ~/.local/bin, build sha and date in `board --version`
    ./install.sh ~/bin      # another bin directory (must end in /bin)

The script installs a copy and never a symlink into the checkout. Thus an edit of the checkout never changes the
installed copy.

Or build without the script:

    cargo install --git https://github.com/cardoskydweller/board --locked

Or download a binary and `SHA256SUMS` from the [Releases page](https://github.com/cardoskydweller/board/releases).
Each release has a binary for `aarch64-apple-darwin` and for `x86_64-unknown-linux-musl`. The release workflow builds
each binary from the public source. Check a binary before you run it:

    gh attestation verify board-<version>-<target> --repo cardoskydweller/board
    shasum -a 256 -c SHA256SUMS --ignore-missing

Then check the install:

    board --version
    board where

## Extending

This section lists what the tool already handles. Read it before you change the tool. Then you extend the tool and
do not work around it.

A verb is a function from the text of a board to the new text. It lives in `src/verbs.rs`. `src/main.rs` holds the
files, git and the record of each edit.

The tool has two dependencies. Each cost is from `cargo tree -e normal` (2026-12-25):

- `toolcrates-escape` (tag v0.4.0) writes hidden characters as escapes. It adds one crate and uses only the standard
  library.
- `toolmanifest` (tag v0.4.0, no default features) adds the update notice to `board --version`. It adds 12 crates:
  itself, `serde`, `serde_core`, `serde_derive`, `serde_json`, `syn`, `quote`, `proc-macro2`, `unicode-ident`,
  `itoa`, `memchr` and `zmij`.

Before you change a rule, add a before/after pair of boards to `tests/fixtures/` and a test in `tests/verbs.rs`. Use
a made-up board. The fixtures hold no text of a real project. Do not add a configuration file. If a board has a shape
that the rules do not fit, add a fixture and change a rule.

The tool already handles these cases:

- **Find an item by its lead.** `src/doc.rs` reads headings, items and paragraphs. An item has continuation lines and
  can have nested bullets. A lead compares plain text and uses no regular expression. A lead also finds a trigger by
  the start of its question. `add` can use a closed item as an anchor, by its title.
- **Change a board by verb.** `src/verbs.rs` has `next`, `resume`, `add`, `section`, `section-intro`, `close`,
  `edit`, `move`, `ask`, `asked`, `items` and `append`. Each verb takes the text of a board. It returns the new text
  and a one-line summary, or a refusal that names what it could not decide.
- **Keep the Resume-here block.** A full `resume` counts the words that it would drop, and refuses more than half.
  `--prepend` and `--append` add to the block. A one-line `resume` once replaced a block of about 5,000 characters in
  a board that git did not track.
- **Check a part of a board.** `--at` and `--flagged` cut the output of a large board to the items that you need.
- **Start a board.** `init` writes a board that every verb takes.
- **Commit a board.** `src/main.rs` and `src/ops.rs` make the commit and its subject. Each verb records its op in
  `board-ops` in the git directory. `commit` names that record. A hand edit gets a subject from the diff.
- **Check a board against git and gh.** `src/check.rs` finds the shas, the pull requests and the branches in each
  open item. It also finds the words that the facts contradict. `src/main.rs` asks git and gh for the facts. The tool has
  fixed word lists and fixed branch prefixes. "not in the ask" was read as a claim about a branch, so "not in" now
  needs a branch name after it.
- **Rewrite cited hashes.** `src/remap.rs` reads the `commit-map` of `git filter-repo`.
- **Refuse a hand edit.** `src/hook.rs` is the Claude Code hook. It has its own small JSON reader, so it needs no
  dependency.

The authors did not build these:

- **An undo of an edit.** `board-ops` holds hashes of the board, not the old text.
- **Status lines that the tool computes** from git or a deploy.
- **A guard for `edit --as`, `close --as` or `section-intro`** against a text that drops most of the old words.
- **A pattern for a lead.** A lead compares plain text only.
- **A wrap of text.** The tool writes text as given.
- **A new number for each item of a numbered list** after an insert or a delete.
- **A `section` at another level than its neighbour.**
- **A `move` to another place than the end of a section,** or to another file.
- **`--stdin` for `--replace` or `--as`.**
- **Other files from `init`:** a `CLAUDE.md`, a decision record or a `.gitignore`. `init` also writes no section other
  than `Now` and `Open`, except the empty sections that you name with `--section`.
- **A guard against two writers of one board** when no verb uses `--commit`.
- **A guard for the `--beside` files of `--commit`.** `--commit` is not on `remap`, `ask` and `asked`.
- **A fetch, or a check of deploy state,** in `check`. `check` does not read table rows.
- **A file of repo aliases,** or an `owner/repo#N` syntax, for `check`.
- **A test of the claims about a pull request** that is still open.
- **A `remap` of a file other than a board.**
- **A check that the new short hash is unique,** upper-case hex, or a commit map in another format.
- **An opt-out for one call of the hook.**
- **A check of what the edit changes,** a guard for shell commands, or a change of a settings file.

Each test file has one job. `tests/verbs.rs` tests the verbs on made-up boards. `tests/e2e.rs` runs the binary in a
temporary git repo. `tests/hook.rs` tests the hook. `tests/remap.rs` tests `remap`. `tests/closed_pipe.rs` tests that a
closed pipe ends the tool without a panic.

## Verified 2026-12-25

The build was 0.16.0. The first run used a copy of a real board in a new git repo. Each `check` run on a real board
was read-only.

    $ board resume "Monday: check the router."
    board: refused: this text drops 628 of the 629 words (4008 characters of words) of the Resume-here block at line 9; nothing written
    $ board resume --prepend "Monday first: the router check."
    board: edited <board> — resume: prepended Monday first: the router check.

With `--prepend` and `--append`, the only changes in the file were the two new texts.

On the real board, 0.15.1 flagged one item: the words "Not in scope" stood in it. 0.16.0 flags none. A full
`check --flagged` of that board took 3.3 s. `check --at` with two leads took 0.12 s.

A made-up board with one sha on `origin/dev`:

    - Order screen: a scope question for the owner, not in the ask (<sha>).
    - Transfers: merged in <sha>, not yet in production, not in production.
    - Loyalty card: <sha> is not in dev.

0.15.1 flagged all three items. `board check --flagged` of 0.16.0 prints only the third:

    board: check <board> — 3 open items name refs, 1 flagged (facts as of the last git fetch)
    line 7 "Loyalty card"
      d3a3a0e9a  on origin/dev
      ! says "not in" but d3a3a0e9a is on origin/dev

## Licence

MIT or Apache-2.0, at your choice. See [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).
