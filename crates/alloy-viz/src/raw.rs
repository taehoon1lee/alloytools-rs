//! Port of the XML half of `edu.mit.csail.sdg.translator.A4SolutionReader` (what the visualizer reads).
//!
//! Java builds `Sig`/`Field`/`ExprVar` objects and `TupleSet`s while it validates the XML. This module
//! keeps only the plain data (labels, flags, parent ids, own atoms, field/skolem column lists and
//! tuples per `<instance>` state) and the same validation errors in the same order. The object
//! graph and the sig-atom closure (`expr2ts` of ancestors) come in a later step (G1.3b).
//!
//! Java: A4SolutionReader.read / parseSig / parseField / parseSkolem / parseTuple / parseTuples / parseType

use crate::xml::XmlNode;
use std::collections::{BTreeSet, HashMap};
use std::fmt;

/// A failure at the point where Java would throw. `kind` is the Java exception class name
/// used by the harness protocol (`IOException`, `ErrorSyntax`, `ErrorFatal`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolutionError {
    pub kind: &'static str,
    pub msg: String,
}

impl fmt::Display for SolutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.msg)
    }
}

impl std::error::Error for SolutionError {}

fn io_err(msg: String) -> SolutionError {
    SolutionError {
        kind: "IOException",
        msg,
    }
}

fn syntax_err(msg: &str) -> SolutionError {
    SolutionError {
        kind: "ErrorSyntax",
        msg: msg.to_string(),
    }
}

fn fatal_err(msg: String) -> SolutionError {
    SolutionError {
        kind: "ErrorFatal",
        msg,
    }
}

/// Java `Integer.parseInt` on an attribute; a failure is the `NumberFormatException` that
/// `A4SolutionReader.read` wraps into `ErrorFatal("Fatal error occurred: ...")`.
fn java_int(s: &str) -> Result<i32, SolutionError> {
    s.parse::<i32>().map_err(|_| {
        fatal_err(format!(
            "Fatal error occurred: java.lang.NumberFormatException: For input string: \"{s}\""
        ))
    })
}

/// `<instance>` attributes read by the constructor (`A4SolutionReader` ctor, l.346-380).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawHeader {
    pub command: String,
    pub filename: String,
    pub bitwidth: i32,
    pub maxseq: i32,
    pub mintrace: i32,
    pub maxtrace: i32,
    pub tracelength: i32,
    pub looplength: i32,
    /// Java `StaticInstanceReader`: `"yes".equals(inst.getAttribute("metamodel"))`.
    pub is_meta: bool,
}

/// A `<sig>` node. Subset sigs have `parents` (their `<type ID>` children); primitive sigs have `parent_id`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawSig {
    pub id: String,
    pub label: String,
    pub builtin: bool,
    pub is_abstract: bool,
    pub is_one: bool,
    pub is_lone: bool,
    pub is_some: bool,
    pub is_private: bool,
    pub is_meta: bool,
    pub is_enum: bool,
    pub is_exact: bool,
    pub is_var: bool,
    /// `parentID` attribute; only meaningful when `parents` is empty.
    pub parent_id: String,
    /// `<type ID=..>` children of a subset sig (empty for primitive sigs).
    pub parents: Vec<String>,
    /// Atoms listed directly under this `<sig>` (document order). Ancestors' tuple sets are
    /// built from these later (Java `expr2ts` propagation).
    pub atoms: Vec<String>,
}

/// A `<field>` or `<skolem>` node. Skolems have no parent, `meta` or `var` flags.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawRelation {
    pub id: String,
    pub label: String,
    pub is_private: bool,
    pub is_meta: bool,
    pub is_var: bool,
    /// Field owner sig id (`parentID`); `None` for skolems.
    pub parent_id: Option<String>,
    /// One entry per `<types>` child: the sig ids of its `<type>` children, in order (a product).
    /// Java folds these with `Expr.plus` (union) into one type.
    pub types: Vec<Vec<String>>,
    /// Arity of the relation (length of the first product).
    pub arity: usize,
    /// Tuples: one `Vec` of atom labels per `<tuple>` child, in document order.
    pub tuples: Vec<Vec<String>>,
}

/// The sigs, fields and skolems of one `<instance>` (one trace state in temporal solutions).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawState {
    pub sigs: Vec<RawSig>,
    pub fields: Vec<RawRelation>,
    pub skolems: Vec<RawRelation>,
}

/// A whole solution file: header of the first `<instance>`, one `RawState` per `<instance>` node.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawSolution {
    pub header: RawHeader,
    pub states: Vec<RawState>,
    /// Every atom label seen in any state's `<sig>` nodes, plus the integer atoms of the bitwidth
    /// (Java `atoms` TreeSet; `String` ordering here is by code point, identical to Java for BMP text).
    pub atoms: BTreeSet<String>,
    /// Atoms of the builtin `String` sig (Java `strings`).
    pub strings: BTreeSet<String>,
}

