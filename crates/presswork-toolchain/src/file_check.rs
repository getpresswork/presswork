use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::checkers::Checker;

/// The result of a checker for one file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileCheck {
    pub program: Checker,
    pub version: String,
    /// The standards that the program checked, for example `a-2b`.
    pub standards: Vec<String>,
    /// The standards of the export profile that the file does not claim.
    pub missing: Vec<String>,
    pub findings: Vec<Finding>,
}

impl FileCheck {
    /// Warnings do not change the result.
    #[must_use]
    pub fn agrees(&self) -> bool {
        self.missing.is_empty() && self.errors().next().is_none()
    }

    pub fn errors(&self) -> impl Iterator<Item = &Finding> {
        self.findings.iter().filter(|finding| !finding.is_warning)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct Finding {
    #[serde(rename = "warning")]
    pub is_warning: bool,
    /// The clause of the standard, or the number of the message.
    pub rule: String,
    pub message: String,
    /// The pages with the fault. The first page is 1.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<usize>,
    /// The first place in the EPUB file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    pub count: usize,
}

#[derive(Deserialize)]
struct VeraPdf {
    report: VeraPdfReport,
}

#[derive(Deserialize)]
struct VeraPdfReport {
    jobs: Vec<Job>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Job {
    #[serde(default)]
    validation_result: Vec<Validation>,
    task_exception: Option<Exception>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Exception {
    exception_message: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Validation {
    profile_name: String,
    details: Details,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Details {
    rule_summaries: Vec<Rule>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rule {
    specification: String,
    clause: String,
    failed_checks: usize,
    description: String,
    checks: Vec<Fault>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fault {
    context: String,
    error_message: Option<String>,
}

/// Gives `None` if the text is not a report of veraPDF.
pub(crate) fn vera_pdf_check(text: &str, version: &str, wanted: &[String]) -> Option<FileCheck> {
    let report: VeraPdf = serde_json::from_str(object(text)?).ok()?;
    let mut standards = Vec::new();
    let mut findings = Vec::new();
    for job in report.report.jobs {
        if let Some(exception) = job.task_exception {
            findings.push(Finding {
                is_warning: false,
                rule: String::new(),
                message: exception.exception_message,
                pages: Vec::new(),
                place: None,
                count: 1,
            });
        }
        for validation in job.validation_result {
            standards.push(standard_name(&validation.profile_name));
            findings.extend(validation.details.rule_summaries.into_iter().map(finding));
        }
    }
    let missing = wanted
        .iter()
        .filter(|name| Checker::knows(name) && !standards.contains(name))
        .cloned()
        .collect();
    Some(FileCheck {
        program: Checker::VeraPdf,
        version: version.to_owned(),
        standards,
        missing,
        findings,
    })
}

fn finding(rule: Rule) -> Finding {
    let mut pages: Vec<usize> = rule
        .checks
        .iter()
        .filter_map(|fault| page(&fault.context))
        .collect();
    pages.sort_unstable();
    pages.dedup();
    let message = rule
        .checks
        .into_iter()
        .find_map(|fault| fault.error_message)
        .unwrap_or(rule.description);
    let standard = rule.specification.split(':').next().unwrap_or_default();
    Finding {
        is_warning: false,
        rule: format!("{standard}, {}", rule.clause),
        message,
        pages,
        place: None,
        count: rule.failed_checks,
    }
}

/// “PDF/A-2b validation profile” becomes `a-2b`.
fn standard_name(profile: &str) -> String {
    let name = profile.split_whitespace().next().unwrap_or_default();
    name.trim_start_matches("PDF/").to_ascii_lowercase()
}

/// The place `root/document[0]/pages[3](12 0 obj PDPage)/…` is on page 4.
fn page(context: &str) -> Option<usize> {
    let (_, rest) = context.split_once("/pages[")?;
    let (index, _) = rest.split_once(']')?;
    index.parse::<usize>().ok().map(|index| index + 1)
}

#[derive(Deserialize)]
struct EpubCheck {
    messages: Vec<Message>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    #[serde(rename = "ID")]
    id: String,
    severity: String,
    #[serde(rename = "message")]
    text: String,
    #[serde(default)]
    additional_locations: usize,
    #[serde(default)]
    locations: Vec<Location>,
}

#[derive(Deserialize)]
struct Location {
    path: String,
    line: i64,
}

/// Gives `None` if the text is not a report of `EPUBCheck`.
pub(crate) fn epub_check(text: &str, version: &str) -> Option<FileCheck> {
    let report: EpubCheck = serde_json::from_str(object(text)?).ok()?;
    let findings = report.messages.into_iter().filter_map(|message| {
        let is_warning = match message.severity.as_str() {
            "FATAL" | "ERROR" => false,
            "WARNING" => true,
            _ => return None,
        };
        let count = message.locations.len() + message.additional_locations;
        Some(Finding {
            is_warning,
            rule: message.id,
            message: message.text,
            pages: Vec::new(),
            place: message.locations.first().and_then(place),
            count: count.max(1),
        })
    });
    Some(FileCheck {
        program: Checker::EpubCheck,
        version: version.to_owned(),
        standards: Vec::new(),
        missing: Vec::new(),
        findings: findings.collect(),
    })
}

fn place(location: &Location) -> Option<String> {
    (location.line > 0).then(|| format!("{}:{}", location.path, location.line))
}

/// Java can write notes before the report.
fn object(text: &str) -> Option<&str> {
    text.get(text.find('{')?..=text.rfind('}')?)
}

/// Puts the result of the check into the build report of the export.
pub fn add_check(report: &Path, file: &Path, check: &FileCheck) -> io::Result<()> {
    #[derive(Serialize)]
    struct Record<'a> {
        file: &'a Path,
        agrees: bool,
        #[serde(flatten)]
        check: &'a FileCheck,
    }
    let mut record: serde_json::Map<String, serde_json::Value> =
        serde_json::from_slice(&fs::read(report)?)?;
    let checks = [Record {
        file,
        agrees: check.agrees(),
        check,
    }];
    record.insert("checks".to_owned(), serde_json::to_value(checks)?);
    fs::write(report, serde_json::to_vec_pretty(&record)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VERA_PDF: &str = r#"{"report":{"jobs":[{"itemDetails":{"name":"file.pdf"},"validationResult":[
        {"profileName":"PDF/A-2b validation profile","compliant":false,"details":{"ruleSummaries":[
            {"specification":"ISO 19005-2:2011","clause":"6.2.11.4.1","failedChecks":3,"description":"The fonts are in the file",
             "checks":[
                {"context":"root/document[0]/pages[6](1 0 obj PDPage)/contentStream[0]","errorMessage":"The font program is not embedded"},
                {"context":"root/document[0]/pages[1](1 0 obj PDPage)/contentStream[0]","errorMessage":"The font program is not embedded"},
                {"context":"root/document[0]/pages[6](1 0 obj PDPage)/contentStream[1]","errorMessage":null}]},
            {"specification":"ISO 19005-2:2011","clause":"6.6.4","failedChecks":1,"description":"The metadata names the version",
             "checks":[{"context":"root/document[0]/metadata[0]","errorMessage":null}]}]}},
        {"profileName":"PDF/UA-1 validation profile","compliant":true,"details":{"ruleSummaries":[]}}]}]}}"#;

    fn names(standards: &[&str]) -> Vec<String> {
        standards.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn a_vera_pdf_report_gives_each_failed_rule_with_its_pages() {
        let check = vera_pdf_check(VERA_PDF, "1.30.4", &names(&["a-2b", "ua-1"])).unwrap();

        assert_eq!(check.standards, ["a-2b", "ua-1"]);
        assert!(!check.agrees());
        assert_eq!(
            check.findings[0],
            Finding {
                is_warning: false,
                rule: "ISO 19005-2, 6.2.11.4.1".to_owned(),
                message: "The font program is not embedded".to_owned(),
                pages: vec![2, 7],
                place: None,
                count: 3,
            }
        );
        assert_eq!(check.findings[1].message, "The metadata names the version");
        assert_eq!(check.findings[1].pages, [] as [usize; 0]);
    }

    #[test]
    fn a_standard_that_the_file_does_not_claim_is_missing() {
        let text = r#"{"report":{"jobs":[{"validationResult":[
            {"profileName":"PDF/A-1b validation profile","details":{"ruleSummaries":[]}}]}]}}"#;

