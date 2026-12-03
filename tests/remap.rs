//! `board remap`. The commit map is a real `.git/filter-repo/commit-map` (git-filter-repo, a scratch repo of three
//! commits rewritten with `--path f1.txt`, which pruned two of them).

use board::remap::{parse_commit_map, remap};

const MAP: &str = include_str!("fixtures/filter-repo.commit-map");

#[test]
fn the_commit_map_parses_with_its_header_and_pruned_rows() {
    let pairs = parse_commit_map(MAP).unwrap();
    assert_eq!(pairs.len(), 3);
    assert_eq!(pairs[1], ("dedebc9d81af1802a0b4b6362ab9bd27e3a71c45".into(), "619a380cbdf35c63cab4bd52c4da9484fc5bde4f".into()));
    let e = parse_commit_map("old new\nabc 123\n").unwrap_err();
    assert!(e.contains("line 2"), "{e}");
    assert!(parse_commit_map("old new\n").is_err());
}

#[test]
fn short_and_long_citations_are_rewritten_at_their_length_and_pruned_ones_reported() {
    let pairs = parse_commit_map(MAP).unwrap();
    let board = "- [ ] Fixed in `dedebc9`; see dedebc9d81af1802a0b4b6362ab9bd27e3a71c45.\n- Dropped a28756d. Not a hash: deadbeefcafe0, 2026102, dedebc.\n";
    let o = remap(board, &pairs).unwrap();
    assert_eq!(
        o.text,
        "- [ ] Fixed in `619a380`; see 619a380cbdf35c63cab4bd52c4da9484fc5bde4f.\n- Dropped a28756d. Not a hash: deadbeefcafe0, 2026102, dedebc.\n"
    );
    assert!(o.summary.contains("line 1: dedebc9 → 619a380"), "{}", o.summary);
    assert!(o.summary.contains("line 1: dedebc9d81af1802a0b4b6362ab9bd27e3a71c45 → 619a380c"), "{}", o.summary);
    assert!(o.summary.contains("line 2: a28756d was pruned"), "{}", o.summary);
}

#[test]
fn a_citation_that_names_two_mapped_commits_refuses() {
    let pairs = vec![("abcdef1000".to_string(), "1111111".to_string()), ("abcdef1999".to_string(), "2222222".to_string())];
    let e = remap("see abcdef1\n", &pairs).err().unwrap();
    assert!(e.contains("line 1: `abcdef1` names 2 commits"), "{e}");
    // --from/--to with a short old hash: a longer citation that starts with it is rewritten too.
    let o = remap("a bc52a6f b bc52a6f00aa\n", &[("bc52a6f".into(), "9f8e7d6c5b".into())]).unwrap();
    assert_eq!(o.text, "a 9f8e7d6 b 9f8e7d6c5b\n");
}
