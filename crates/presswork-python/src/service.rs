use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use presswork_project::{MANIFEST, Manifest};
use presswork_toolchain::Packages;
use presswork_typst::{
    Diagnostic, Downloader, Fonts, Layout, PageLayout, Refinements, Severity, SourceRange,
    Typesetter, World, refinements, today,
};
use serde::{Deserialize, Serialize};

const PACKAGE: &str = "typst.toml";

#[derive(Debug, Deserialize)]
struct Request {
    root: PathBuf,
    /// The path of the document in the project. The default is the main file.
    main: Option<PathBuf>,
    /// The text of the document, if there is no file with it.
    text: Option<String>,
    #[serde(default)]
    inputs: BTreeMap<String, String>,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum Answer {
    Pages {
        messages: Vec<Message>,
        #[serde(flatten)]
        layout: Layout,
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
    file: Option<String>,
    line: Option<usize>,
}

/// Typesets the documents that a test asks for. Each line of the input is a
/// request in JSON, and each line of the output is the answer to it.
pub fn serve(
    input: impl BufRead,
    mut output: impl Write,
    user_agent: &'static str,
) -> io::Result<()> {
    let mut service = Service {
        fonts: Arc::new(Fonts::embedded()),
        downloader: Packages::downloader(user_agent),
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
    downloader: Option<Arc<dyn Downloader>>,
    projects: HashMap<PathBuf, Typesetter>,
}

impl Service {
    fn answer(&mut self, request: Request) -> Result<Answer, String> {
        let manifest = manifest(&request.root)?;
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
        let (messages, layout) = self
            .typesetter(&request.root, manifest.as_ref())
            .typeset(&main, &text, &inputs)
            .ok_or_else(|| format!("{} is not in the project", main.display()))?;
        Ok(Answer::Pages {
            messages: messages
                .iter()
                .map(|diagnostic| message(diagnostic, &main))
                .collect(),
            layout,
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
                    .with_downloader(self.downloader.clone()),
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

fn message(diagnostic: &Diagnostic, main: &Path) -> Message {
    let file = diagnostic.source.as_ref().map(|source| match source {
        SourceRange::Main(_) => main,
        SourceRange::File(path, _) => path,
    });
    Message {
        severity: match diagnostic.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        },
        text: diagnostic.message.clone(),
        hints: diagnostic.hints.clone(),
        file: file.map(|path| path.to_string_lossy().replace('\\', "/")),
        // The tests count from 1, as an editor does.
        line: diagnostic.line.map(|line| line + 1),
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
        serve(input.as_bytes(), &mut output, "Presswork tests").unwrap();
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
            (&message["file"], &message["line"]),
            (&json!("a.typ"), &json!(1))
        );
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