/// Java `A4SolutionReader.read(sigs, xml)` restricted to the XML side.
pub fn read_solution(root: &XmlNode) -> Result<RawSolution, SolutionError> {
    // Java: if (!xml.is("alloy")) throw new ErrorSyntax(...)
    if !root.is("alloy") {
        return Err(syntax_err(
            "The XML file's root node must be <alloy> or <instance>.",
        ));
    }
    let instances: Vec<&XmlNode> = root.children_of("instance").collect();
    let first = *instances
        .first()
        .ok_or_else(|| syntax_err("The XML file must contain an <instance> element."))?;

    let bitwidth = java_int(first.get_attribute("bitwidth"))?;
    let maxseq = java_int(first.get_attribute("maxseq"))?;
    let trace = (|| -> Option<(i32, i32, i32, i32)> {
        Some((
            first.get_attribute("mintrace").parse().ok()?,
            first.get_attribute("maxtrace").parse().ok()?,
            first.get_attribute("tracelength").parse().ok()?,
            first.get_attribute("looplength").parse().ok()?,
        ))
    })();
    // Java: try { parseInt x4 } catch (Exception) { throw new ErrorSyntax("Missing trace attributes."); }
    let (mintrace, maxtrace, tracelength, looplength) =
        trace.ok_or_else(|| syntax_err("Missing trace attributes."))?;

    let header = RawHeader {
        command: first.get_attribute("command").to_string(),
        filename: first.get_attribute("filename").to_string(),
        bitwidth,
        maxseq,
        mintrace,
        maxtrace,
        tracelength,
        looplength,
        is_meta: yes(first, "metamodel"),
    };

    let mut atoms = BTreeSet::new();
    let mut strings = BTreeSet::new();
    // Java: atoms of every <sig> of every <instance> (the "get all atoms of the universe" loop).
    for inst in &instances {
        for sig in inst.children_of("sig") {
            let is_string = sig.get_attribute("label") == "String" && yes(sig, "builtin");
            for atom in sig.children_of("atom") {
                let label = atom.get_attribute("label").to_string();
                if is_string {
                    strings.insert(label.clone());
                }
                atoms.insert(label);
            }
        }
    }
    // Java: integer atoms of the bitwidth, for 1 <= bitwidth <= 30 (min..=max of a two's complement range).
    if (1..=30).contains(&bitwidth) {
        let max = (1i64 << (bitwidth - 1)) - 1;
        let min = -(1i64 << (bitwidth - 1));
        for i in min..=max {
            atoms.insert(i.to_string());
        }
    }

    let mut states = Vec::with_capacity(instances.len());
    for inst in &instances {
        states.push(parse_state(inst)?);
    }
    Ok(RawSolution {
        header,
        states,
        atoms,
        strings,
    })
}

fn yes(node: &XmlNode, attr: &str) -> bool {
    node.get_attribute(attr) == "yes"
}

/// One `<instance>`: Java builds `nmap` (ID -> node, IOException on a repeated ID), then parses
/// sigs, fields and skolems with the same checks.
fn parse_state(inst: &XmlNode) -> Result<RawState, SolutionError> {
    let mut nmap: HashMap<String, &XmlNode> = HashMap::new();
    for x in inst.children() {
        let id = x.get_attribute("ID");
        if !id.is_empty() && (x.is("field") || x.is("skolem") || x.is("sig")) {
            if nmap.insert(id.to_string(), x).is_some() {
                return Err(io_err(format!("ID {id} is repeated.")));
            }
        }
    }

    // Java: parseSig for every sig node (validation: unknown ids, builtins, cycles, subset parents).
    for x in inst.children_of("sig") {
        validate_sig(&nmap, x.get_attribute("ID"), 0)?;
    }

    let mut state = RawState::default();
    for x in inst.children_of("sig") {
        state.sigs.push(raw_sig(x));
    }

    // Java: for each field node (document order), parseField.
    for x in inst.children_of("field") {
        state.fields.push(parse_field(&nmap, x)?);
    }
    // Java: for each skolem node, parseSkolem.
    for x in inst.children_of("skolem") {
        state.skolems.push(parse_skolem(&nmap, x)?);
    }
    Ok(state)
}

