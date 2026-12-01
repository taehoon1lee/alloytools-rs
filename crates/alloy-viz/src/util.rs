//! Port of `edu.mit.csail.sdg.alloy4.Util` (the string comparators the visualizer sorts with).
//! Strings are compared as Java does: by UTF-16 code units.

/// Java `String.compareTo`: difference of the first differing UTF-16 unit, else length difference.
// Java: String.compareTo
pub fn java_compare_to(a: &str, b: &str) -> i32 {
    let mut ai = a.encode_utf16();
    let mut bi = b.encode_utf16();
    loop {
        match (ai.next(), bi.next()) {
            (Some(x), Some(y)) => {
                if x != y {
                    return x as i32 - y as i32;
                }
            }
            (Some(_), None) | (None, Some(_)) => {
                return utf16_len(a) as i32 - utf16_len(b) as i32;
            }
            (None, None) => return 0,
        }
    }
}

/// A `String` with Java's `compareTo` order, for `TreeSet<String>` ports (UTF-16 code units).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JavaStr(pub String);

impl PartialOrd for JavaStr {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for JavaStr {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        java_compare_to(&self.0, &other.0).cmp(&0)
    }
}

/// Java `String.compareToIgnoreCase` (per code point: upper-case, then lower-case, then difference).
// Java: String.compareToIgnoreCase / CaseInsensitiveComparator.compare
// JDK 16+ (StringUTF16.compareToCI) walks code points, not UTF-16 units: a supplementary
// character is compared as one code point (U+1F600 vs U+FF21 gives 0x1F600 - 0xFF41 = 63167).
pub fn java_compare_to_ignore_case(a: &str, b: &str) -> i32 {
    let ac: Vec<u32> = a.chars().map(|c| c as u32).collect();
    let bc: Vec<u32> = b.chars().map(|c| c as u32).collect();
    let n = ac.len().min(bc.len());
    for k in 0..n {
        let mut c1 = ac[k];
        let mut c2 = bc[k];
        if c1 != c2 {
            c1 = to_upper_cp(c1);
            c2 = to_upper_cp(c2);
            if c1 != c2 {
                c1 = to_lower_cp(c1);
                c2 = to_lower_cp(c2);
                if c1 != c2 {
                    return c1 as i32 - c2 as i32;
                }
            }
        }
    }
    utf16_len(a) as i32 - utf16_len(b) as i32
}

/// Java `Character.toUpperCase(int)`: single-char mappings only; multi-char mappings are unchanged.
fn to_upper_cp(cp: u32) -> u32 {
    match char::from_u32(cp) {
        Some(c) => {
            let mut it = c.to_uppercase();
            match (it.next(), it.next()) {
                (Some(up), None) => up as u32,
                _ => cp,
            }
        }
        None => cp,
    }
}

/// Java `Character.toLowerCase(int)` (see `to_upper_cp`).
fn to_lower_cp(cp: u32) -> u32 {
    match char::from_u32(cp) {
        Some(c) => {
            let mut it = c.to_lowercase();
            match (it.next(), it.next()) {
                (Some(lo), None) => lo as u32,
                _ => cp,
            }
        }
        None => cp,
    }
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Port of `Util.slashComparator` (a `Comparator<String>`; `None` is Java `null`).
/// Returns 0 iff the strings are equal; otherwise the sign is what the visualizer sorts by.
// Java: Util.slashComparator.compare
pub fn slash_comparator(a: Option<&str>, b: Option<&str>) -> i32 {
    let (a, b) = match (a, b) {
        (None, None) => return 0,
        (None, Some(_)) => return -1,
        (Some(_), None) => return 1,
        (Some(a), Some(b)) => (a, b),
    };
    if a == b {
        return 0;
    }
    // (1) builtin names "extends" and "in" sort ahead of everything else
    if a == "extends" {
        return -1;
    } else if b == "extends" {
        return 1;
    }
    if a == "in" {
        return -1;
    } else if b == "in" {
        return 1;
    }
    // (2) "this/..." names sort ahead of other names
    if a.starts_with("this/") {
        if !b.starts_with("this/") {
            return -1;
        }
    } else if b.starts_with("this/") {
        return 1;
    }
    // (3) fewer '/' sorts first
    let account = a.chars().filter(|&c| c == '/').count();
    let bcount = b.chars().filter(|&c| c == '/').count();
    if account != bcount {
        return if account < bcount { -1 } else { 1 };
    }
    // (4) case-insensitive, then (5) case-sensitive
    let result = java_compare_to_ignore_case(a, b);
    if result != 0 {
        result
    } else {
        java_compare_to(a, b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slash_order_matches_java_rules() {
        let mut v = vec!["this/a", "b", "a/c", "extends", "a/B", "in", "B", "a/b"];
        v.sort_by(|x, y| slash_comparator(Some(x), Some(y)).cmp(&0));
        assert_eq!(
            v,
            vec!["extends", "in", "this/a", "B", "b", "a/B", "a/b", "a/c"]
        );
    }

    #[test]
    fn nulls_and_equality() {
        assert_eq!(slash_comparator(None, None), 0);
        assert_eq!(slash_comparator(None, Some("x")), -1);
        assert_eq!(slash_comparator(Some("x"), None), 1);
        assert_eq!(slash_comparator(Some("x"), Some("x")), 0);
    }

    #[test]
    fn compare_to_ignore_case_returns_java_difference() {
        assert_eq!(java_compare_to_ignore_case("abc", "ABD"), -1);
        assert_eq!(java_compare_to_ignore_case("ab", "abc"), -1);
        assert_eq!(java_compare_to("a", "b"), -1);
        assert_eq!(java_compare_to("B", "b"), -32);
        // Java 16+ compareToIgnoreCase compares code points: U+1F600 vs U+FF21 (-> U+FF41).
        assert_eq!(java_compare_to_ignore_case("S\u{1F600}", "S\u{FF21}"), 0x1F600 - 0xFF41);
        assert_eq!(java_compare_to("S\u{1F600}", "S\u{FF21}"), 0xD83D - 0xFF21);
    }
}

/// Java `Util.tail`: the text after the last `/`; a leading `$` is kept when the rest does not start with one.
// Java: Util.tail
pub fn tail(s: &str) -> String {
    let label = match s.rfind('/') {
        Some(i) => &s[i + 1..],
        None => s,
    };
    if s.starts_with('$') && !label.starts_with('$') {
        format!("${label}")
    } else {
        label.to_string()
    }
}

/// Java `Util.tailThis`: removes every `this/` (`string.replace("this/", "")`).
// Java: Util.tailThis
pub fn tail_this(s: &str) -> String {
    s.replace("this/", "")
}
