//! Compares the translations of all programs with their English messages.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use fluent_bundle::FluentResource;

const FILES: [(&str, &str); 3] = [
    ("presswork", "presswork.ftl"),
    ("presswork-cli", "presswork-cli.ftl"),
    ("presswork-i18n", "formats.ftl"),
];
const LANGUAGES: [&str; 2] = ["en-US", "es"];

fn messages_of(program: &str, language: &str, file: &str) -> String {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let path = crates
        .join(program)
        .join("locales")
        .join(language)
        .join(file);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The name of each message, with its text.
fn messages(source: &str) -> Vec<(String, String)> {
    let mut messages: Vec<(String, String)> = Vec::new();
    for line in source.lines() {
        let starts = line.starts_with(|first: char| first.is_ascii_lowercase());
        match line.split_once(" =") {
            Some((id, text)) if starts => messages.push((id.to_owned(), text.to_owned())),
            _ => {
                if let Some((_, text)) = messages.last_mut() {
                    text.push('\n');
                    text.push_str(line);
                }
            }
        }
    }
    messages
}

fn variables(text: &str) -> BTreeSet<String> {
    text.split('$')
        .skip(1)
        .map(|rest| {
            rest.chars()
                .take_while(|character| character.is_ascii_alphanumeric() || *character == '-')
                .collect()
        })
        .collect()
}

#[test]
fn all_messages_have_correct_syntax() {
    for (program, file) in FILES {
        for language in LANGUAGES {
            let resource = FluentResource::try_new(messages_of(program, language, file));

            assert!(
                resource.is_ok(),
                "{program} {language}: {:?}",
                resource.err()
            );
        }
    }
}

#[test]
fn each_message_has_its_own_name() {
    for (program, file) in FILES {
        for language in LANGUAGES {
            let mut seen = BTreeSet::new();
            for (id, _) in messages(&messages_of(program, language, file)) {
                assert!(
                    seen.insert(id.clone()),
                    "{program} {language}: {id} is there twice"
                );
            }
        }
    }
}

#[test]
fn each_language_has_all_messages_with_the_same_variables() {
    for (program, file) in FILES {
        let variables_of = |language| -> BTreeMap<String, BTreeSet<String>> {
            messages(&messages_of(program, language, file))
                .into_iter()
                .map(|(id, text)| (id, variables(&text)))
                .collect()
        };
        let english = variables_of("en-US");

        for language in LANGUAGES {
            let translated = variables_of(language);
            for (id, names) in &english {
                assert_eq!(
                    translated.get(id),
                    Some(names),
                    "{program} {language}: {id}"
                );
            }
            for id in translated.keys() {
                assert!(
                    english.contains_key(id),
                    "{program} {language}: {id} is not in English"
                );
            }
        }
    }
}

#[test]
fn no_message_is_on_the_line_of_a_different_message() {
    for (program, file) in FILES {
        for language in LANGUAGES {
            for (id, text) in messages(&messages_of(program, language, file)) {
                let glued = text.split_once(" = ").is_some_and(|(before, _)| {
                    before
                        .rsplit(' ')
                        .next()
                        .is_some_and(|word| word.contains('-'))
                });

                assert!(
                    !glued,
                    "{program} {language}: two messages are on the line of {id}"
                );
            }
        }
    }
}
