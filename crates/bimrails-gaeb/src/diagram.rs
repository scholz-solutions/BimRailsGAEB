//! Renders the model as entity relationship diagram: `docs/model/README.md`.
//!
//! `just model-docs` writes the file; the test fails if it is outdated.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::{env, fs};

use crate::Document;
use crate::describe::{Describe, Kind, Part, Type};

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/model/README.md");

const INTRO: &str = "\
<!-- Generated from the annotations of the model; update with `just model-docs`. -->

# Model

The types of the crate `bimrails-gaeb` and how they relate. One model serves all
versions (3.1 to 3.4) and phases (80 to 87) of GAEB DA XML.

- An **entity** (blue) has an identity of its own: a key (`PK`) by which other
  parts of the document, or the document of the next phase, refer to it. Two
  entities with equal content are still two things.
- A **value object** (grey) has none. It belongs to the object that holds it, and
  two value objects with equal content are the same.
- The **root** (green) is the document. All others are part of it and are read and
  written with it: the document is the aggregate.

Solid lines are composition: the upper object holds the lower one. Dashed lines
are references: a foreign key (`FK`) holds the key of an entity.
";

const STYLES: &str = "    \
classDef root fill:#d3f9d8,stroke:#2b8a3e,color:#1b1b1b
    classDef entity fill:#d0ebff,stroke:#1971c2,color:#1b1b1b
    classDef value fill:#f1f3f5,stroke:#868e96,color:#1b1b1b
";

/// Types that more fields than this hold or refer to have no lines: the
/// fields name them instead.
const MAX_LINES: usize = 5;

/// All types by name, starting at the document.
struct Model(BTreeMap<&'static str, Type>);

/// A line of the diagram between two structs.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Relation {
    from: &'static str,
    to: &'static str,
    label: String,
    many: bool,
    required: bool,
    reference: bool,
}

/// A field of a struct that holds a text.
struct Attribute {
    kind: String,
    name: String,
    mark: &'static str,
    path: String,
}

impl Model {
    fn new() -> Self {
        let mut types = BTreeMap::new();
        let mut open = vec![Document::describe()];
        while let Some(next) = open.pop() {
            if !types.contains_key(next.name) {
                open.extend(next.parts.iter().map(|part| (part.target)()));
                types.insert(next.name, next);
            }
        }
        Self(types)
    }

    fn of(&self, kind: Kind) -> impl Iterator<Item = &Type> {
        self.0.values().filter(move |t| t.kind == kind)
    }

