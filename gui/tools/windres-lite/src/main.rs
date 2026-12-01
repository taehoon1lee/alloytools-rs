//! windres-lite — a std-only subset of GNU `windres` (`windres -O coff`).
//!
//! Tauri's build script (`tauri-build` → `tauri-winres` → `embed-resource`) always compiles a Windows
//! resource script and, on `x86_64-pc-windows-gnu`, looks for `windres` on PATH. This machine has no
//! C toolchain, so this tool compiles exactly the subset those crates generate:
//!
//! - `#pragma code_page(65001)` (UTF-8 is the only code page), `//` and `/* */` comments,
//!   `LANGUAGE lang, sublang`
//! - `<id> VERSIONINFO` with the fixed-info statements and `BLOCK` / `VALUE` bodies (`{ }` or `BEGIN END`)
//! - `<id> ICON "file.ico"` (→ RT_ICON images + RT_GROUP_ICON)
//! - `<id> <type> { "raw" "strings" }` and `<id> <type> "file"` for numeric/`RT_MANIFEST`/`RCDATA`/named types
//!
//! Output: one COFF object with a `.rsrc` section (resource directory + data, ADDR32NB relocations), which
//! GNU ld and lld both merge into the image's resource directory. Anything outside the subset is an error.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const RT_ICON: u16 = 3;
const RT_RCDATA: u16 = 10;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSION: u16 = 16;
const RT_MANIFEST: u16 = 24;
const DEFAULT_LANG: u16 = 0x0409; // LANG_ENGLISH, SUBLANG_ENGLISH_US (rc.exe / windres default)

// ------------------------------------------------------------------------------------------ args

struct Args {
    input: PathBuf,
    output: PathBuf,
    include: Vec<PathBuf>,
}

fn parse_args(argv: &[String]) -> Result<Option<Args>, String> {
    let (mut input, mut output, mut include) = (None, None, Vec::new());
    let mut i = 0;
    while i < argv.len() {
        let a = &argv[i];
        let (key, inline) = match a.split_once('=') {
            Some((k, v)) if k.starts_with("--") => (k, Some(v.to_string())),
            _ => (a.as_str(), None),
        };
        let mut value = || -> Result<String, String> {
            if let Some(v) = inline.clone() {
                return Ok(v);
            }
            i += 1;
            argv.get(i).cloned().ok_or_else(|| format!("missing value for {key}"))
        };
        match key {
            "-V" | "--version" => {
                println!("windres-lite 0.1.0 (std-only subset of GNU windres for Tauri on windows-gnu)");
                return Ok(None);
            }
            "-h" | "--help" | "/?" => {
                println!("usage: windres --input F.rc --output F.o [--include-dir D] [--output-format=coff] [--target pe-x86-64] [-c 65001]");
                return Ok(None);
            }
            "-i" | "--input" => input = Some(PathBuf::from(value()?)),
            "-o" | "--output" => output = Some(PathBuf::from(value()?)),
            "-I" | "--include-dir" => include.push(PathBuf::from(value()?)),
            "-O" | "--output-format" => {
                let f = value()?;
                if f != "coff" {
                    return Err(format!("unsupported output format {f} (only coff)"));
                }
            }
            "-F" | "--target" => {
                let t = value()?;
                if t != "pe-x86-64" {
                    return Err(format!("unsupported target {t} (only pe-x86-64)"));
                }
            }
            "-c" | "--codepage" => {
                let c = value()?;
                if c != "65001" {
                    return Err(format!("unsupported code page {c} (only 65001)"));
                }
            }
            // no preprocessor: macro definitions cannot change the supported subset
            "-D" | "--define" | "-U" | "--undefine" => {
                value()?;
            }
            "--no-preprocess" => {}
            _ if !key.starts_with('-') && input.is_none() => input = Some(PathBuf::from(a)),
            _ if !key.starts_with('-') && output.is_none() => output = Some(PathBuf::from(a)),
            _ => return Err(format!("unsupported argument {a}")),
        }
        i += 1;
    }
    match (input, output) {
        (Some(input), Some(output)) => Ok(Some(Args { input, output, include })),
        _ => Err("need --input and --output".into()),
    }
}

// ------------------------------------------------------------------------------------------ lexer

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Word(String),
    /// value, `L` suffix (32-bit in raw data)
    Num(u32, bool),
    Str(String),
    Open,
    Close,
    Comma,
}

