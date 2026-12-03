//! `board`: edit a project board markdown file by verb. The verbs are pure text → text
//! functions in [`verbs`]; `main.rs` adds discovery, the git guards, atomic writes and commit.

pub mod check;
pub mod diff;
pub mod doc;
pub mod hook;
pub mod ops;
pub mod remap;
pub mod verbs;