fn raw_sig(node: &XmlNode) -> RawSig {
    RawSig {
        id: node.get_attribute("ID").to_string(),
        label: node.get_attribute("label").to_string(),
        builtin: yes(node, "builtin"),
        is_abstract: yes(node, "abstract"),
        is_one: yes(node, "one"),
        is_lone: yes(node, "lone"),
        is_some: yes(node, "some"),
        is_private: yes(node, "private"),
        is_meta: yes(node, "meta"),
        is_enum: yes(node, "enum"),
        is_exact: yes(node, "exact"),
        is_var: yes(node, "var"),
        parent_id: node.get_attribute("parentID").to_string(),
        parents: node
            .children_of("type")
            .map(|t| t.get_attribute("ID").to_string())
            .collect(),
        atoms: node
            .children_of("atom")
            .map(|a| a.get_attribute("label").to_string())
            .collect(),
    }
}

/// Java `A4SolutionReader.parseSig` validation (the object creation is left out).
fn validate_sig(
    nmap: &HashMap<String, &XmlNode>,
    id: &str,
    depth: usize,
) -> Result<(), SolutionError> {
    let node = *nmap
        .get(id)
        .ok_or_else(|| io_err(format!("Unknown SigID {id} encountered.")))?;
    if !node.is("sig") {
        return Err(io_err(format!("ID {id} is not a sig.")));
    }
    let label = node.get_attribute("label");
    if yes(node, "builtin") {
        return match label {
            "univ" | "Int" | "seq/Int" | "String" => Ok(()),
            _ => Err(io_err(format!("Unknown builtin sig: {label} (id={id})"))),
        };
    }
    if depth > nmap.len() {
        return Err(io_err(format!(
            "Sig {label} (id={id}) is in a cyclic inheritance relationship."
        )));
    }
    let subset_parents: Vec<&XmlNode> = node.children_of("type").collect();
    if !subset_parents.is_empty() {
        for p in subset_parents {
            validate_sig(nmap, p.get_attribute("ID"), depth + 1)?;
        }
    } else {
        let parent_id = node.get_attribute("parentID");
        validate_sig(nmap, parent_id, depth + 1)?;
        let parent = *nmap
            .get(parent_id)
            .ok_or_else(|| io_err(format!("Unknown SigID {parent_id} encountered.")))?;
        if parent.children_of("type").next().is_some() {
            return Err(io_err(format!(
                "Parent of sig {label} (id={id}) must not be a subset sig."
            )));
        }
    }
    Ok(())
}

/// Java `A4SolutionReader.parseType` for one `<types>` node: its `<type>` children, each validated as a sig.
/// Returns the product (sig ids in order).
fn parse_types(
    nmap: &HashMap<String, &XmlNode>,
    types: &XmlNode,
) -> Result<Vec<String>, SolutionError> {
    let mut product = Vec::new();
    for t in types.children_of("type") {
        let id = t.get_attribute("ID");
        validate_sig(nmap, id, 0)?;
        product.push(id.to_string());
    }
    if product.is_empty() {
        return Err(io_err("<type ID=../> expected".to_string()));
    }
    Ok(product)
}

/// Java `A4SolutionReader.parseTuple` + `parseTuples`.
fn parse_tuples(node: &XmlNode, arity: usize) -> Result<Vec<Vec<String>>, SolutionError> {
    const EXPECT: &str = "Expecting: <tuple> <atom label=\"..\"/> .. </tuple>";
    let mut out = Vec::new();
    for tuple in node.children_of("tuple") {
        let atoms: Vec<String> = tuple
            .children_of("atom")
            .map(|a| a.get_attribute("label").to_string())
            .collect();
        if atoms.is_empty() {
            return Err(fatal_err(EXPECT.to_string()));
        }
        if atoms.len() != arity {
            return Err(fatal_err(format!(
                "Expecting: tuple of arity {arity} but got tuple of arity {}",
                atoms.len()
            )));
        }
        out.push(atoms);
    }
    Ok(out)
}

fn parse_field(
    nmap: &HashMap<String, &XmlNode>,
    node: &XmlNode,
) -> Result<RawRelation, SolutionError> {
    let id = node.get_attribute("ID");
    let label = node.get_attribute("label");
    let mut types: Vec<Vec<String>> = Vec::new();
    for sub in node.children_of("types") {
        types.push(parse_types(nmap, sub)?);
    }
    // Java: if (type == null || (arity = type.type().arity()) < 2) throw "Field X is maltyped."
    let arity = types.first().map_or(0, Vec::len);
    if types.is_empty() || arity < 2 {
        return Err(io_err(format!("Field {label} is maltyped.")));
    }
    let parent_id = node.get_attribute("parentID");
    // Java: id2sig.get(parentID) == null -> "ID x is not a sig."
    match nmap.get(parent_id) {
        Some(p) if p.is("sig") => {}
        _ => return Err(io_err(format!("ID {parent_id} is not a sig."))),
    }
    Ok(RawRelation {
        id: id.to_string(),
        label: label.to_string(),
        is_private: yes(node, "private"),
        is_meta: yes(node, "meta"),
        is_var: yes(node, "var"),
        parent_id: Some(parent_id.to_string()),
        types,
        arity,
        tuples: parse_tuples(node, arity)?,
    })
}