fn lex(src: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    let mut line_start = true;
    while i < c.len() {
        let ch = c[i];
        if ch == '\n' {
            line_start = true;
            i += 1;
            continue;
        }
        if ch.is_whitespace() || ch == '\u{feff}' {
            i += 1;
            continue;
        }
        if ch == '/' && c.get(i + 1) == Some(&'/') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '/' && c.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < c.len() && !(c[i] == '*' && c[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        }
        if ch == '#' && line_start {
            let start = i;
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            let line: String = c[start..i].iter().collect::<String>().split_whitespace().collect();
            if line != "#pragmacode_page(65001)" {
                return Err(format!("unsupported preprocessor line: {}", c[start..i].iter().collect::<String>().trim()));
            }
            continue;
        }
        line_start = false;
        match ch {
            '{' => {
                out.push(Tok::Open);
                i += 1;
            }
            '}' => {
                out.push(Tok::Close);
                i += 1;
            }
            ',' => {
                out.push(Tok::Comma);
                i += 1;
            }
            '"' => {
                let (s, next) = lex_string(&c, i + 1)?;
                out.push(Tok::Str(s));
                i = next;
            }
            'L' if c.get(i + 1) == Some(&'"') => {
                let (s, next) = lex_string(&c, i + 2)?;
                out.push(Tok::Str(s));
                i = next;
            }
            _ if ch.is_ascii_digit() => {
                let start = i;
                while i < c.len() && c[i].is_ascii_alphanumeric() {
                    i += 1;
                }
                let t: String = c[start..i].iter().collect();
                out.push(Tok::Num(parse_num(&t)?, t.ends_with(['L', 'l'])));
            }
            _ if ch.is_alphanumeric() || ch == '_' => {
                let start = i;
                while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                    i += 1;
                }
                let w: String = c[start..i].iter().collect();
                match w.to_ascii_uppercase().as_str() {
                    "BEGIN" => out.push(Tok::Open),
                    "END" => out.push(Tok::Close),
                    _ => out.push(Tok::Word(w)),
                }
            }
            _ => return Err(format!("unexpected character {ch:?}")),
        }
    }
    Ok(out)
}

/// String literal body starting after the opening quote; `""` is a quote, backslash escapes as in rc.
fn lex_string(c: &[char], mut i: usize) -> Result<(String, usize), String> {
    let mut s = String::new();
    loop {
        let ch = *c.get(i).ok_or("unterminated string")?;
        match ch {
            '"' if c.get(i + 1) == Some(&'"') => {
                s.push('"');
                i += 2;
            }
            '"' => return Ok((s, i + 1)),
            '\\' => {
                let e = *c.get(i + 1).ok_or("unterminated string")?;
                s.push(match e {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    '0' => '\0',
                    'a' => '\u{7}',
                    '\\' => '\\',
                    '"' => '"',
                    other => return Err(format!("unsupported escape \\{other}")),
                });
                i += 2;
            }
            _ => {
                s.push(ch);
                i += 1;
            }
        }
    }
}

fn parse_num(t: &str) -> Result<u32, String> {
    let t = t.trim_end_matches(['L', 'l', 'U', 'u']);
    let r = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        u32::from_str_radix(h, 16)
    } else {
        t.parse::<u32>()
    };
    r.map_err(|_| format!("bad number {t}"))
}

// ------------------------------------------------------------------------------------------ model

/// Resource type/name: named entries sort before numeric ones (derive order = PE directory order).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Id {
    Name(Vec<u16>),
    Ord(u16),
}

impl Id {
    fn name(s: &str) -> Id {
        Id::Name(s.to_uppercase().encode_utf16().collect())
    }
}

#[derive(Debug)]
struct Res {
    ty: Id,
    name: Id,
    lang: u16,
    data: Vec<u8>,
}

struct Parser<'a> {
    toks: Vec<Tok>,
    pos: usize,
    base: &'a Path,
    include: &'a [PathBuf],
    lang: u16,
    next_icon: u16,
    out: Vec<Res>,
}

