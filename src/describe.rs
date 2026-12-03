//! What the parameters of a plant are, for a program (or an agent) that writes parameter
//! files: every value of a spec with its path, its type, the note written above it in
//! the source and, where it is one of a set, the names it can take.
//!
//! Rust keeps neither the notes nor the names of fields at run time, so they are read
//! from the source itself, which is built into the library as text. The reading leans on
//! the layout `cargo fmt` gives: one field or variant to a line. A test walks every
//! preset and fails when a value is met that the reading did not find, which is what a
//! declaration it cannot read looks like.

use std::{collections::HashMap, sync::OnceLock};

use serde::Serialize;
use serde_json::Value;

use crate::plant::PlantSpec;

/// The files that declare what a parameter file holds.
const SOURCES: [&str; 5] = [
    include_str!("meshdata.rs"),
    include_str!("plant/mod.rs"),
    include_str!("plant/organs.rs"),
    include_str!("plant/recipe.rs"),
    include_str!("texture.rs"),
];

/// One value of a spec, or a group of them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Field {
    /// Where the value is in the parameter file: `params.Tree.wood.density`,
    /// `params.Recipe.rules[0].length`.
    pub path: String,
    /// Its Rust type.
    #[serde(rename = "type")]
    pub ty: String,
    /// The value in the described spec; left out for a group, whose values follow.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    /// The note above the field in the source.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub doc: String,
    /// The names an enum can take, each with its note. A name that ends in `(Type)`
    /// holds a value of that type and is written `{ "Name": value }`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<Choice>,
    /// The name of its control in the viewer's panel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The ends of that control. Values beyond them are not refused, but nobody has
    /// looked at the plants they give.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
}

/// One name an enum can take.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Choice {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub doc: String,
}

enum Decl {
    /// Fields in the order they are declared: name, type, note.
    Struct(Vec<(String, String, String)>),
    /// Variants: name, the type it holds, note.
    Enum(Vec<(String, Option<String>, String)>),
}

/// Every struct and enum the sources declare, by name.
fn declarations() -> &'static HashMap<String, Decl> {
    static DECLARATIONS: OnceLock<HashMap<String, Decl>> = OnceLock::new();
    DECLARATIONS.get_or_init(|| {
        let mut found = HashMap::new();
        for source in SOURCES {
            read(source, &mut found);
        }
        found
    })
}

fn read(source: &str, found: &mut HashMap<String, Decl>) {
    let mut doc = String::new();
    let mut open: Option<(String, Decl)> = None;
    for line in source.lines() {
        let text = line.trim();
        if let Some(note) = text.strip_prefix("///") {
            if !doc.is_empty() {
                doc.push(' ');
            }
            doc += note.trim();
            continue;
        }
        if text.starts_with("#[") {
            continue;
        }
        if line == "}" {
            if let Some((name, decl)) = open.take() {
                found.insert(name, decl);
            }
        } else if let Some(name) = line.strip_prefix("pub struct ") {
            if let Some(name) = name.strip_suffix(" {") {
                open = Some((name.to_string(), Decl::Struct(Vec::new())));
            }
        } else if let Some(name) = line.strip_prefix("pub enum ") {
            if let Some(name) = name.strip_suffix(" {") {
                open = Some((name.to_string(), Decl::Enum(Vec::new())));
            }
        } else if let Some(member) = line.strip_prefix("    ").filter(|m| !m.starts_with(' ')) {
            let member = member.trim_end_matches(',');
            match &mut open {
                Some((_, Decl::Struct(fields))) => {
                    if let Some((name, ty)) =
                        member.strip_prefix("pub ").and_then(|m| m.split_once(": "))
                    {
                        fields.push((name.to_string(), ty.to_string(), doc.clone()));
                    }
                }
                Some((_, Decl::Enum(variants))) => {
                    let (name, holds) = match member.split_once('(') {
                        Some((name, ty)) => (name, Some(ty.trim_end_matches(')').to_string())),
                        None => (member, None),
                    };
                    if name.chars().all(char::is_alphanumeric) && !name.is_empty() {
                        variants.push((name.to_string(), holds, doc.clone()));
                    }
                }
                None => {}
            }
        }
        doc.clear();
    }
}

