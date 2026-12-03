# Changelog

What changed in each version, and why.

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
