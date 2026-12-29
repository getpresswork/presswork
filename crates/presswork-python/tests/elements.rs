//! Makes `typst.py`, the Python classes for the elements of Typst, from the reference of Typst.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use presswork_typst::{DocKind, DocPage, DocParam, ParamFlag, reference};
use typst::foundations::{Scope, Value};
use typst::{Library, LibraryExt as _};

const CATEGORIES: [&str; 5] = ["model", "text", "layout", "visualize", "introspection"];
/// Functions that a test writes as code, or that have a better form in Python.
const LEFT_OUT: [&str; 5] = ["here", "layout", "locate", "measure", "numbering"];
const EQUATION: &str = "math.equation";
/// The names of `values.py` that a test uses.
const VALUES: [&str; 34] = [
    "DEFAULT",
    "Alignment",
    "Angle",
    "Auto",
    "Body",
    "Code",
    "Color",
    "Content",
    "Direction",
    "Element",
    "Fraction",
    "Function",
    "Item",
    "Label",
    "Length",
    "Ratio",
    "Relative",
    "Rule",
    "Selector",
    "Value",
    "cm",
    "cmyk",
    "code",
    "deg",
    "em",
    "fr",
    "function",
    "inch",
    "label",
    "luma",
    "markup",
    "math",
    "mm",
    "percent",
];
const MORE_VALUES: [&str; 3] = ["pt", "rgb", "template"];
const HELPERS: [&str; 6] = [
    "as_body", "as_items", "as_label", "as_pairs", "call", "set_rule",
];
const CONSTANTS: [&str; 32] = [
    "auto", "start", "left", "center", "right", "end", "top", "horizon", "bottom", "ltr", "rtl",
    "ttb", "btt", "black", "gray", "silver", "white", "navy", "blue", "aqua", "teal", "eastern",
    "purple", "fuchsia", "maroon", "red", "orange", "yellow", "olive", "green", "lime", "",
];
const KEYWORDS: [&str; 12] = [
    "and", "as", "class", "def", "del", "from", "global", "in", "is", "lambda", "not", "or",
];
/// A choice between more words gets a name of its own.
const LONG_CHOICE: usize = 12;
const WIDTH: usize = 100;

struct Module {
    text: String,
    names: Vec<String>,
    choices: Vec<(Vec<String>, String)>,
}

/// The place of a parameter in the call.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Position,
    Rest,
    Name,
}

struct Param<'a> {
    name: String,
    doc: &'a DocParam,
    place: Place,
    is_optional: bool,
}

fn params(page: &DocPage) -> Vec<Param<'_>> {
    let is_required = |param: &DocParam| param.flags.contains(&ParamFlag::Required);
    let mut found: Vec<Param<'_>> = page
        .params
        .iter()
        // The body of a text is its text already.
        .filter(|param| (page.path.as_str(), param.name.as_str()) != ("text", "text"))
        .map(|doc| Param {
            name: python_name(&doc.name),
            doc,
            place: if doc.flags.contains(&ParamFlag::Variadic) {
                Place::Rest
            } else if doc.flags.contains(&ParamFlag::Positional)
                || doc.flags.is_empty() && ["body", "factor"].contains(&doc.name.as_str())
            {
                Place::Position
            } else {
                Place::Name
            },
            is_optional: !is_required(doc),
        })
        .collect();
    // Python has no optional argument before a necessary one.
    if let Some(last) = found
        .iter()
        .rposition(|param| param.place == Place::Position && !param.is_optional)
    {
        for param in &mut found[..last] {
            if param.place == Place::Position {
                param.is_optional = false;
            }
        }
    }
    found.sort_by_key(|param| match param.place {
        Place::Position => 0,
        Place::Rest => 1,
        Place::Name => 2,
    });
    found
}

fn python_name(name: &str) -> String {
    let name = name.replace('-', "_");
    if KEYWORDS.contains(&name.as_str()) {
        name + "_"
    } else {
        name
    }
}

fn is_element(library: &Library, path: &str) -> bool {
    fn find<'a>(scope: &'a Scope, path: &str) -> Option<&'a Value> {
        let (first, rest) = path.split_once('.').unwrap_or((path, ""));
        let value = scope.get(first)?.read();
        if rest.is_empty() {
            return Some(value);
        }
        match value {
            Value::Func(func) => find(func.scope()?, rest),
            Value::Module(module) => find(module.scope(), rest),
            _ => None,
        }
    }
    matches!(find(library.global.scope(), path), Some(Value::Func(func)) if func.to_element().is_some())
}