impl Parser<'_> {
    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        self.pos += 1;
        t
    }
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }
    fn expect(&mut self, want: &Tok) -> Result<(), String> {
        match self.next() {
            Some(ref t) if t == want => Ok(()),
            other => Err(format!("expected {want:?}, found {other:?}")),
        }
    }
    fn num(&mut self) -> Result<u32, String> {
        match self.next() {
            Some(Tok::Num(n, _)) => Ok(n),
            other => Err(format!("expected a number, found {other:?}")),
        }
    }
    fn string(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Tok::Str(s)) => Ok(s),
            other => Err(format!("expected a string, found {other:?}")),
        }
    }

    fn resolve(&self, file: &str) -> Result<PathBuf, String> {
        let p = Path::new(file);
        if p.is_absolute() {
            return Ok(p.to_path_buf());
        }
        for dir in std::iter::once(self.base).chain(self.include.iter().map(PathBuf::as_path)) {
            let q = dir.join(p);
            if q.exists() {
                return Ok(q);
            }
        }
        Ok(p.to_path_buf())
    }

    fn read(&self, file: &str) -> Result<Vec<u8>, String> {
        let p = self.resolve(file)?;
        std::fs::read(&p).map_err(|e| format!("cannot read {}: {e}", p.display()))
    }

    fn push(&mut self, ty: Id, name: Id, data: Vec<u8>) {
        let lang = self.lang;
        self.out.push(Res { ty, name, lang, data });
    }

    fn run(mut self) -> Result<Vec<Res>, String> {
        while let Some(t) = self.next() {
            if let Tok::Word(w) = &t {
                if w.eq_ignore_ascii_case("LANGUAGE") {
                    let primary = self.num()?;
                    self.expect(&Tok::Comma)?;
                    let sub = self.num()?;
                    self.lang = ((sub << 10) | primary) as u16;
                    continue;
                }
            }
            let name = match t {
                Tok::Num(n, _) => Id::Ord(u16::try_from(n).map_err(|_| format!("resource id {n} too large"))?),
                Tok::Word(w) => Id::name(&w),
                Tok::Str(s) => Id::name(&s),
                other => return Err(format!("expected a resource name, found {other:?}")),
            };
            let ty = self.next().ok_or("missing resource type")?;
            match ty {
                Tok::Word(w) if w.eq_ignore_ascii_case("VERSIONINFO") => {
                    let data = self.versioninfo()?;
                    self.push(Id::Ord(RT_VERSION), name, data);
                }
                Tok::Word(w) if w.eq_ignore_ascii_case("ICON") => {
                    self.skip_memory_flags();
                    let file = self.string()?;
                    let ico = self.read(&file)?;
                    self.icon(name, &ico)?;
                }
                Tok::Word(w) if w.eq_ignore_ascii_case("RT_MANIFEST") => self.user(Id::Ord(RT_MANIFEST), name)?,
                Tok::Word(w) if w.eq_ignore_ascii_case("RCDATA") => self.user(Id::Ord(RT_RCDATA), name)?,
                Tok::Num(n, _) => self.user(Id::Ord(u16::try_from(n).map_err(|_| format!("type {n} too large"))?), name)?,
                Tok::Word(w) if is_unsupported_keyword(&w.to_ascii_uppercase()) => {
                    return Err(format!("unsupported resource statement {w}"))
                }
                Tok::Word(w) => self.user(Id::name(&w), name)?,
                other => return Err(format!("expected a resource type, found {other:?}")),
            }
        }
        Ok(self.out)
    }

    fn skip_memory_flags(&mut self) {
        while let Some(Tok::Word(w)) = self.peek() {
            match w.to_ascii_uppercase().as_str() {
                "DISCARDABLE" | "PRELOAD" | "LOADONCALL" | "MOVEABLE" | "FIXED" | "PURE" | "IMPURE" | "SHARED"
                | "NONSHARED" => self.pos += 1,
                _ => break,
            }
        }
    }

    /// User-defined resource: `"file"` or a raw-data block of narrow strings / numbers.
    fn user(&mut self, ty: Id, name: Id) -> Result<(), String> {
        self.skip_memory_flags();
        match self.next() {
            Some(Tok::Str(file)) => {
                let data = self.read(&file)?;
                self.push(ty, name, data);
            }
            Some(Tok::Open) => {
                let mut data = Vec::new();
                loop {
                    match self.next() {
                        Some(Tok::Close) => break,
                        Some(Tok::Comma) => {}
                        // raw-data strings are not NUL-terminated (rc.exe semantics)
                        Some(Tok::Str(s)) => data.extend_from_slice(s.as_bytes()),
                        Some(Tok::Num(n, true)) => data.extend_from_slice(&n.to_le_bytes()),
                        Some(Tok::Num(n, false)) => data.extend_from_slice(&(n as u16).to_le_bytes()),
                        other => return Err(format!("unexpected {other:?} in raw data block")),
                    }
                }
                self.push(ty, name, data);
            }
            other => return Err(format!("expected a file name or a raw data block, found {other:?}")),
        }
        Ok(())
    }

    fn icon(&mut self, name: Id, ico: &[u8]) -> Result<(), String> {
        let rd16 = |o: usize| -> Result<u16, String> {
            ico.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or("truncated .ico".to_string())
        };
        let rd32 = |o: usize| -> Result<u32, String> {
            ico.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or("truncated .ico".to_string())
        };
        if rd16(0)? != 0 || rd16(2)? != 1 {
            return Err("not an .ico file".into());
        }
        let count = rd16(4)? as usize;
        let mut group = Vec::with_capacity(6 + 14 * count);
        group.extend_from_slice(&[0, 0, 1, 0]);
        group.extend_from_slice(&(count as u16).to_le_bytes());
        for k in 0..count {
            let e = 6 + 16 * k;
            let entry = ico.get(e..e + 16).ok_or("truncated .ico directory")?;
            let size = rd32(e + 8)? as usize;
            let offset = rd32(e + 12)? as usize;
            let image = ico.get(offset..offset + size).ok_or("icon image outside the file")?.to_vec();
            let id = self.next_icon;
            self.next_icon += 1;
            self.push(Id::Ord(RT_ICON), Id::Ord(id), image);
            group.extend_from_slice(&entry[0..12]); // width, height, colors, reserved, planes, bitcount, bytes
            group.extend_from_slice(&id.to_le_bytes());
        }
        self.push(Id::Ord(RT_GROUP_ICON), name, group);
        Ok(())
    }

    fn versioninfo(&mut self) -> Result<Vec<u8>, String> {
        // VS_FIXEDFILEINFO fields
        let (mut fv, mut pv) = ([0u32; 4], [0u32; 4]);
        let (mut mask, mut flags, mut os, mut ftype, mut subtype) = (0u32, 0u32, 0u32, 0u32, 0u32);
        loop {
            match self.next() {
                Some(Tok::Open) => break,
                Some(Tok::Word(w)) => match w.to_ascii_uppercase().as_str() {
                    "FILEVERSION" => fv = self.quad()?,
                    "PRODUCTVERSION" => pv = self.quad()?,
                    "FILEFLAGSMASK" => mask = self.num()?,
                    "FILEFLAGS" => flags = self.num()?,
                    "FILEOS" => os = self.num()?,
                    "FILETYPE" => ftype = self.num()?,
                    "FILESUBTYPE" => subtype = self.num()?,
                    other => return Err(format!("unsupported VERSIONINFO statement {other}")),
                },
                other => return Err(format!("unexpected {other:?} in VERSIONINFO header")),
            }
        }
        let mut fixed = Vec::with_capacity(52);
        for v in [
            0xFEEF_04BD,
            0x0001_0000,
            (fv[0] << 16) | fv[1],
            (fv[2] << 16) | fv[3],
            (pv[0] << 16) | pv[1],
            (pv[2] << 16) | pv[3],
            mask,
            flags,
            os,
            ftype,
            subtype,
            0,
            0,
        ] {
            fixed.extend_from_slice(&v.to_le_bytes());
        }
        let children = self.version_items()?;
        Ok(vnode("VS_VERSION_INFO", VValue::Binary(fixed), &children))
    }

    fn quad(&mut self) -> Result<[u32; 4], String> {
        let mut q = [0u32; 4];
        q[0] = self.num()? & 0xFFFF;
        for slot in q.iter_mut().skip(1) {
            if self.peek() != Some(&Tok::Comma) {
                break;
            }
            self.pos += 1;
            *slot = self.num()? & 0xFFFF;
        }
        Ok(q)
    }

    /// Items of a `{ ... }` version block (the opening brace is already consumed).
    fn version_items(&mut self) -> Result<Vec<Vec<u8>>, String> {
        let mut items = Vec::new();
        loop {
            match self.next() {
                Some(Tok::Close) => return Ok(items),
                Some(Tok::Word(w)) if w.eq_ignore_ascii_case("BLOCK") => {
                    let key = self.string()?;
                    self.expect(&Tok::Open)?;
                    let children = self.version_items()?;
                    items.push(vnode(&key, VValue::Block, &children));
                }
                Some(Tok::Word(w)) if w.eq_ignore_ascii_case("VALUE") => {
                    let key = self.string()?;
                    let (mut text, mut words, mut is_text) = (String::new(), Vec::new(), None);
                    while self.peek() == Some(&Tok::Comma) {
                        self.pos += 1;
                        match self.next() {
                            Some(Tok::Str(s)) if is_text != Some(false) => {
                                is_text = Some(true);
                                text.push_str(&s);
                            }
                            Some(Tok::Num(n, _)) if is_text != Some(true) => {
                                is_text = Some(false);
                                words.extend_from_slice(&(n as u16).to_le_bytes());
                            }
                            other => return Err(format!("unsupported VALUE item {other:?}")),
                        }
                    }
                    let v = if is_text == Some(false) { VValue::Binary(words) } else { VValue::Text(text) };
                    items.push(vnode(&key, v, &[]));
                }
                other => return Err(format!("unexpected {other:?} in a version block")),
            }
        }
    }
}