/// The type inside `Option<T>` or `Box<T>`.
fn bare(ty: &str) -> &str {
    for wrap in ["Option<", "Box<"] {
        if let Some(inner) = ty.strip_prefix(wrap).and_then(|t| t.strip_suffix('>')) {
            return bare(inner);
        }
    }
    ty
}

/// The type of the items of `Vec<T>` or `[T; N]`.
fn item(ty: &str) -> Option<&str> {
    if let Some(inner) = ty.strip_prefix("Vec<").and_then(|t| t.strip_suffix('>')) {
        return Some(inner);
    }
    let inner = ty.strip_prefix('[')?.strip_suffix(']')?;
    Some(inner.rsplit_once("; ").map_or(inner, |(item, _)| item))
}

fn walk(
    path: &str,
    ty: &str,
    doc: &str,
    value: &Value,
    out: &mut Vec<Field>,
    lost: &mut Vec<String>,
) {
    let ty = bare(ty);
    let mut field = Field {
        path: path.to_string(),
        ty: ty.to_string(),
        value: Some(value.clone()),
        doc: doc.to_string(),
        options: Vec::new(),
        label: None,
        min: None,
        max: None,
    };
    match (declarations().get(ty), value) {
        (Some(Decl::Struct(fields)), Value::Object(map)) => {
            field.value = None;
            out.push(field);
            for (name, ty, doc) in fields {
                if let Some(value) = map.get(name) {
                    walk(&format!("{path}.{name}"), ty, doc, value, out, lost);
                }
            }
            for name in map.keys() {
                if !fields.iter().any(|(field, ..)| field == name) {
                    lost.push(format!("{path}.{name}"));
                }
            }
        }
        (Some(Decl::Enum(variants)), _) => {
            field.options = variants
                .iter()
                .map(|(name, holds, doc)| Choice {
                    name: match holds {
                        Some(ty) => format!("{name}({ty})"),
                        None => name.clone(),
                    },
                    doc: doc.clone(),
                })
                .collect();
            // A variant that holds a value is written as an object of one key.
            let held = value.as_object().and_then(|map| map.iter().next());
            match held {
                Some((name, inner)) => {
                    field.value = Some(Value::String(name.clone()));
                    out.push(field);
                    match variants.iter().find(|(variant, ..)| variant == name) {
                        Some((_, Some(ty), doc)) => {
                            walk(&format!("{path}.{name}"), ty, doc, inner, out, lost)
                        }
                        _ => lost.push(format!("{path}.{name}")),
                    }
                }
                None => out.push(field),
            }
        }
        (None, Value::Array(items)) if items.iter().any(|v| v.is_object() || v.is_array()) => {
            field.value = None;
            out.push(field);
            let ty = item(ty).unwrap_or("");
            for (i, value) in items.iter().enumerate() {
                walk(&format!("{path}[{i}]"), ty, "", value, out, lost);
            }
        }
        (None, Value::Object(_)) => {
            lost.push(path.to_string());
            out.push(field);
        }
        _ => out.push(field),
    }
}

/// Every value of the spec, in the order the source declares them. The second list
/// holds the paths of values whose declaration was not found; it should be empty.
pub fn fields(spec: &PlantSpec) -> (Vec<Field>, Vec<String>) {
    // Through text: a value made straight from an `f32` holds 0.24 as 0.23999999463558197.
    let value: Value = serde_json::from_str(&spec.to_json()).expect("a spec is plain data");
    let (mut out, mut lost) = (Vec::new(), Vec::new());
    let Some(Decl::Struct(top)) = declarations().get("PlantSpec") else {
        return (out, vec!["PlantSpec".into()]);
    };
    for (name, ty, doc) in top {
        if let Some(value) = value.get(name) {
            walk(name, ty, doc, value, &mut out, &mut lost);
        }
    }
    (out, lost)
}