impl Module {
    fn new() -> Self {
        Self {
            text: String::new(),
            names: Vec::new(),
            choices: Vec::new(),
        }
    }

    /// The Python type for the types that Typst accepts.
    fn types(&mut self, page: &DocPage, param: &Param<'_>) -> String {
        let doc = param.doc;
        let all: Vec<&str> = doc.types.split(" | ").collect();
        let words: Vec<String> = all
            .iter()
            .filter(|name| name.starts_with('"'))
            .map(|name| (*name).to_owned())
            .collect();
        let selects = page.path == "figure" && doc.name == "kind"
            || all.contains(&"selector") && all.contains(&"function");
        let mut types: Vec<String> = Vec::new();
        let mut add = |name: &str| {
            if !types.iter().any(|known| known == name) {
                types.push(name.to_owned());
            }
        };
        if !words.is_empty() {
            add(&self.choice(page, &doc.name, &words));
        }
        for name in &all {
            match *name {
                "any" => add("Value"),
                "bool" | "int" | "float" | "str" | "bytes" => add(name),
                "decimal" => add("Decimal"),
                "datetime" => add("date"),
                "path" => add("PurePath"),
                "auto" => add("Auto"),
                "length" => add("Length"),
                "ratio" => add("Ratio"),
                "relative" => ["Length", "Ratio", "Relative"]
                    .into_iter()
                    .for_each(&mut add),
                "fraction" => add("Fraction"),
                "angle" => add("Angle"),
                "color" => add("Color"),
                "alignment" => add("Alignment"),
                "direction" => add("Direction"),
                "label" if all.len() == 1 => ["str", "Label"].into_iter().for_each(&mut add),
                "label" => add("Label"),
                "content" if param.place == Place::Rest => add("Item"),
                "content" => add("Body"),
                "dictionary" => add("Mapping[str, Value]"),
                "array" if page.path == "terms" => add("tuple[Body, Body]"),
                "array" if param.place != Place::Rest || page.path == "polygon" => {
                    add("Sequence[Value]");
                }
                _ => {}
            }
        }
        if selects {
            add("type[Element]");
        }
        // Content has these two in it.
        if types.iter().any(|name| name == "Body" || name == "Item") {
            types.retain(|name| name != "str");
        } else if !types.iter().any(|name| name == "Value") {
            types.push("Code".to_owned());
        }
        if all.contains(&"none") {
            types.push("None".to_owned());
        }
        types.join(" | ")
    }

    fn choice(&mut self, page: &DocPage, param: &str, words: &[String]) -> String {
        if words.len() <= LONG_CHOICE {
            return format!("Literal[{}]", words.join(", "));
        }
        if let Some((_, name)) = self.choices.iter().find(|(known, _)| known == words) {
            return name.clone();
        }
        let name: String = [page.path.as_str(), param]
            .iter()
            .map(|word| word[..1].to_uppercase() + &word[1..])
            .collect();
        self.choices.push((words.to_vec(), name.clone()));
        name
    }

    fn element(&mut self, library: &Library, page: &DocPage, depth: usize) {
        let own = page.path.rsplit('.').next().unwrap_or(&page.path);
        let name = python_name(own);
        let is_element = is_element(library, &page.path);
        let base = if is_element { "Element" } else { "Content" };
        let pad = "    ".repeat(depth);
        let _ = writeln!(self.text, "\n\n{pad}class {name}({base}):");
        self.docs(page, depth + 1);
        if is_element {
            let _ = writeln!(
                self.text,
                "\n{pad}    typst_name: ClassVar[str] = \"{}\"",
                page.path
            );
        }
        for member in &page.members {
            if let Some(page) = reference().page(member)
                && page.kind == DocKind::Function
                // A method of an element is for a show rule.
                && page.params.iter().all(|param| param.name != "self")
            {
                self.element(library, page, depth + 1);
            }
        }
        let all = params(page);
        self.constructor(page, &all, base, depth + 1);
        let settable: Vec<Param<'_>> = all
            .into_iter()
            .filter(|param| !param.doc.flags.contains(&ParamFlag::Required) && param.name != "body")
            .map(|param| Param {
                is_optional: true,
                ..param
            })
            .collect();
        if is_element && !settable.is_empty() {
            self.set_rule(page, &settable, depth + 1);
        }
        if depth == 0 {
            self.names.push(name);
        }
    }