fn is_unsupported_keyword(w: &str) -> bool {
    matches!(
        w,
        "DIALOG" | "DIALOGEX" | "MENU" | "MENUEX" | "STRINGTABLE" | "ACCELERATORS" | "BITMAP" | "CURSOR" | "FONT"
            | "HTML" | "MESSAGETABLE" | "TOOLBAR" | "DLGINIT"
    )
}

enum VValue {
    Block,
    Text(String),
    Binary(Vec<u8>),
}

fn pad4(b: &mut Vec<u8>) {
    while b.len() % 4 != 0 {
        b.push(0);
    }
}

/// One VS_VERSIONINFO-style node: wLength, wValueLength, wType, key, padding, value, padded children.
fn vnode(key: &str, value: VValue, children: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0u8; 6];
    for u in key.encode_utf16().chain(std::iter::once(0)) {
        b.extend_from_slice(&u.to_le_bytes());
    }
    pad4(&mut b);
    let (value_len, wtype) = match value {
        VValue::Block => (0u16, 1u16),
        VValue::Text(t) => {
            let units: Vec<u16> = t.encode_utf16().chain(std::iter::once(0)).collect();
            for u in &units {
                b.extend_from_slice(&u.to_le_bytes());
            }
            (units.len() as u16, 1)
        }
        VValue::Binary(bytes) => {
            b.extend_from_slice(&bytes);
            (bytes.len() as u16, 0)
        }
    };
    for c in children {
        pad4(&mut b);
        b.extend_from_slice(c);
    }
    let total = b.len() as u16;
    b[0..2].copy_from_slice(&total.to_le_bytes());
    b[2..4].copy_from_slice(&value_len.to_le_bytes());
    b[4..6].copy_from_slice(&wtype.to_le_bytes());
    b
}