fn parse_skolem(
    nmap: &HashMap<String, &XmlNode>,
    node: &XmlNode,
) -> Result<RawRelation, SolutionError> {
    let id = node.get_attribute("ID");
    let label = node.get_attribute("label");
    let mut types: Vec<Vec<String>> = Vec::new();
    for sub in node.children_of("types") {
        types.push(parse_types(nmap, sub)?);
    }
    // Java: if (type == null || (arity = type.type().arity()) < 1) throw "Skolem X is maltyped."
    let arity = types.first().map_or(0, Vec::len);
    if types.is_empty() || arity < 1 {
        return Err(io_err(format!("Skolem {label} is maltyped.")));
    }
    Ok(RawRelation {
        id: id.to_string(),
        label: label.to_string(),
        is_private: yes(node, "private"),
        is_meta: false,
        is_var: false,
        parent_id: None,
        types,
        arity,
        tuples: parse_tuples(node, arity)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<alloy builddate="x"><instance bitwidth="4" maxseq="3" mintrace="-1" maxtrace="-1" command="Run show for 3" filename="f.als" tracelength="1" looplength="1">
<sig label="seq/Int" ID="0" parentID="1" builtin="yes"></sig>
<sig label="Int" ID="1" parentID="2" builtin="yes"></sig>
<sig label="String" ID="3" parentID="2" builtin="yes"></sig>
<sig label="this/Alias" ID="4" parentID="5"><atom label="Alias$0"/></sig>
<sig label="this/Name" ID="5" parentID="2" abstract="yes"></sig>
<field label="address" ID="7" parentID="5"><tuple> <atom label="Alias$0"/> <atom label="Addr$1"/> </tuple>
<types> <type ID="5"/> <type ID="8"/> </types></field>
<sig label="this/Addr" ID="8" parentID="2"><atom label="Addr$1"/></sig>
<sig label="univ" ID="2" builtin="yes"></sig>
</instance></alloy>"#;

    fn parse(s: &str) -> Result<RawSolution, SolutionError> {
        read_solution(&XmlNode::parse(s).expect("xml"))
    }

    #[test]
    fn reads_sample_state() {
        let sol = parse(SAMPLE).expect("read");
        assert_eq!(sol.header.command, "Run show for 3");
        assert_eq!(sol.header.bitwidth, 4);
        assert_eq!(sol.states.len(), 1);
        let st = &sol.states[0];
        assert_eq!(st.sigs.len(), 7);
        assert_eq!(st.sigs[3].atoms, vec!["Alias$0".to_string()]);
        assert!(st.sigs[4].is_abstract);
        assert_eq!(st.fields.len(), 1);
        assert_eq!(st.fields[0].arity, 2);
        assert_eq!(st.fields[0].parent_id.as_deref(), Some("5"));
        assert_eq!(
            st.fields[0].types,
            vec![vec!["5".to_string(), "8".to_string()]]
        );
        assert_eq!(st.fields[0].tuples.len(), 1);
        // bitwidth 4 gives the ints -8..=7 as atoms
        assert!(
            sol.atoms.contains("-8") && sol.atoms.contains("7") && sol.atoms.contains("Addr$1")
        );
        assert!(!sol.atoms.contains("8"));
    }

    #[test]
    fn rejects_bad_roots_and_attributes() {
        assert_eq!(parse("<foo/>").unwrap_err().kind, "ErrorSyntax");
        assert_eq!(
            parse("<alloy/>").unwrap_err().msg,
            "The XML file must contain an <instance> element."
        );
        let no_trace = SAMPLE.replace("tracelength=\"1\" ", "");
        assert_eq!(
            parse(&no_trace).unwrap_err().msg,
            "Missing trace attributes."
        );
    }

    #[test]
    fn rejects_unknown_sig_and_arity_mismatch() {
        let bad_parent = SAMPLE.replace("ID=\"4\" parentID=\"5\"", "ID=\"4\" parentID=\"99\"");
        assert_eq!(
            parse(&bad_parent).unwrap_err().msg,
            "Unknown SigID 99 encountered."
        );
        let bad_tuple = SAMPLE.replace(
            "<atom label=\"Alias$0\"/> <atom label=\"Addr$1\"/>",
            "<atom label=\"Alias$0\"/>",
        );
        let e = parse(&bad_tuple).unwrap_err();
        assert_eq!(e.kind, "ErrorFatal");
        assert_eq!(
            e.msg,
            "Expecting: tuple of arity 2 but got tuple of arity 1"
        );
    }
}
