//! Port of the atom-renaming half of `edu.mit.csail.sdg.translator.A4Solution.rename`, which
//! `A4SolutionReader` triggers through `sol.solve(...)` for every `<instance>`. The XML labels are
//! replaced for every primitive sig, children first: the sig's own atoms get `<SigName>$<i>`, where
//! `i` counts them in trace order (each state lists its atoms sorted, the Kodkod universe order).
//! When the sig is the element of an ordering (`next`/`prev` field, Java `isOrder`), the chain
//! order is used instead. Atoms already named by a sub-sig are skipped.
//! Only atom labels change; ids, sig order and tuple order do not.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::raw::{RawRelation, RawSig, RawSolution, RawState};
use crate::util::tail_this;

/// Java `A4Solution.rename` (reader path, `s == null`): original XML atom label -> new label.
// Java: A4Solution.rename (top-level loop, `nexts` from the ordering fields, recursive children)
pub fn rename_map(raw: &RawSolution) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some(first) = raw.states.first() else {
        return map;
    };
    let nexts = orders(first);
    let mut names: HashSet<String> = HashSet::new(); // Java UniqueNameGenerator `un`
    for s in &first.sigs {
        if is_root(first, s) {
            rename_sig(raw, first, &s.id, &nexts, &mut map, &mut names);
        }
    }
    map
}

/// Returns a copy of `raw` with every renamed atom label replaced (sig atoms and tuple atoms).
pub fn apply_renames(raw: &RawSolution) -> RawSolution {
    let map = rename_map(raw);
    if map.is_empty() {
        return raw.clone();
    }
    let mut out = raw.clone();
    let rn = |s: &mut String| {
        if let Some(new) = map.get(s.as_str()) {
            *s = new.clone();
        }
    };
    for st in &mut out.states {
        for sig in &mut st.sigs {
            for a in &mut sig.atoms {
                rn(a);
            }
        }
        for rel in st.fields.iter_mut().chain(st.skolems.iter_mut()) {
            for t in &mut rel.tuples {
                for a in t {
                    rn(a);
                }
            }
        }
    }
    out
}

/// A primitive sig whose parent is univ (Java `PrimSig.isTopLevel`): not builtin, not a subset sig.
fn is_root(st: &RawState, s: &RawSig) -> bool {
    if s.builtin || !s.parents.is_empty() {
        return false;
    }
    match st.sigs.iter().find(|p| p.id == s.parent_id) {
        Some(p) => p.builtin,
        None => true,
    }
}

/// Java `s.children()`: the primitive sigs whose parent is `id`, in document order.
fn children<'a>(st: &'a RawState, id: &str) -> Vec<&'a RawSig> {
    st.sigs
        .iter()
        .filter(|c| !c.builtin && c.parents.is_empty() && c.parent_id == id)
        .collect()
}

/// Java `a2k(s)` in one state: the sig's own atoms plus those of its primitive descendants (sorted).
fn closure(st: &RawState, id: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if let Some(s) = st.sigs.iter().find(|s| s.id == id) {
        out.extend(s.atoms.iter().cloned());
    }
    for c in children(st, id) {
        out.extend(closure(st, &c.id));
    }
    out
}

/// Java `A4Solution.rename` (`nexts` block): for each `next` then each `prev` field of a sig, the
/// element sig's chain order (`isOrder`), keyed by the element sig id. Evaluated on the first state.
// Java: A4Solution.rename (the "Find all suitable next or prev relations" loops)
fn orders(st: &RawState) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for (name, transposed) in [("next", false), ("prev", true)] {
        for sig in &st.sigs {
            for f in st.fields.iter().filter(|f| f.parent_id.as_deref() == Some(sig.id.as_str())) {
                if !f.label.eq_ignore_ascii_case(name) || f.types.len() != 1 {
                    continue;
                }
                let t = &f.types[0];
                if t.len() == 3 {
                    let one = st.sigs.iter().find(|s| s.id == t[0]).is_some_and(|s| s.is_one);
                    if one && t[1] == t[2] && !out.contains_key(&t[1]) {
                        let set = closure(st, &t[1]);
                        if set.len() <= 1 {
                            continue;
                        }
                        let owner = closure(st, &t[0]);
                        let pairs = pairs_of(f, transposed, |r| owner.contains(&r[0]), 1);
                        if let Some(list) = is_order(&pairs, &set) {
                            out.insert(t[1].clone(), list);
                        }
                    }
                } else if t.len() == 2 && t[0] == t[1] && !out.contains_key(&t[0]) {
                    let set = closure(st, &t[0]);
                    if set.len() <= 1 {
                        continue;
                    }
                    let pairs = pairs_of(f, transposed, |_| true, 0);
                    if let Some(list) = is_order(&pairs, &set) {
                        out.insert(t[0].clone(), list);
                    }
                }
            }
        }
    }
    out
}

