//! What each editing verb did, so `board commit` names it. A verb appends one line for each op to `board-ops` in
//! the git dir: `<write id>\t<hash of the board before>\t<hash after>\t<verb>\t<name>`. `commit` uses the ops only when they
//! lead from the board at HEAD to the board as it is now; anything else (a hand edit, ops of an edit that was
//! reverted) is not a record of this change, and `commit` summarizes the diff instead.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// (verb, name).
pub type Op = (String, String);

/// FNV-1a over the bytes: the same on every run, which a hash of the standard library does not promise.
fn hash(s: &str) -> String {
    let h = s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("{h:016x}")
}

/// The id of one write: the process, a counter and the clock, so that two writes never share one, also when they
/// take the board between the same two texts.
fn write_id() -> String {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    format!("{}-{}-{nanos}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed))
}

/// The lines for one write of the board that took `before` to `after`: `<id>\t<before>\t<after>\t<verb>\t<name>`.
pub fn lines(before: &str, after: &str, ops: &[Op]) -> String {
    let (id, b, a) = (write_id(), hash(before), hash(after));
    ops.iter().map(|(v, n)| format!("{id}\t{b}\t{a}\t{v}\t{}\n", n.replace(['\t', '\n', '\r'], " "))).collect()
}

/// The ops of the writes that took the board from `head` to `now`, oldest first; `None` when the record holds no
/// such chain. The rows of one write share an id. A line with another number of columns (damaged, or written by
/// a version before the id) is skipped.
pub fn chain(record: &str, head: &str, now: &str) -> Option<Vec<Op>> {
    let rows: Vec<Vec<&str>> = record.lines().map(|l| l.splitn(5, '\t').collect()).filter(|r: &Vec<&str>| r.len() == 5).collect();
    let (head, mut want) = (hash(head), hash(now));
    let (mut end, mut out) = (rows.len(), Vec::new());
    while want != head {
        end = rows[..end].iter().rposition(|r| r[2] == want)? + 1;
        let id = rows[end - 1][0];
        let start = rows[..end].iter().rposition(|r| r[0] != id).map_or(0, |p| p + 1);
        out.splice(0..0, rows[start..end].iter().map(|r| (r[3].to_string(), r[4].to_string())));
        (end, want) = (start, rows[end - 1][1].to_string());
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(v: &str, n: &str) -> Op {
        (v.into(), n.into())
    }

    #[test]
    fn a_chain_of_writes_from_head_to_now_gives_their_ops_in_order() {
        let r = [lines("a", "b", &[op("add", "X")]), lines("b", "c", &[op("close", "Y"), op("close", "Z")])].concat();
        assert_eq!(chain(&r, "a", "c"), Some(vec![op("add", "X"), op("close", "Y"), op("close", "Z")]));
        assert_eq!(chain(&r, "b", "c"), Some(vec![op("close", "Y"), op("close", "Z")]));
    }

    #[test]
    fn ops_that_do_not_lead_to_the_board_are_no_record_of_it() {
        let r = lines("a", "b", &[op("add", "X")]);
        assert_eq!(chain(&r, "a", "hand edit"), None, "a hand edit after the verbs");
        assert_eq!(chain(&r, "z", "b"), None, "the verbs started from another board");
        assert_eq!(chain("", "a", "b"), None, "no record");
    }

    #[test]
    fn ops_of_an_edit_that_was_reverted_are_left_out() {
        let r = [lines("a", "b", &[op("add", "reverted")]), lines("a", "c", &[op("close", "kept")])].concat();
        assert_eq!(chain(&r, "a", "c"), Some(vec![op("close", "kept")]));
    }

    #[test]
    fn two_writes_between_the_same_two_texts_are_two_writes() {
        // add, revert the file, the same add again: the record holds both, and only the last one is this change
        let r = [lines("a", "b", &[op("add", "Gamma")]), lines("a", "b", &[op("add", "Gamma")])].concat();
        assert_eq!(chain(&r, "a", "b"), Some(vec![op("add", "Gamma")]));
    }

    #[test]
    fn a_damaged_line_is_skipped() {
        let r = format!("junk\n\none\ttwo\n{}junk\n\none\ttwo\n", lines("a", "b", &[op("add", "X")]));
        assert_eq!(chain(&r, "a", "b"), Some(vec![op("add", "X")]));
    }

    #[test]
    fn a_tab_or_newline_in_a_name_stays_in_its_line() {
        let r = lines("a", "b", &[op("add", "x\ty\nz")]);
        assert_eq!(chain(&r, "a", "b"), Some(vec![op("add", "x y z")]));
    }
}