        let check = vera_pdf_check(text, "1.30.4", &names(&["1.7", "a-2b"])).unwrap();

        assert_eq!(check.missing, ["a-2b"]);
        assert!(!check.agrees());
    }

    #[test]
    fn a_file_that_vera_pdf_cannot_read_does_not_agree() {
        let text = r#"{"report":{"jobs":[{"taskException":{"exceptionMessage":"Couldn't parse stream"}}]}}"#;

        let check = vera_pdf_check(text, "1.30.4", &[]).unwrap();

        assert_eq!(check.findings[0].message, "Couldn't parse stream");
        assert!(!check.agrees());
    }

    #[test]
    fn an_epub_check_report_gives_the_first_place_of_each_fault() {
        let text = r#"A note of Java {
            "messages":[
              {"ID":"RSC-005","severity":"ERROR","message":"Duplicate ID","additionalLocations":2,
               "locations":[{"path":"EPUB/one.xhtml","line":3,"column":9},{"path":"EPUB/two.xhtml","line":4,"column":9}]},
              {"ID":"PKG-003","severity":"FATAL","message":"Unable to read","locations":[{"path":"file.epub","line":-1,"column":-1}]},
              {"ID":"ACC-001","severity":"USAGE","message":"A hint","locations":[]}]}"#;

        let check = epub_check(text, "5.4.0").unwrap();

        assert_eq!(check.findings.len(), 2);
        assert_eq!(check.findings[0].place.as_deref(), Some("EPUB/one.xhtml:3"));
        assert_eq!(check.findings[0].count, 4);
        assert_eq!(
            (&check.findings[1].place, check.findings[1].count),
            (&None, 1)
        );
        assert!(!check.agrees());
    }

    #[test]
    fn a_warning_does_not_change_the_result() {
        let text = r#"{"messages":[{"ID":"OPF-003","severity":"WARNING","message":"An item","locations":[]}]}"#;

        let check = epub_check(text, "5.4.0").unwrap();

        assert!(check.findings[0].is_warning);
        assert!(check.agrees());
    }

    #[test]
    fn text_that_is_not_a_report_gives_nothing() {
        for text in ["", "Error", "{}", "} {"] {
            assert_eq!(vera_pdf_check(text, "1.30.4", &[]), None, "{text}");
            assert_eq!(epub_check(text, "5.4.0"), None, "{text}");
        }
    }

    #[test]
    fn the_build_report_gets_the_newest_check_and_keeps_its_order() {
        let folder = tempfile::tempdir().unwrap();
        let report = folder.path().join("print.report.json");
        fs::write(&report, r#"{"typst":"0.15.1","engine":"built-in"}"#).unwrap();
        let failed = vera_pdf_check(VERA_PDF, "1.30.4", &[]).unwrap();
        let passed = epub_check(r#"{"messages":[]}"#, "5.4.0").unwrap();

        add_check(&report, Path::new("out/book.pdf"), &failed).unwrap();
        add_check(&report, Path::new("out/book.epub"), &passed).unwrap();

        let text = fs::read_to_string(&report).unwrap();
        assert!(text.find("typst") < text.find("engine"), "{text}");
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            value["checks"],
            serde_json::json!([{
                "file": "out/book.epub",
                "agrees": true,
                "program": "EPUBCheck",
                "version": "5.4.0",
                "standards": [],
                "missing": [],
                "findings": [],
            }])
        );
    }
}