    fn class(ty: &Type) -> &'static str {
        if ty.name == "Document" {
            "root"
        } else if ty.parts.iter().any(|p| p.key) {
            "entity"
        } else {
            "value"
        }
    }

    /// The attributes and relations of a struct. Choices are left out: what
    /// they hold belongs to the struct.
    fn split(&self, ty: &Type) -> (Vec<Attribute>, BTreeSet<Relation>) {
        let (mut attributes, mut relations) = (Vec::new(), BTreeSet::new());
        for part in &ty.parts {
            self.add(ty.name, part, None, &mut attributes, &mut relations);
        }
        (attributes, relations)
    }

    /// Adds a field, or a variant of the choice that a field holds; `field`
    /// is then the name of the field and whether it holds several values.
    fn add(
        &self,
        from: &'static str,
        part: &Part,
        field: Option<(&'static str, bool)>,
        attributes: &mut Vec<Attribute>,
        relations: &mut BTreeSet<Relation>,
    ) {
        let target = &self.0[(part.target)().name];
        let (name, many) = field.map_or((part.name, part.many), |(n, m)| (n, m || part.many));
        let mut relate = |to, reference| {
            relations.insert(Relation {
                from,
                to,
                label: name.to_owned(),
                many,
                required: part.required && field.is_none(),
                reference,
            });
        };
        part.refers.iter().for_each(|to| relate(to, true));
        match target.kind {
            Kind::Struct => relate(target.name, false),
            Kind::Choice => {
                for variant in &target.parts {
                    self.add(from, variant, Some((name, many)), attributes, relations);
                }
            }
            Kind::Values | Kind::Text => attributes.push(Attribute {
                kind: format!("{}{}", target.name, if many { "[]" } else { "" }),
                name: match field {
                    Some(_) => format!("{name}_{}", part.name.to_lowercase()),
                    None => name.to_owned(),
                },
                mark: match (part.key, part.refers) {
                    (true, _) => " PK",
                    (false, []) => "",
                    (false, _) => " FK",
                },
                path: part.path.to_owned(),
            }),
            Kind::Nothing => {}
        }
    }

    /// The value objects that many fields hold.
    fn hubs(&self) -> BTreeSet<&'static str> {
        let mut count = BTreeMap::new();
        for ty in self.of(Kind::Struct) {
            let relations = self.split(ty).1.into_iter();
            for relation in relations.filter(|r| !r.reference) {
                *count.entry(relation.to).or_insert(0) += 1;
            }
        }
        let many = count.into_iter().filter(|(_, n)| *n > MAX_LINES);
        many.map(|(name, _)| name).collect()
    }

    /// The diagram of all structs with all their fields.
    fn full(&self) -> String {
        let mut out = "erDiagram\n    direction LR\n".to_owned();
        out.push_str(STYLES);
        let hubs = self.hubs();
        let mut relations = BTreeSet::new();
        for ty in self.of(Kind::Struct) {
            let (mut attributes, own) = self.split(ty);
            let (named, drawn): (Vec<_>, Vec<_>) =
                own.into_iter().partition(|r| hubs.contains(r.to));
            relations.extend(drawn);
            attributes.extend(named.into_iter().map(|r| {
                Attribute {
                    kind: format!("{}{}", r.to, if r.many { "[]" } else { "" }),
                    path: ty
                        .parts
                        .iter()
                        .find(|p| p.name == r.label)
                        .map_or("", |p| p.path)
                        .to_owned(),
                    name: r.label,
                    mark: "",
                }
            }));
            writeln!(out, "    {}:::{} {{", ty.name, Self::class(ty)).unwrap();
            for a in attributes {
                let Attribute {
                    kind,
                    name,
                    mark,
                    path,
                } = a;
                let path = match path.as_str() {
                    "" => path,
                    _ => format!(" \"{path}\""),
                };
                writeln!(out, "        {kind} {name}{mark}{path}").unwrap();
            }
            out.push_str("    }\n");
        }
        out.extend(relations.iter().map(Relation::line));
        out
    }

    /// The diagram of the entities only: which contains which, directly or in
    /// value objects, and which refers to which. Entities that many refer to
    /// are returned with those that do.
    fn entities(&self) -> (String, BTreeMap<&'static str, Vec<&'static str>>) {
        let mut out = "erDiagram\n    direction LR\n".to_owned();
        out.push_str(STYLES);
        let mut relations = BTreeSet::new();
        let mut hubs: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for ty in self.of(Kind::Struct).filter(|t| Self::class(t) != "value") {
            let class = Self::class(ty);
            writeln!(out, "    {}:::{class} {{", ty.name).unwrap();
            for key in ty.parts.iter().filter(|p| p.key) {
                writeln!(out, "        String {} PK \"{}\"", key.name, key.path).unwrap();
            }
            out.push_str("    }\n");
            let mut found = BTreeMap::new();
            self.reach(ty, false, &mut BTreeSet::new(), &mut found);
            for ((to, reference), many) in found {
                if reference {
                    hubs.entry(to).or_default().push(ty.name);
                }
                relations.insert(Relation {
                    from: ty.name,
                    to,
                    label: if reference { "refers" } else { "has" }.to_owned(),
                    many,
                    required: false,
                    reference,
                });
            }
        }
        hubs.retain(|_, from| from.len() > MAX_LINES);
        relations.retain(|r| !(r.reference && hubs.contains_key(r.to)));
        out.extend(relations.iter().map(Relation::line));
        (out, hubs)
    }

    /// The entities that `ty` holds or refers to through its value objects,
    /// and whether it may be several.
    fn reach(
        &self,
        ty: &Type,
        many: bool,
        seen: &mut BTreeSet<&'static str>,
        found: &mut BTreeMap<(&'static str, bool), bool>,
    ) {
        for relation in self.split(ty).1 {
            let to = &self.0[relation.to];
            let many = many || relation.many;
            if relation.reference || Self::class(to) != "value" {
                *found.entry((to.name, relation.reference)).or_default() |= many;
            } else if !["Text", "TextBlock"].contains(&to.name) && seen.insert(to.name) {
                // Only the long text of a description has complements within
                // its formatting, and the description has them already.
                self.reach(to, many, seen, found);
            }
        }
    }

    fn table(&self, out: &mut String, class: &str) {
        out.push_str("| Type | Key | Meaning |\n|---|---|---|\n");
        for ty in self.of(Kind::Struct).filter(|t| Self::class(t) == class) {
            let keys = ty.parts.iter().filter(|p| p.key);
            let keys: Vec<_> = keys
                .map(|p| format!("`{}` (`{}`)", p.name, p.path))
                .collect();
            writeln!(out, "| `{}` | {} | {} |", ty.name, keys.join(", "), ty.doc).unwrap();
        }
    }

    fn render(&self) -> String {
        let mut out = INTRO.to_owned();
        let count = |class| {
            let types = self.of(Kind::Struct);
            types.filter(|t| Self::class(t) == class).count()
        };
        let (entities, hubs) = self.entities();
        write!(
            out,
            "\n## Entities\n\nHow the entities contain (solid) and refer to (dashed) each other, \
             directly or through value objects.\n\n```mermaid\n{entities}```\n\n"
        )
        .unwrap();
        out.push_str("Without lines, for there would be too many:\n\n");
        for (to, from) in hubs {
            writeln!(out, "- `{to}` is referred to by {}.", list(&from)).unwrap();
        }
        out.push('\n');
        self.table(&mut out, "entity");
        let hubs: Vec<_> = self.hubs().into_iter().collect();
        write!(
            out,
            "\n## Whole model\n\n1 root, {} entities and {} value objects with all their fields. \
             The text behind a field is its place in the XML; `condition: path` parts give \
             different places. Choices are not shown: what they hold is attached to the object \
             that has the choice. {} have no lines from the objects that hold them, for there \
             would be too many: the objects have them as fields.\n\n```mermaid\n{}```\n",
            count("entity"),
            count("value"),
            list(&hubs),
            self.full()
        )
        .unwrap();
        out.push_str("\n## Value objects\n\n| Type | Held by | Meaning |\n|---|---|---|\n");
        let structs: Vec<_> = self.of(Kind::Struct).collect();
        for ty in structs.iter().filter(|t| Self::class(t) == "value") {
            let holds = |other: &&&Type| {
                let relations = self.split(other).1;
                (relations.iter()).any(|r| r.to == ty.name && !r.reference)
            };
            let holders = structs.iter().filter(holds);
            let holders = list(&holders.map(|t| t.name).collect::<Vec<_>>());
            writeln!(out, "| `{}` | {holders} | {} |", ty.name, ty.doc).unwrap();
        }
        self.enums(
            &mut out,
            Kind::Choice,
            "Choices",
            "One of several elements.",
        );
        self.enums(
            &mut out,
            Kind::Values,
            "Value lists",
            "One of several texts.",
        );
        out
    }

    fn enums(&self, out: &mut String, kind: Kind, title: &str, about: &str) {
        write!(
            out,
            "\n## {title}\n\n{about}\n\n| Type | Meaning | Variants |\n|---|---|---|\n"
        )
        .unwrap();
        for ty in self.of(kind) {
            let known = ty.parts.iter().filter(|p| !p.path.is_empty());
            let names = list(&known.map(|p| p.name).collect::<Vec<_>>());
            writeln!(out, "| `{}` | {} | {names} |", ty.name, ty.doc).unwrap();
        }
    }
}