// ------------------------------------------------------------------------------------------ COFF

fn align(n: usize, a: usize) -> usize {
    n.div_ceil(a) * a
}

/// The `.rsrc` section body and the offsets of the data-entry RVA fields that need ADDR32NB relocations.
fn rsrc_section(res: &[Res]) -> Result<(Vec<u8>, Vec<u32>), String> {
    let mut tree: BTreeMap<&Id, BTreeMap<&Id, BTreeMap<u16, usize>>> = BTreeMap::new();
    for (i, r) in res.iter().enumerate() {
        if tree.entry(&r.ty).or_default().entry(&r.name).or_default().insert(r.lang, i).is_some() {
            return Err(format!("duplicate resource {:?}/{:?} lang {:#x}", r.ty, r.name, r.lang));
        }
    }
    // pass 1: offsets
    let mut off = 16 + 8 * tree.len();
    let mut type_dirs = Vec::new();
    for names in tree.values() {
        type_dirs.push(off);
        off += 16 + 8 * names.len();
    }
    let mut name_dirs = Vec::new();
    for names in tree.values() {
        for langs in names.values() {
            name_dirs.push(off);
            off += 16 + 8 * langs.len();
        }
    }
    let leaves: Vec<usize> = tree.values().flat_map(|n| n.values().flat_map(|l| l.values().copied())).collect();
    let entries_at = off;
    off += 16 * leaves.len();
    let mut strings: BTreeMap<&Id, usize> = BTreeMap::new();
    for (ty, names) in &tree {
        for id in std::iter::once(*ty).chain(names.keys().copied()) {
            if let Id::Name(s) = id {
                if !strings.contains_key(id) {
                    strings.insert(id, off);
                    off += 2 + 2 * s.len();
                }
            }
        }
    }
    let mut data_at = Vec::with_capacity(leaves.len());
    for &i in &leaves {
        off = align(off, 8);
        data_at.push(off);
        off += res[i].data.len();
    }
    let total = align(off, 8);

    // pass 2: write
    let mut b = vec![0u8; total];
    let put16 = |b: &mut Vec<u8>, at: usize, v: u16| b[at..at + 2].copy_from_slice(&v.to_le_bytes());
    let put32 = |b: &mut Vec<u8>, at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    let id_field = |id: &Id| -> u32 {
        match id {
            Id::Name(_) => 0x8000_0000 | strings[id] as u32,
            Id::Ord(n) => *n as u32,
        }
    };
    let dir_header = |b: &mut Vec<u8>, at: usize, ids: &mut dyn Iterator<Item = &Id>| {
        let (mut named, mut numbered) = (0u16, 0u16);
        for id in ids {
            match id {
                Id::Name(_) => named += 1,
                Id::Ord(_) => numbered += 1,
            }
        }
        put16(b, at + 12, named);
        put16(b, at + 14, numbered);
    };
    dir_header(&mut b, 0, &mut tree.keys().copied());
    let (mut ni, mut li) = (0usize, 0usize);
    for (ti, (ty, names)) in tree.iter().enumerate() {
        put32(&mut b, 16 + 8 * ti, id_field(ty));
        put32(&mut b, 16 + 8 * ti + 4, 0x8000_0000 | type_dirs[ti] as u32);
        dir_header(&mut b, type_dirs[ti], &mut names.keys().copied());
        for (k, (name, langs)) in names.iter().enumerate() {
            let at = type_dirs[ti] + 16 + 8 * k;
            put32(&mut b, at, id_field(name));
            put32(&mut b, at + 4, 0x8000_0000 | name_dirs[ni] as u32);
            put16(&mut b, name_dirs[ni] + 14, langs.len() as u16);
            for (j, lang) in langs.keys().enumerate() {
                let at = name_dirs[ni] + 16 + 8 * j;
                put32(&mut b, at, *lang as u32);
                put32(&mut b, at + 4, (entries_at + 16 * li) as u32);
                li += 1;
            }
            ni += 1;
        }
    }
    let mut relocs = Vec::with_capacity(leaves.len());
    for (k, &i) in leaves.iter().enumerate() {
        let e = entries_at + 16 * k;
        put32(&mut b, e, data_at[k] as u32); // addend; the relocation adds the section RVA
        put32(&mut b, e + 4, res[i].data.len() as u32);
        relocs.push(e as u32);
        b[data_at[k]..data_at[k] + res[i].data.len()].copy_from_slice(&res[i].data);
    }
    for (id, &at) in &strings {
        if let Id::Name(s) = id {
            put16(&mut b, at, s.len() as u16);
            for (k, u) in s.iter().enumerate() {
                put16(&mut b, at + 2 + 2 * k, *u);
            }
        }
    }
    Ok((b, relocs))
}

