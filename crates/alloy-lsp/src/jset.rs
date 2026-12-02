//! Iteration order of `java.util.HashSet<String>`, for the server's `fileUrisOfLastPublishedDiagnostics`.
//! Port of the java.util.HashMap bucket layout the Java server iterates (AlloyTextDocumentService.java:
//! `fileUrisOfLastPublishedDiagnostics.stream().forEach(...)` clears the uris in HashSet order).
//! Model: table capacity starts at 16 and doubles when size exceeds 0.75 * capacity (never shrinks, `clear()`
//! keeps it); an element sits in bucket `(h ^ (h >>> 16)) & (cap - 1)` with `h = String.hashCode()`; buckets are
//! walked in index order and each bucket keeps its insertion order (resizing preserves it). Treeified buckets
//! (8+ collisions) are not modelled.

/// Insertion-ordered set whose `iter()` yields Java's HashSet order.
#[derive(Debug, Clone)]
pub struct JavaStringSet {
    items: Vec<String>,
    capacity: usize,
}

impl Default for JavaStringSet {
    fn default() -> Self {
        JavaStringSet { items: Vec::new(), capacity: 16 }
    }
}

/// Java `String.hashCode()`: `h = 31 * h + c` over UTF-16 code units, wrapping i32.
pub fn java_hash(s: &str) -> i32 {
    let mut h: i32 = 0;
    for unit in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(unit as i32);
    }
    h
}

impl JavaStringSet {
    pub fn contains(&self, s: &str) -> bool {
        self.items.iter().any(|u| u == s)
    }

    /// Java `add`: a present element keeps its place; a new one may trigger the table doubling.
    pub fn add(&mut self, s: &str) {
        if self.contains(s) {
            return;
        }
        self.items.push(s.to_string());
        if self.items.len() > self.capacity * 3 / 4 {
            self.capacity *= 2;
        }
    }

    /// Java `clear`: removes the elements but keeps the table size.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// The elements in Java iteration order.
    pub fn iter_java_order(&self) -> Vec<String> {
        let mask = (self.capacity - 1) as u32;
        let mut keyed: Vec<(u32, usize, &String)> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let h = java_hash(s) as u32;
                ((h ^ (h >> 16)) & mask, i, s)
            })
            .collect();
        keyed.sort_by_key(|(b, i, _)| (*b, *i));
        keyed.into_iter().map(|(_, _, s)| s.clone()).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_matches_java_string_hash() {
        assert_eq!(java_hash("a"), 97);
        assert_eq!(java_hash("ab"), 97 * 31 + 98);
    }

    #[test]
    fn bucket_order_then_insertion() {
        let mut s = JavaStringSet::default();
        // "b" (98) is in bucket 2, "a" (97) in bucket 1 of a 16-slot table
        s.add("b");
        s.add("a");
        assert_eq!(s.iter_java_order(), vec!["a".to_string(), "b".to_string()]);
        s.add("a");
        assert_eq!(s.iter_java_order().len(), 2);
        s.clear();
        assert!(s.is_empty());
    }
}