/// The names as code, separated by commas.
fn list(names: &[&str]) -> String {
    let names: Vec<_> = names.iter().map(|n| format!("`{n}`")).collect();
    names.join(", ")
}

impl Relation {
    fn line(&self) -> String {
        let (left, right) = match (self.reference, self.many, self.required) {
            (true, true, _) => ("}o..", "o{"),
            (true, false, _) => ("}o..", "o|"),
            (false, true, true) => ("||--", "|{"),
            (false, true, false) => ("||--", "o{"),
            (false, false, true) => ("||--", "||"),
            (false, false, false) => ("||--", "o|"),
        };
        let Self {
            from, to, label, ..
        } = self;
        format!("    {from} {left}{right} {to} : {label}\n")
    }
}

#[test]
fn docs_show_the_current_model() {
    let text = Model::new().render();
    if env::var_os("UPDATE_DOCS").is_some() {
        fs::write(PATH, &text).unwrap();
    }
    let current = fs::read_to_string(PATH).unwrap_or_default();
    assert!(
        current == text,
        "docs/model/README.md is outdated; run `just model-docs`"
    );
}

#[test]
fn references_name_entities() {
    let model = Model::new();
    for ty in model.0.values() {
        for name in ty.parts.iter().flat_map(|p| p.refers) {
            let class = model.0.get(name).map(Model::class);
            assert_eq!(class, Some("entity"), "{name}");
        }
    }
}