fn coff_object(section: &[u8], relocs: &[u32]) -> Vec<u8> {
    const IMAGE_FILE_MACHINE_AMD64: u16 = 0x8664;
    const IMAGE_REL_AMD64_ADDR32NB: u16 = 3;
    let raw_at = 20 + 40;
    let reloc_at = raw_at + section.len();
    let sym_at = reloc_at + 10 * relocs.len();
    let mut o = Vec::with_capacity(sym_at + 2 * 18 + 4);
    // file header
    o.extend_from_slice(&IMAGE_FILE_MACHINE_AMD64.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes()); // sections
    o.extend_from_slice(&0u32.to_le_bytes()); // timestamp (reproducible)
    o.extend_from_slice(&(sym_at as u32).to_le_bytes());
    o.extend_from_slice(&2u32.to_le_bytes()); // symbol records (section symbol + aux)
    o.extend_from_slice(&0u16.to_le_bytes()); // optional header
    o.extend_from_slice(&0u16.to_le_bytes()); // characteristics
    // section header
    o.extend_from_slice(b".rsrc\0\0\0");
    o.extend_from_slice(&0u32.to_le_bytes()); // virtual size
    o.extend_from_slice(&0u32.to_le_bytes()); // virtual address
    o.extend_from_slice(&(section.len() as u32).to_le_bytes());
    o.extend_from_slice(&(raw_at as u32).to_le_bytes());
    o.extend_from_slice(&(reloc_at as u32).to_le_bytes());
    o.extend_from_slice(&0u32.to_le_bytes()); // line numbers
    o.extend_from_slice(&(relocs.len() as u16).to_le_bytes());
    o.extend_from_slice(&0u16.to_le_bytes());
    o.extend_from_slice(&0x4000_0040u32.to_le_bytes()); // INITIALIZED_DATA | MEM_READ
    o.extend_from_slice(section);
    for r in relocs {
        o.extend_from_slice(&r.to_le_bytes());
        o.extend_from_slice(&0u32.to_le_bytes()); // symbol 0 = the section symbol
        o.extend_from_slice(&IMAGE_REL_AMD64_ADDR32NB.to_le_bytes());
    }
    // symbol: .rsrc, static, section 1, one aux record (section definition)
    o.extend_from_slice(b".rsrc\0\0\0");
    o.extend_from_slice(&0u32.to_le_bytes());
    o.extend_from_slice(&1i16.to_le_bytes());
    o.extend_from_slice(&0u16.to_le_bytes());
    o.push(3); // IMAGE_SYM_CLASS_STATIC
    o.push(1);
    o.extend_from_slice(&(section.len() as u32).to_le_bytes());
    o.extend_from_slice(&(relocs.len() as u16).to_le_bytes());
    o.extend_from_slice(&[0u8; 12]);
    o.extend_from_slice(&4u32.to_le_bytes()); // empty string table
    o
}