/// The `(col1, col2)` pairs of a 3-column field whose col0 passes `keep` (3-column case), or the
/// `(col0, col1)` pairs of a 2-column field (`skip` = 0). `transposed` swaps the pair (Java `.transpose()`).
fn pairs_of(
    f: &RawRelation,
    transposed: bool,
    keep: impl Fn(&[String]) -> bool,
    skip: usize,
) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    for r in &f.tuples {
        if r.len() < skip + 2 || !keep(r) {
            continue;
        }
        let (a, b) = (r[skip].clone(), r[skip + 1].clone());
        out.insert(if transposed { (b, a) } else { (a, b) });
    }
    out
}

/// Java `A4Solution.isOrder(b, u)`: the chain `head, b(head), ...` through all of `u`, or `None`.
// Java: A4Solution.isOrder
fn is_order(b: &BTreeSet<(String, String)>, u: &BTreeSet<String>) -> Option<Vec<String>> {
    let n = u.len();
    if b.is_empty() && n <= 1 {
        return Some(Vec::new());
    }
    if n == 0 || b.len() != n - 1 {
        return None;
    }
    let right: HashSet<&str> = b.iter().map(|p| p.1.as_str()).collect();
    let head = u.iter().find(|x| !right.contains(x.as_str()))?;
    let mut list = vec![head.clone()];
    let mut cur = head.clone();
    loop {
        match b.iter().find(|p| p.0 == cur) {
            None => return if list.len() == n { Some(list) } else { None },
            Some(p) => {
                if list.len() == n || !u.contains(&p.1) {
                    return None;
                }
                cur = p.1.clone();
                list.push(cur.clone());
            }
        }
    }
}

// Java: A4Solution.rename (non-top-level part): children first, then `signame$i` for the own atoms.
fn rename_sig(
    raw: &RawSolution,
    first: &RawState,
    id: &str,
    nexts: &HashMap<String, Vec<String>>,
    map: &mut HashMap<String, String>,
    names: &mut HashSet<String>,
) {
    let Some(sig) = first.sigs.iter().find(|s| s.id == id) else {
        return;
    };
    for c in children(first, id) {
        rename_sig(raw, first, &c.id, nexts, map, names);
    }
    // Java UniqueNameGenerator.make: append ' until unused.
    let mut signame = tail_this(&sig.label);
    while !names.insert(signame.clone()) {
        signame.push('\'');
    }
    // Java: list = a2k(s) for every trace state (duplicates kept), each state in sorted order.
    let mut list: Vec<String> = Vec::new();
    for st in &raw.states {
        list.extend(closure(st, id));
    }
    // Java: if the chain order covers exactly the same tuples, it replaces the list.
    if let Some(order) = nexts.get(id) {
        let all_in = list.iter().all(|a| order.contains(a));
        if order.len() == list.len() && all_in {
            list = order.clone();
        }
    }
    // Java: each unclaimed atom gets the next index; claimed atoms do not advance it.
    let mut i = 0usize;
    for label in list {
        if map.contains_key(&label) {
            continue;
        }
        map.insert(label, format!("{signame}${i}"));
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raw::read_solution;
    use crate::xml::XmlNode;

    fn set(xs: &[&str]) -> BTreeSet<String> {
        xs.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn is_order_walks_the_chain_from_its_head() {
        let b: BTreeSet<(String, String)> = [("b", "c"), ("a", "b")]
            .iter()
            .map(|(x, y)| (x.to_string(), y.to_string()))
            .collect();
        assert_eq!(is_order(&b, &set(&["a", "b", "c"])), Some(vec!["a".into(), "b".into(), "c".into()]));
        assert_eq!(is_order(&b, &set(&["a", "b", "c", "d"])), None);
    }

    #[test]
    fn renames_by_sorted_rank_with_children_first() {
        // Person$10 sorts third (after $0 and $1), so it becomes Person$2 (handshake#2 rule).
        let xml = r#"<alloy builddate="x"><instance bitwidth="4" maxseq="3" mintrace="-1" maxtrace="-1" command="Run show for 3" filename="f.als" tracelength="1" looplength="1">
<sig label="seq/Int" ID="0" parentID="1" builtin="yes"></sig>
<sig label="Int" ID="1" parentID="2" builtin="yes"></sig>
<sig label="univ" ID="2" builtin="yes"></sig>
<sig label="this/Person" ID="5" parentID="2"><atom label="Person$0"/><atom label="Person$1"/><atom label="Person$10"/><atom label="Person$2"/></sig>
<sig label="this/Hilary" ID="6" parentID="5" one="yes"><atom label="Person$2"/></sig>
</instance></alloy>"#;
        let raw = read_solution(&XmlNode::parse(xml).expect("xml")).expect("raw");
        let map = rename_map(&raw);
        // Hilary is a child: it claims Person$2 as Hilary$0 first.
        assert_eq!(map.get("Person$2").map(String::as_str), Some("Hilary$0"));
        assert_eq!(map.get("Person$0").map(String::as_str), Some("Person$0"));
        assert_eq!(map.get("Person$10").map(String::as_str), Some("Person$2"));
        assert_eq!(map.get("Person$1").map(String::as_str), Some("Person$1"));
        let out = apply_renames(&raw);
        assert_eq!(out.states[0].sigs[3].atoms[2], "Person$2");
    }
}
