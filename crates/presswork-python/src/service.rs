use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use data_encoding::BASE64;
use presswork_project::{MANIFEST, Manifest, TypesetSettings};
use presswork_typst::{
    Fonts, Layout, PackageItem, PageLayout, Place, ProblemKind, Refinements, Severity,
    SignatureParam, Typesetter, World, refinements, today,
};
use serde::{Deserialize, Serialize};

const PACKAGE: &str = "typst.toml";
/// A picture goes through a line of JSON, and the application refuses a longer line.
const MOST_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Deserialize)]
struct Request {
    root: PathBuf,
    /// The path of the document in the project. The default is the main file.
    main: Option<PathBuf>,
    /// The text of the document, if there is no file with it.
    text: Option<String>,
    #[serde(default)]
    inputs: BTreeMap<String, String>,
    /// The answer has the names of the package in the folder, and no pages.
    #[serde(default)]
    package: bool,
    /// The answer has a picture of this page, and no text. The first page is 1.
    picture: Option<usize>,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum Answer {
    Pages {
        messages: Vec<Message>,
        problems: Vec<Problem>,
        #[serde(flatten)]
        layout: Layout,
    },
    Package {
        package: Package,
    },
    /// A PNG file in base64.
    Picture {
        picture: Option<String>,
    },
    Problem {
        problem: String,
    },
}

#[derive(Debug, Serialize)]
struct Message {
    severity: &'static str,
    text: String,
    hints: Vec<String>,
    place: Option<Place>,
    /// The line with the fault, and the length of the fault in it.
    source: Option<String>,
    length: usize,
}

#[derive(Debug, Serialize)]
struct Problem {
    #[serde(flatten)]
    kind: ProblemKind,
    page: Option<usize>,
    source: Option<Place>,
}

#[derive(Debug, Serialize)]
struct Package {
    /// The name and version for an import.
    spec: String,
    /// Without a value, Typst cannot read the package.
    items: Option<Vec<Item>>,
}

#[derive(Debug, Serialize)]
struct Item {
    name: String,
    params: Option<Vec<Param>>,
}

#[derive(Debug, Serialize)]
struct Param {
    name: String,
    kind: &'static str,
}

/// Typesets the documents that a test asks for. Each line of the input is a
/// request in JSON, and each line of the output is the answer to it. The Typst packages
/// are in `packages`, because this program has no network and no home folder.
pub fn serve(
    input: impl BufRead,
    mut output: impl Write,
    packages: Vec<PathBuf>,
) -> io::Result<()> {
    let mut service = Service {
        fonts: Arc::new(Fonts::embedded()),
        packages,
        projects: HashMap::new(),
    };
    for line in input.lines() {
        let answer = serde_json::from_str(&line?)
            .map_err(|error| error.to_string())
            .and_then(|request| service.answer(request))
            .unwrap_or_else(|problem| Answer::Problem { problem });
        serde_json::to_writer(&mut output, &answer)?;
        output.write_all(b"\n")?;
        output.flush()?;
    }
    Ok(())
}

struct Service {
    fonts: Arc<Fonts>,
    packages: Vec<PathBuf>,
    projects: HashMap<PathBuf, Typesetter>,
}

impl Service {
    fn answer(&mut self, request: Request) -> Result<Answer, String> {
        let manifest = manifest(&request.root)?;
        if request.package {
            let package = self.package(&request.root, manifest.as_ref())?;
            return Ok(Answer::Package { package });
        }
        let settings = manifest
            .as_ref()
            .map_or_else(TypesetSettings::default, |manifest| manifest.typeset);
        let main = request
            .main
            .or_else(|| manifest.as_ref().map(|manifest| manifest.main.clone()))
            .ok_or_else(|| format!("{} has no {MANIFEST}", request.root.display()))?;
        let text = match request.text {
            Some(text) => text,
            None => read(&request.root.join(&main))?,
        };
        let inputs: Vec<(&str, String)> = request
            .inputs
            .iter()
            .map(|(name, value)| (name.as_str(), value.clone()))
            .collect();
        let typesetter = self.typesetter(&request.root, manifest.as_ref());
        if let Some(number) = request.picture {
            let page = number.saturating_sub(1);
            let picture = typesetter.picture(&main, &text, &inputs, page, MOST_BYTES);
            return Ok(Answer::Picture {
                picture: picture.map(|picture| BASE64.encode(&picture)),
            });
        }
        let typeset = typesetter
            .typeset(&main, &text, &inputs, &settings)
            .ok_or_else(|| format!("{} is not in the project", main.display()))?;
        Ok(Answer::Pages {
            messages: typeset.messages.into_iter().map(message).collect(),
            problems: typeset
                .problems
                .into_iter()
                .map(|(problem, source)| Problem {
                    kind: problem.kind,
                    page: problem.page.map(|page| page + 1),
                    source,
                })
                .collect(),
            layout: typeset.layout,
        })
    }

