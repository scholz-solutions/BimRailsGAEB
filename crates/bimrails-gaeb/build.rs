//! Generates the business rule metadata from `rules/rules.tsv` and
//! `rules/phases.tsv`. The checks themselves stay hand-written in `src/rules`.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::{env, fs, path::Path};

const RULES: &str = "rules/rules.tsv";
const PHASES: &str = "rules/phases.tsv";
const SCHEMAS: &str = "src/generated/schemas.rs";

fn read(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Data rows with their line numbers; `#` lines are comments.
fn rows(path: &str, columns: &[&str]) -> Vec<(usize, Vec<String>)> {
    let text = read(path);
    let mut lines = (1_usize..).zip(text.lines());
    let header = lines.next().map_or("", |(_, l)| l);
    assert!(
        header.split('\t').eq(columns.iter().copied()),
        "{path}: header must be {columns:?}"
    );
    lines
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
        .map(|(n, l)| {
            let cells: Vec<String> = l.split('\t').map(str::to_owned).collect();
            assert_eq!(cells.len(), columns.len(), "{path}:{n}: column count");
            (n, cells)
        })
        .collect()
}

fn identifier(name: &str, path: &str, line: usize) {
    assert!(
        name.starts_with(|c: char| c.is_ascii_uppercase())
            && name
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'),
        "{path}:{line}: `{name}` is not an upper-case identifier"
    );
}

/// Every phase of the supported schemas, as the generated `Xsd::phases` lists them.
fn known_phases() -> BTreeSet<String> {
    let text = read(SCHEMAS);
    let (_, body) = text
        .split_once("pub fn phases(")
        .unwrap_or_else(|| panic!("{SCHEMAS}: no Xsd::phases"));
    let body = body
        .split_once("pub fn ")
        .map_or(body, |(phases, _)| phases);
    body.lines()
        .filter_map(|l| l.split_once("=> &[").map(|(_, list)| list))
        .flat_map(|list| list.split('"').skip(1).step_by(2))
        .map(str::to_owned)
        .collect()
}

fn phase_list(phases: &str, known: &BTreeSet<String>, path: &str, line: usize) -> String {
    let list: Vec<String> = phases
        .split(' ')
        .map(|phase| {
            assert!(
                known.contains(phase),
                "{path}:{line}: unknown phase `{phase}`"
            );
            format!("crate::Phase({phase:?})")
        })
        .collect();
    format!("&[{}]", list.join(", "))
}

fn versions(cell: &str, path: &str, line: usize) -> String {
    if cell == "ALL" {
        return "&[V31, V32, V33, V34]".into();
    }
    let list: Vec<&str> = cell
        .split(' ')
        .map(|v| match v {
            "3.1" => "V31",
            "3.2" => "V32",
            "3.3" => "V33",
            "3.4" => "V34",
            _ => panic!("{path}:{line}: unknown version `{v}`"),
        })
        .collect();
    format!("&[{}]", list.join(", "))
}

fn main() {
    for path in [RULES, PHASES, SCHEMAS] {
        println!("cargo::rerun-if-changed={path}");
    }
    let known = known_phases();
    let mut out =
        String::from("use super::BusinessRule;\nuse crate::Version::{V31, V32, V33, V34};\n\n");
    let mut groups = BTreeSet::new();
    for (line, cells) in rows(PHASES, &["name", "phases"]) {
        let [name, phases] = cells.as_slice() else {
            unreachable!("rows checks the column count")
        };
        identifier(name, PHASES, line);
        assert!(
            groups.insert(name.clone()),
            "{PHASES}:{line}: duplicate group {name}"
        );
        let list = phase_list(phases, &known, PHASES, line);
        let _ = writeln!(out, "pub(crate) const {name}: &[crate::Phase] = {list};");
    }
    let mut names = BTreeSet::new();
    let columns = [
        "name", "code", "severity", "versions", "phases", "source", "message",
    ];
    for (line, cells) in rows(RULES, &columns) {
        let [name, code, severity, version, phases, source, message] = cells.as_slice() else {
            unreachable!("rows checks the column count")
        };
        identifier(name, RULES, line);
        assert!(
            names.insert(name.clone()),
            "{RULES}:{line}: duplicate name {name}"
        );
        assert!(
            !groups.contains(name),
            "{RULES}:{line}: {name} is also a phase group"
        );
        for (column, cell) in [("code", code), ("source", source), ("message", message)] {
            assert!(!cell.trim().is_empty(), "{RULES}:{line}: empty {column}");
        }
        let phases = if let Some(group) = phases.strip_prefix('@') {
            assert!(
                groups.contains(group),
                "{RULES}:{line}: unknown phase group {group}"
            );
            group.to_owned()
        } else {
            phase_list(phases, &known, RULES, line)
        };
        let versions = versions(version, RULES, line);
        // The severity follows from the wording of the source: a mandatory
        // rule is an error, a recommendation a hint.
        let severity = match severity.as_str() {
            "error" => "crate::Severity::Error",
            "hint" => "crate::Severity::Hint",
            other => panic!("{RULES}:{line}: severity `{other}` is not error or hint"),
        };
        let _ = writeln!(
            out,
            "pub(crate) const {name}: BusinessRule = BusinessRule {{ code: {code:?}, \
             source: {source:?}, message: {message:?}, severity: {severity}, versions: {versions}, phases: {phases} }};",
        );
    }
    // The registry is the table: every row, in its order.
    let all: Vec<&str> = names.iter().map(String::as_str).collect();
    let _ = writeln!(
        out,
        "pub(crate) const ALL: &[&BusinessRule] = &[{}];",
        all.iter()
            .map(|name| format!("&{name}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let dir = env::var("OUT_DIR").unwrap_or_else(|e| panic!("OUT_DIR: {e}"));
    let target = Path::new(&dir).join("rules.rs");
    fs::write(&target, out).unwrap_or_else(|e| panic!("{}: {e}", target.display()));
}
