# Changelog

What changed in each version, and why.

## 0.16.0 — 2026-12-25

**A change to a full `resume`.** When `resume "<text>"` drops more than half of the words of the old block, the tool
changes nothing and exits 1. Pass `--replace-all` to rewrite the block. A script that rewrites the block needs
this flag.

- **`resume --prepend` and `--append`** add text to the Resume-here block and keep the old text.
- **`check --at "<lead>"`** (repeatable) checks only the named items. **`check --flagged`** prints only the items with
  a `!` line.
- **The "not in" rule of `check`** fires only when a branch name follows. "not in the ask" gives no flag.
- **Hidden characters.** The tool writes each one in its output as an escape.
- **`--version`** says when a newer release exists.
- **Dependencies.** The tool now has two: `toolcrates-escape` and `toolmanifest`.

## 0.15.1 — 2026-12-03

The code is the same as 0.15.0. This is the first release whose binaries come only from the public release workflow, with an attestation for each file.

## 0.15.0 — 2026-12-02

**New: open source.** `board` is now public under the licence MIT OR Apache-2.0. Two verbs change: `init` and `ask`. Every other verb does what it did in 0.14.0.

- **`init` writes only `## Now` and `## Open`.** In 0.14.0 it also wrote a third section, for lessons. A repeatable `--section "<heading>"` adds each named section, empty, after `## Open`.
- **`ask` writes a new intro.** When `ask` makes the section "Ask the owner when the moment arrives", the intro now starts "Ask each question when its moment arrives, not before." The 0.14.0 intro quoted one person. Sections that exist do not change.

- **Release binaries.** A tag `v<version>` starts the release workflow. It builds `aarch64-apple-darwin` and `x86_64-unknown-linux-musl`, attests each file, and publishes the files with a `SHA256SUMS` file. The README shows how to check them.
- **CI.** Each push to `main` and each pull request runs `cargo clippy --all-targets -- -D warnings` and `cargo test --locked`.
- **Clippy is clean.** The lint `needless_borrow` fired on seven lines of `src/main.rs` and on one line of `src/verbs.rs`. The code is the same, with the borrows removed. A test used a type that clippy called too complex.
- **Tests.** The public tests use made-up boards. Each behaviour that a test proved on a real board has a public test on a made-up board.
- **Help text.** The text names `regesta deferred --open`. The tool was called `ledger` before.

Earlier versions, 0.1.0 to 0.14.0, were private. Their history stays in the private repository.
