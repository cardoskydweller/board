//! A unified diff for `--dry-run`. Every verb changes one contiguous run of lines, so trimming the
//! common prefix and suffix gives a correct (if not always minimal) single hunk.

pub fn unified(old: &str, new: &str, label: &str) -> String {
    if old == new {
        return String::new();
    }
    let a: Vec<&str> = old.split('\n').collect();
    let b: Vec<&str> = new.split('\n').collect();
    let mut pre = 0;
    while pre < a.len() && pre < b.len() && a[pre] == b[pre] {
        pre += 1;
    }
    let mut suf = 0;
    while suf < a.len() - pre && suf < b.len() - pre && a[a.len() - 1 - suf] == b[b.len() - 1 - suf] {
        suf += 1;
    }
    const CTX: usize = 3;
    let s = pre.saturating_sub(CTX);
    let a_end = (a.len() - suf + CTX).min(a.len());
    let b_end = (b.len() - suf + CTX).min(b.len());
    let mut out = format!("--- a/{label}\n+++ b/{label}\n");
    out.push_str(&format!("@@ -{},{} +{},{} @@\n", s + 1, a_end - s, s + 1, b_end - s));
    for l in &a[s..pre] {
        out.push_str(&format!(" {l}\n"));
    }
    for l in &a[pre..a.len() - suf] {
        out.push_str(&format!("-{l}\n"));
    }
    for l in &b[pre..b.len() - suf] {
        out.push_str(&format!("+{l}\n"));
    }
    for l in &a[a.len() - suf..a_end] {
        out.push_str(&format!(" {l}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_hunk_with_context() {
        let d = unified("a\nb\nc\nd\ne\nf\ng\n", "a\nb\nc\nX\ne\nf\ng\n", "board.md");
        assert_eq!(
            d,
            "--- a/board.md\n+++ b/board.md\n@@ -1,7 +1,7 @@\n a\n b\n c\n-d\n+X\n e\n f\n g\n"
        );
    }

    #[test]
    fn pure_insertion() {
        let d = unified("a\nb\n", "a\nnew\nb\n", "f");
        assert!(d.contains("+new\n"), "{d}");
        assert!(!d.contains("-a"), "{d}");
    }

    #[test]
    fn identical_is_empty() {
        assert_eq!(unified("x\n", "x\n", "f"), "");
    }
}