    fn package(&mut self, root: &Path, manifest: Option<&Manifest>) -> Result<Package, String> {
        let typesetter = self.typesetter(root, manifest);
        let spec = typesetter
            .package()
            .ok_or_else(|| format!("{} is not the folder of a Typst package", root.display()))?;
        let items = typesetter.package_items();
        Ok(Package {
            spec,
            items: items.map(|items| items.into_iter().map(item).collect()),
        })
    }

    fn typesetter(&mut self, root: &Path, manifest: Option<&Manifest>) -> &mut Typesetter {
        let corrected = manifest.is_none_or(|manifest| manifest.typst_corrections);
        self.projects.entry(root.to_path_buf()).or_insert_with(|| {
            let world = World::open(
                Arc::clone(&self.fonts),
                today(),
                root.to_path_buf(),
                Path::new("main.typ"),
            );
            Typesetter::new(
                world
                    .with_page_layout(if corrected {
                        PageLayout::Corrected
                    } else {
                        PageLayout::Official
                    })
                    .with_refinements(manifest.map_or_else(Refinements::default, refinements))
                    .with_own_package(root)
                    .with_packages(self.packages.clone()),
            )
        })
    }
}

/// A folder with only a package has no manifest.
fn manifest(root: &Path) -> Result<Option<Manifest>, String> {
    let path = root.join(MANIFEST);
    if !path.is_file() && root.join(PACKAGE).is_file() {
        return Ok(None);
    }
    let text = read(&path)?;
    Manifest::parse(&text)
        .map(Some)
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn message(message: presswork_typst::Message) -> Message {
    let (source, length) = message.excerpt.unzip();
    Message {
        severity: match message.diagnostic.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        },
        text: message.diagnostic.message,
        hints: message.diagnostic.hints,
        place: message.place,
        source,
        length: length.unwrap_or_default(),
    }
}

fn item(item: PackageItem) -> Item {
    Item {
        name: item.name,
        params: item
            .params
            .map(|params| params.into_iter().map(param).collect()),
    }
}

fn param(param: SignatureParam) -> Param {
    Param {
        kind: match (param.variadic, param.positional) {
            (true, _) => "rest",
            (false, true) => "position",
            (false, false) => "name",
        },
        name: param.name,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (path, text) in files {
            fs::write(folder.path().join(path), text).unwrap();
        }
        folder
    }

    fn answers(requests: &[Value]) -> Vec<Value> {
        let input = requests.iter().fold(String::new(), |mut input, request| {
            input.push_str(&request.to_string());
            input.push('\n');
            input
        });
        let mut output = Vec::new();
        serve(input.as_bytes(), &mut output, Vec::new()).unwrap();
        String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn first_words(answer: &Value) -> &str {
        answer["pages"][0]["lines"][0]["text"].as_str().unwrap()
    }

    #[test]
    fn each_request_has_an_answer_on_its_own_line() {
        let folder = project(&[
            (MANIFEST, "[project]\nname = \"A\"\nmain = \"book.typ\"\n"),
            ("book.typ", "The book"),
        ]);
        let root = folder.path();

        let answers = answers(&[
            json!({"root": root}),
            json!({"root": root, "main": "tests/a.typ", "text": "#sys.inputs.word",
                   "inputs": {"word": "Ink"}}),
            json!({"root": root, "main": "a.typ", "text": "#unknown"}),
        ]);

        assert_eq!(first_words(&answers[0]), "The book");
        assert_eq!(first_words(&answers[1]), "Ink");
        let message = &answers[2]["messages"][0];
        assert_eq!(message["severity"], "error");
        assert_eq!(
            message["place"],
            json!({"file": "a.typ", "line": 1, "column": 2})
        );
        assert_eq!(
            (&message["source"], &message["length"]),
            (&json!("#unknown"), &json!(7))
        );
    }

    #[test]
    fn the_settings_of_the_project_find_problems() {
        let settings = "[project]\nname = \"A\"\n\n[typeset]\nmargins = ";
        let text = "#set page(margin: 2cm)\n#pagebreak()\n#move(dx: -1.5cm)[Outside]";

        for (margins, found) in [(true, 1), (false, 0)] {
            let folder = project(&[(MANIFEST, &format!("{settings}{margins}\n"))]);
            let answer =
                &answers(&[json!({"root": folder.path(), "main": "a.typ", "text": text})])[0];

            let problems = answer["problems"].as_array().unwrap();
            assert_eq!(problems.len(), found);
            for problem in problems {
                assert_eq!(problem["kind"], "outside-margins");
                assert_eq!(
                    (&problem["page"], &problem["source"]["line"]),
                    (&json!(2), &json!(3))
                );
            }
        }
    }

    #[test]
    fn a_package_tells_its_functions() {
        let package = "[package]\nname = \"ink\"\nversion = \"1.0.0\"\nentrypoint = \"lib.typ\"\n";
        let text = "#let letter(body, to: none, ..more) = body\n#let accent = red";
        let folder = project(&[(PACKAGE, package), ("lib.typ", text)]);
        let empty = project(&[(MANIFEST, "[project]\nname = \"A\"\n")]);

        let answers = answers(&[
            json!({"root": folder.path(), "package": true}),
            json!({"root": empty.path(), "package": true}),
        ]);

        assert_eq!(
            answers[0]["package"],
            json!({
                "spec": "@preview/ink:1.0.0",
                "items": [
                    {"name": "accent", "params": null},
                    {"name": "letter", "params": [
                        {"name": "body", "kind": "position"},
                        {"name": "to", "kind": "name"},
                        {"name": "more", "kind": "rest"},
                    ]},
                ],
            })
        );
        assert!(answers[1]["problem"].is_string());
    }

    #[test]
    fn a_request_for_a_picture_gets_the_page_as_a_file() {
        let folder = project(&[(MANIFEST, "[project]\nname = \"A\"\n")]);
        let request = |page: usize| {
            json!({
                "root": folder.path(),
                "main": "test.typ",
                "text": "#set page(width: 100pt, height: 50pt)\nOne\n#pagebreak()\nTwo",
                "picture": page,
            })
        };

        let answers = answers(&[request(2), request(3)]);

        let file = BASE64.decode(answers[0]["picture"].as_str().unwrap().as_bytes());
        // The width and the height are in the first block of a PNG file.
        assert_eq!(file.unwrap()[16..24], [0, 0, 0, 200, 0, 0, 0, 100]);
        assert_eq!(answers[1], json!({ "picture": null }));
    }

    #[test]
    fn a_folder_with_only_a_package_needs_a_text() {
        let package = "[package]\nname = \"ink\"\nversion = \"1.0.0\"\nentrypoint = \"lib.typ\"\n";
        let folder = project(&[(PACKAGE, package), ("lib.typ", "#let word = [Ink]")]);
        let root = folder.path();
        let text = "#import \"@preview/ink:1.0.0\": word\n#word";

        let answers = answers(&[
            json!({"root": root, "main": "tests/a.typ", "text": text}),
            json!({"root": root}),
        ]);

        assert_eq!(first_words(&answers[0]), "Ink");
        assert!(answers[1]["problem"].as_str().unwrap().contains(MANIFEST));
    }

    #[test]
    fn a_request_that_is_not_valid_gives_a_problem() {
        let folder = project(&[(MANIFEST, "[project]\nname = \"A\"\n")]);
        let outside = json!({"root": folder.path(), "main": "../a.typ", "text": ""});

        let answers = answers(&[json!(1), outside]);

        assert!(answers.iter().all(|answer| answer["problem"].is_string()));
    }
}