    fn constructor(&mut self, page: &DocPage, all: &[Param<'_>], base: &str, depth: usize) {
        let pad = "    ".repeat(depth);
        let _ = write!(self.text, "\n{pad}def __init__(self");
        self.signature(page, all);
        let _ = writeln!(self.text, ") -> None:");
        let _ = writeln!(self.text, "{pad}    \"\"\"Make the element.");
        if !all.is_empty() {
            let _ = writeln!(self.text, "\n{pad}    Args:");
        }
        for param in all {
            let mut text = paragraph(&param.doc.docs);
            if let Some(default) = param.doc.default.as_ref().filter(|_| param.is_optional) {
                let default = default.split_whitespace().collect::<Vec<_>>().join(" ");
                let _ = write!(text, " The default is `{default}`.");
            }
            let star = if param.place == Place::Rest { "*" } else { "" };
            let text = format!("{star}{}: {}", param.name, text.trim());
            self.wrapped(&text, depth + 2, depth + 3);
        }
        let _ = writeln!(self.text, "{pad}    \"\"\"");
        let call = arguments(page, all);
        let _ = writeln!(
            self.text,
            "{pad}    {base}.__init__(self, call(\"{}\", {call}))",
            page.path
        );
    }

    fn set_rule(&mut self, page: &DocPage, settable: &[Param<'_>], depth: usize) {
        let pad = "    ".repeat(depth);
        let _ = write!(self.text, "\n{pad}@classmethod\n{pad}def set(cls");
        self.signature(page, settable);
        let _ = writeln!(self.text, ") -> Rule:");
        let _ = writeln!(
            self.text,
            "{pad}    \"\"\"Change the defaults for the content that follows.\"\"\""
        );
        let call = arguments(page, settable);
        let _ = writeln!(
            self.text,
            "{pad}    return set_rule(\"{}\", {call})",
            page.path
        );
    }

    fn signature(&mut self, page: &DocPage, all: &[Param<'_>]) {
        let mut is_named = false;
        for param in all {
            let types = self.types(page, param);
            match param.place {
                Place::Rest => {
                    is_named = true;
                    let _ = write!(self.text, ", *{}: {types}", param.name);
                    continue;
                }
                Place::Name if !is_named => {
                    is_named = true;
                    self.text.push_str(", *");
                }
                _ => {}
            }
            let _ = write!(self.text, ", {}: {types}", param.name);
            if param.is_optional {
                self.text.push_str(" = DEFAULT");
            }
        }
    }

    /// The first paragraph of the documentation as a docstring.
    fn docs(&mut self, page: &DocPage, depth: usize) {
        let text = paragraph(&page.docs);
        let title = format!("{}.", page.title);
        let (first, rest) = match text.find(". ") {
            Some(at) => (&text[..=at], text[at + 2..].trim()),
            None => (text.as_str(), ""),
        };
        let pad = "    ".repeat(depth);
        // The first sentence needs a line of its own, with quotation marks around it.
        let is_long = pad.len() + first.chars().count() + 6 > WIDTH;
        let (first, rest) = if is_long {
            (title.as_str(), text.as_str())
        } else {
            (first, rest)
        };
        let _ = write!(self.text, "{pad}\"\"\"{first}");
        if rest.is_empty() {
            self.text.push_str("\"\"\"\n");
            return;
        }
        self.text.push_str("\n\n");
        self.wrapped(rest, depth, depth);
        let _ = writeln!(self.text, "{pad}\"\"\"");
    }

    fn wrapped(&mut self, text: &str, first: usize, more: usize) {
        let mut line = "    ".repeat(first);
        let mut is_empty = true;
        for word in text.split_whitespace() {
            if !is_empty && line.chars().count() + 1 + word.chars().count() > WIDTH {
                let _ = writeln!(self.text, "{line}");
                line = "    ".repeat(more);
                is_empty = true;
            }
            if !is_empty {
                line.push(' ');
            }
            line.push_str(word);
            is_empty = false;
        }
        let _ = writeln!(self.text, "{line}");
    }

    fn finish(self) -> String {
        let mut head = String::from(concat!(
            "\"\"\"The elements of Typst as Python classes.\n\n",
            "A test of Presswork makes this file from the reference of Typst. The descriptions are from\n",
            "the documentation of Typst, which has the Apache License 2.0.\n\"\"\"\n\n",
        ));
        head.push_str(concat!(
            "from collections.abc import Mapping, Sequence\n",
            "from datetime import date\n",
            "from pathlib import PurePath\n",
            "from typing import ClassVar, Literal\n\n",
        ));
        let public: BTreeSet<&str> = VALUES
            .into_iter()
            .chain(MORE_VALUES)
            .chain(CONSTANTS)
            .filter(|name| !name.is_empty())
            .collect();
        let all: BTreeSet<&str> = public.iter().copied().chain(HELPERS).collect();
        let mut all: Vec<&str> = all.into_iter().collect();
        all.sort_by_key(|name| rank(name));
        let _ = writeln!(head, "from presswork.values import ({},)", all.join(", "));
        let mut names: Vec<&str> = public
            .into_iter()
            .chain(self.names.iter().map(String::as_str))
            .chain(self.choices.iter().map(|(_, name)| name.as_str()))
            .collect();
        names.sort_by_key(|name| rank(name));
        let names: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
        let _ = writeln!(head, "\n__all__ = [{},]", names.join(", "));
        for (words, name) in &self.choices {
            let _ = writeln!(head, "\ntype {name} = Literal[{},]", words.join(", "));
        }
        head + &self.text
    }
}

/// The order of Ruff: constants, types, and then the other names.
fn rank(name: &str) -> (bool, bool, &str) {
    let is_constant = !name.contains(char::is_lowercase);
    (!is_constant, !name.starts_with(char::is_uppercase), name)
}

fn arguments(page: &DocPage, all: &[Param<'_>]) -> String {
    let value = |param: &Param<'_>| {
        let name = &param.name;
        let types: Vec<&str> = param.doc.types.split(" | ").collect();
        if param.place == Place::Rest {
            return match page.path.as_str() {
                "terms" => format!("*as_pairs({name})"),
                "polygon" => format!("*{name}"),
                path => format!("*as_items(\"{path}\", {name})"),
            };
        }
        if types.contains(&"content") {
            format!("as_body({name})")
        } else if types == ["label"] {
            format!("as_label({name})")
        } else {
            name.clone()
        }
    };
    let positional: Vec<String> = all
        .iter()
        .filter(|param| param.place != Place::Name)
        .map(value)
        .collect();
    let named: Vec<String> = all
        .iter()
        .filter(|param| param.place == Place::Name)
        .map(|param| format!("\"{}\": {}", param.doc.name, value(param)))
        .collect();
    format!("[{}], {{{}}}", positional.join(", "), named.join(", "))
}

fn paragraph(docs: &str) -> String {
    let first = docs.trim().split("\n\n").next().unwrap_or_default();
    let text = first.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::new();
    let mut rest = text.as_str();
    // A link becomes its text.
    while let Some(at) = rest.find("](") {
        let start = rest[..at].rfind('[').unwrap_or(at);
        out.push_str(&rest[..start]);
        out.push_str(rest.get(start + 1..at).unwrap_or_default());
        rest = rest[at..].find(')').map_or("", |end| &rest[at + end + 1..]);
    }
    out.push_str(rest);
    let out = out.replace('\\', "\\\\");
    let out = out.trim_end_matches(':').trim_end();
    if out.is_empty() || out.ends_with(['.', '!', '?']) {
        out.to_owned()
    } else {
        format!("{out}.")
    }
}

fn module() -> String {
    let library = Library::default();
    let mut module = Module::new();
    let mut pages: Vec<&DocPage> = reference()
        .groups()
        .into_iter()
        .filter(|(category, _)| CATEGORIES.contains(category))
        .flat_map(|(_, pages)| pages)
        .chain(reference().page(EQUATION))
        .filter(|page| page.kind == DocKind::Function)
        .filter(|page| !LEFT_OUT.contains(&page.path.as_str()) && page.path != "query")
        .collect();
    pages.sort_by_key(|page| page.path.rsplit('.').next().map(str::to_owned));
    for page in pages {
        module.element(&library, page, 0);
    }
    module.finish()
}

#[test]
fn the_python_classes_are_the_ones_of_this_typst() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("python");
    let file = folder.join("presswork/typst.py");
    let raw = module();
    let text = presswork_python_ide::formatted(&folder, &file, &raw).unwrap_or(raw);
    if std::env::var_os("PRESSWORK_WRITE").is_some() {
        fs::write(&file, &text).unwrap();
    }

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        text,
        "Make the file again: PRESSWORK_WRITE=1 cargo test -p presswork-python --test elements"
    );
}
