//! Helpers that `tests/verbs.rs` and `tests/private_replay.rs` share.

use board::verbs::*;

pub fn line_starting<'a>(doc: &'a str, prefix: &str) -> &'a str {
    let hits: Vec<&str> = doc.lines().filter(|l| l.starts_with(prefix)).collect();
    assert_eq!(hits.len(), 1, "fixture line {prefix:?}");
    hits[0]
}

/// "- text. Source." → ("text.", "Source")
pub fn split_source(line: &str) -> (String, String) {
    let body = line.strip_prefix("- ").unwrap();
    let cut = body[..body.len() - 1].rfind(". ").unwrap() + 1;
    (body[..cut].to_string(), body[cut + 1..body.len() - 1].to_string())
}

pub fn add_end<'a>(text: &'a str, source: &'a str, section: &'a str, group: bool) -> AddArgs<'a> {
    AddArgs {
        text,
        source,
        section: Some(section),
        at: Where::End,
        group,
    }
}

pub fn sec<'a>(heading: &'a str, at: SectionAt<'a>) -> SectionArgs<'a> {
    SectionArgs {
        heading,
        at,
        intro: None,
    }
}