fn compile(src: &str, base: &Path, include: &[PathBuf]) -> Result<Vec<u8>, String> {
    let parser =
        Parser { toks: lex(src)?, pos: 0, base, include, lang: DEFAULT_LANG, next_icon: 1, out: Vec::new() };
    let res = parser.run()?;
    let (section, relocs) = rsrc_section(&res)?;
    Ok(coff_object(&section, &relocs))
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let args = match parse_args(&argv) {
        Ok(Some(a)) => a,
        Ok(None) => return ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("windres-lite: {e}");
            return ExitCode::from(1);
        }
    };
    let run = || -> Result<(), String> {
        let src = std::fs::read(&args.input).map_err(|e| format!("cannot read {}: {e}", args.input.display()))?;
        let src = String::from_utf8(src).map_err(|_| "the resource script is not UTF-8".to_string())?;
        let base = args.input.parent().unwrap_or(Path::new("."));
        let obj = compile(&src, base, &args.include)?;
        std::fs::write(&args.output, obj).map_err(|e| format!("cannot write {}: {e}", args.output.display()))
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("windres-lite: {}: {e}", args.input.display());
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAURI_RC: &str = r#"#pragma code_page(65001)
1 VERSIONINFO
FILEVERSION 0, 1, 0, 0
PRODUCTVERSION 0, 1, 0, 0
FILEOS 0x40004
FILETYPE 0x1
FILESUBTYPE 0x0
FILEFLAGSMASK 0x3f
FILEFLAGS 0x0
{
BLOCK "StringFileInfo"
{
BLOCK "000004b0"
{
VALUE "CompanyName", "alloytools"
VALUE "ProductVersion", "0.1.0"
}
}
BLOCK "VarFileInfo" {
VALUE "Translation", 0x0, 0x04b0
}
}
32512 ICON "test.ico"
1 24
{
" <assembly xmlns=""urn:schemas-microsoft-com:asm.v1"" manifestVersion=""1.0""> "
" </assembly> "
}
"#;

    fn ico() -> Vec<u8> {
        let img = b"\x89PNG fake image bytes".to_vec();
        let mut f = vec![0, 0, 1, 0, 1, 0];
        f.extend_from_slice(&[32, 32, 0, 0, 1, 0, 32, 0]);
        f.extend_from_slice(&(img.len() as u32).to_le_bytes());
        f.extend_from_slice(&22u32.to_le_bytes());
        f.extend_from_slice(&img);
        f
    }

    fn rd16(b: &[u8], at: usize) -> u16 {
        u16::from_le_bytes([b[at], b[at + 1]])
    }
    fn rd32(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    fn parse(src: &str) -> Vec<Res> {
        let dir = std::env::temp_dir().join(format!("windres-lite-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("test.ico"), ico()).unwrap();
        let p = Parser { toks: lex(src).unwrap(), pos: 0, base: &dir, include: &[], lang: DEFAULT_LANG, next_icon: 1, out: vec![] };
        p.run().unwrap()
    }

    #[test]
    fn strings_unescape_like_rc() {
        assert_eq!(lex(r#""a""b" "C:\\x\\y""#).unwrap(), vec![Tok::Str("a\"b".into()), Tok::Str("C:\\x\\y".into())]);
        assert_eq!(lex("0x3f 12L BEGIN END").unwrap(), vec![Tok::Num(0x3f, false), Tok::Num(12, true), Tok::Open, Tok::Close]);
        assert!(lex("#include <windows.h>").is_err());
    }

    #[test]
    fn tauri_script_resources() {
        let res = parse(TAURI_RC);
        let kinds: Vec<(Id, Id)> = res.iter().map(|r| (r.ty.clone(), r.name.clone())).collect();
        assert_eq!(
            kinds,
            vec![
                (Id::Ord(RT_VERSION), Id::Ord(1)),
                (Id::Ord(RT_ICON), Id::Ord(1)),
                (Id::Ord(RT_GROUP_ICON), Id::Ord(32512)),
                (Id::Ord(RT_MANIFEST), Id::Ord(1)),
            ]
        );
        let manifest = String::from_utf8(res[3].data.clone()).unwrap();
        assert_eq!(manifest, r#" <assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">  </assembly> "#);
        // group icon: header + one 14-byte entry pointing at RT_ICON id 1
        let g = &res[2].data;
        assert_eq!((g.len(), rd16(g, 4), rd16(g, 6 + 12)), (20, 1, 1));
        assert_eq!(rd32(g, 6 + 8) as usize, res[1].data.len());
    }

    #[test]
    fn versioninfo_layout() {
        let v = &parse(TAURI_RC)[0].data;
        assert_eq!(rd16(v, 0) as usize, v.len());
        assert_eq!((rd16(v, 2), rd16(v, 4)), (52, 0));
        let key: Vec<u16> = "VS_VERSION_INFO".encode_utf16().collect();
        assert_eq!((0..key.len()).map(|k| rd16(v, 6 + 2 * k)).collect::<Vec<_>>(), key);
        let fixed = 40; // 6 + 32 bytes of key + 2 bytes padding
        assert_eq!(rd32(v, fixed), 0xFEEF_04BD);
        assert_eq!((rd32(v, fixed + 8), rd32(v, fixed + 12)), (0x0000_0001, 0)); // FILEVERSION 0,1,0,0
        assert_eq!(rd32(v, fixed + 32), 0x40004); // FILEOS
        // first child = StringFileInfo block (wType 1, no value), 4-byte aligned
        let child = fixed + 52;
        assert_eq!((rd16(v, child + 2), rd16(v, child + 4)), (0, 1));
        // the Translation value is two WORDs (binary, wValueLength in bytes)
        let tail = &v[v.len() - 4..];
        assert_eq!(tail, &[0x00, 0x00, 0xb0, 0x04]);
    }

    #[test]
    fn rsrc_directory_and_coff() {
        let res = parse(TAURI_RC);
        let (sec, relocs) = rsrc_section(&res).unwrap();
        assert_eq!(relocs.len(), 4);
        // root: 0 named, 4 numbered types sorted ascending (3, 14, 16, 24)
        assert_eq!((rd16(&sec, 12), rd16(&sec, 14)), (0, 4));
        let types: Vec<u32> = (0..4).map(|k| rd32(&sec, 16 + 8 * k)).collect();
        assert_eq!(types, vec![3, 14, 16, 24]);
        // every data entry points at its bytes
        for (k, r) in relocs.iter().enumerate() {
            let (at, size) = (rd32(&sec, *r as usize) as usize, rd32(&sec, *r as usize + 4) as usize);
            assert_eq!(at % 8, 0, "entry {k}");
            assert!(res.iter().any(|x| x.data == sec[at..at + size]));
        }
        let obj = coff_object(&sec, &relocs);
        assert_eq!(rd16(&obj, 0), 0x8664);
        assert_eq!(&obj[20..28], b".rsrc\0\0\0");
        assert_eq!(rd32(&obj, 20 + 16) as usize, sec.len());
        assert_eq!(rd16(&obj, 20 + 32) as usize, relocs.len());
        assert_eq!(rd32(&obj, obj.len() - 4), 4);
    }

    #[test]
    fn named_ids_sort_first_and_rejects_unknown_statements() {
        let res = parse("FOO RCDATA { \"x\" }\n7 RCDATA { 1, 2 }\n");
        let (sec, _) = rsrc_section(&res).unwrap();
        let type_dir = (rd32(&sec, 16 + 4) & 0x7fff_ffff) as usize;
        assert_eq!((rd16(&sec, type_dir + 12), rd16(&sec, type_dir + 14)), (1, 1));
        assert!(rd32(&sec, type_dir + 16) & 0x8000_0000 != 0); // the named entry comes first
        for bad in ["1 DIALOG { }", "1 dialog { }", "1 StringTable { }"] {
            let p = Parser { toks: lex(bad).unwrap(), pos: 0, base: Path::new("."), include: &[], lang: 0, next_icon: 1, out: vec![] };
            assert!(p.run().is_err(), "{bad}");
        }
        let res = parse("1 RCDATA { 0x12345678L, 7 }");
        assert_eq!(res[0].data, vec![0x78, 0x56, 0x34, 0x12, 7, 0]);
    }
}
