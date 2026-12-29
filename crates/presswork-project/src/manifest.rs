use std::collections::BTreeMap;
use std::ops::{Range, RangeInclusive};
use std::path::{Path, PathBuf};

use presswork_data::Format;
use serde::{Deserialize, Serialize};

use crate::error::{ProfileProblem, ProjectError};
use crate::measure::{Length, PageSize};
use crate::packages::{Place, Repositories, repositories};
use crate::project::is_inside;
use crate::publication::Publication;

pub const MANIFEST: &str = "presswork.toml";
pub const WORD_LIST: &str = "presswork-words.txt";
pub const HOUSE_STYLE: &str = "presswork-style.toml";
pub const PDF_VERSIONS: [&str; 5] = ["1.4", "1.5", "1.6", "1.7", "2.0"];
pub const PDF_ARCHIVES: [&str; 11] = [
    "a-1b", "a-1a", "a-2b", "a-2u", "a-2a", "a-3b", "a-3u", "a-3a", "a-4", "a-4f", "a-4e",
];
pub const PDF_ACCESSIBLE: &str = "ua-1";
pub const PDF_PRINTER: &str = "x-4";
const CORRECTIONS: &str = "typst-corrections";
const PAGES: &str = "pages";
const ROOM_AFTER_ITALICS: &str = "room-after-italics";
const TESTS: &str = "tests";
const BEFORE_EXPORT: &str = "before-export";
const PRINTER_VERSION: &str = "1.6";
const DEFAULT_PPI: u32 = 144;
const RESOLUTIONS: RangeInclusive<u32> = 1..=65_535;
const INK_LIMITS: RangeInclusive<u32> = 100..=400;
const MICROMETERS_PER_POINT: f64 = 25_400.0 / 72.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub name: String,
    pub main: PathBuf,
    pub typst: Option<String>,
    /// Whether the built-in Typst uses the corrections that change pages.
    pub typst_corrections: bool,
    pub pages: PageSettings,
    pub exports: Vec<ExportProfile>,
    pub typeset: TypesetSettings,
    pub source: SourceChecks,
    pub tests: TestSettings,
    pub publication: Publication,
    pub packages: Repositories,
}

/// The names of the source checks that a project changes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SourceChecks {
    #[serde(rename = "ignore")]
    pub ignored: Vec<String>,
    /// The checks that are off without this setting.
    #[serde(rename = "use")]
    pub used: Vec<String>,
}

/// The settings for the Python tests of a project.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct TestSettings {
    /// Whether an export needs tests that pass.
    pub before_export: bool,
}

/// The settings for the look of a page. Each one changes pages, so it is off at first.
/// Only the corrected pages of the built-in Typst use them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct PageSettings {
    /// Whether an italic letter gets room before an upright character that is too close.
    pub room_after_italics: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct TypesetSettings {
    pub baseline_grid: Option<Length>,
    pub baseline_start: Option<Length>,
    pub baseline_from: BaselineFrom,
    pub margins: bool,
    pub widows: bool,
    pub orphans: bool,
    pub stacked_hyphens: u32,
    pub short_last_line: u32,
    pub loose_spacing: u32,
}

/// The edge from which the baseline grid starts on each page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BaselineFrom {
    #[default]
    Page,
    Margin,
}

impl Default for TypesetSettings {
    fn default() -> Self {
        Self {
            baseline_grid: None,
            baseline_start: None,
            baseline_from: BaselineFrom::Page,
            margins: true,
            widows: true,
            orphans: true,
            stacked_hyphens: 3,
            short_last_line: 5,
            loose_spacing: 150,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    #[default]
    Pdf,
    Png,
    Svg,
    Epub,
}

impl ExportFormat {
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Png => "png",
            Self::Svg => "svg",
            Self::Epub => "epub",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct ExportProfile {
    pub name: String,
    #[serde(default)]
    pub format: ExportFormat,
    #[serde(default)]
    pub main: Option<PathBuf>,
    #[serde(default)]
    pub standards: Vec<String>,
    pub output: Option<PathBuf>,
    pub ppi: Option<u32>,
    pub image_ppi: Option<u32>,
    pub page_size: Option<PageSize>,
    pub colors: Option<Colors>,
    #[serde(default)]
    pub bleed: Option<Length>,
    #[serde(default)]
    pub safe_margin: Option<Length>,
    #[serde(default)]
    pub max_ink: Option<u32>,
    #[serde(default)]
    pub icc_profile: Option<PathBuf>,
    #[serde(default)]
    pub cover: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Colors {
    Cmyk,
    Gray,
}

impl ExportProfile {
    #[must_use]
    pub fn named(name: &str, format: ExportFormat) -> Self {
        Self {
            name: name.to_owned(),
            format,
            main: None,
            standards: Vec::new(),
            output: None,
            ppi: None,
            image_ppi: None,
            page_size: None,
            colors: None,
            bleed: None,
            safe_margin: None,
            max_ink: None,
            icc_profile: None,
            cover: None,
        }
    }

    #[must_use]
    pub fn is_for_printer(&self) -> bool {
        self.format == ExportFormat::Pdf && self.standards.iter().any(|name| name == PDF_PRINTER)
    }

    #[must_use]
    pub fn resolution(&self) -> u32 {
        self.ppi.unwrap_or(DEFAULT_PPI)
    }

    #[must_use]
    pub fn page_size_text(&self) -> Option<String> {
        let size = self.page_size?;
        let unit = size.unit.name();
        let one = Length {
            thousandths: 1_000,
            unit: size.unit,
        };
        let micrometers = one.points() * MICROMETERS_PER_POINT;
        let length_text = |length: u32| {
            (0..=5_usize)
                .map(|decimals| format!("{:.decimals$}{unit}", f64::from(length) / micrometers))
                .find(|text| {
                    PageSize::parse(&format!("{text} x {text}"))
                        .is_ok_and(|read| read.width == length)
                })
                .unwrap_or_else(|| format!("{}{unit}", size.unit.format(length)))
        };
        Some(format!(
            "{} x {}",
            length_text(size.width),
            length_text(size.height)
        ))
    }

    #[must_use]
    pub fn problems(&self, others: &[Self], main: &Path) -> Vec<ProfileProblem> {
        let name = self.name.trim();
        let mut problems = Vec::new();
        if name.is_empty() {
            problems.push(ProfileProblem::NoName);
        } else if others.iter().any(|other| other.name.trim() == name) {
            problems.push(ProfileProblem::NameUsed);
        }
        problems.extend(self.output_problem(main));
        if self.main.as_ref().is_some_and(|main| !is_inside(main)) {
            problems.push(ProfileProblem::MainOutside);
        }
        if self.cover.as_ref().is_some_and(|cover| !is_inside(cover)) {
            problems.push(ProfileProblem::CoverOutside);
        }
        if self.format == ExportFormat::Pdf && !standards_agree(&self.standards) {
            problems.push(ProfileProblem::Standards);
        }
        match &self.icc_profile {
            Some(path) if !is_inside(path) => problems.push(ProfileProblem::IccOutside),
            None if self.is_for_printer() => problems.push(ProfileProblem::NoIccProfile),
            _ => {}
        }
        let is_wrong = |ppi: Option<u32>| ppi.is_some_and(|ppi| !RESOLUTIONS.contains(&ppi));
        if self.format == ExportFormat::Png && is_wrong(self.ppi) {
            problems.push(ProfileProblem::Ppi);
        }
        if is_wrong(self.image_ppi) {
            problems.push(ProfileProblem::ImagePpi);
        }
        if self.max_ink.is_some_and(|ink| !INK_LIMITS.contains(&ink)) {
            problems.push(ProfileProblem::Ink);
        }
        problems
    }

    fn output_problem(&self, main: &Path) -> Option<ProfileProblem> {
        let output = self.output.as_ref()?;
        if self.outside(main).is_some() {
            return Some(ProfileProblem::OutputOutside);
        }
        let text = output.to_string_lossy();
        let is_wrong = |character: char| character.is_control() || "<>:\"|?*".contains(character);
        if text.contains(is_wrong) || text.ends_with(['/', '\\']) {
            return Some(ProfileProblem::OutputName);
        }
        output
            .extension()
            .is_none_or(|extension| !extension.eq_ignore_ascii_case(self.format.extension()))
            .then_some(ProfileProblem::OutputExtension)
    }

    #[must_use]
    pub fn outside(&self, main: &Path) -> Option<PathBuf> {
        self.files(main, 1)
            .into_iter()
            .find(|path| !is_inside(path))
    }

    #[must_use]
    pub fn main_in<'a>(&'a self, main: &'a Path) -> &'a Path {
        self.main.as_deref().unwrap_or(main)
    }

    #[must_use]
    pub fn template(&self, main: &Path) -> PathBuf {
        if let Some(output) = &self.output {
            return output.clone();
        }
        let main = self.main_in(main);
        let stem = main.file_stem().map_or_else(
            || "main".to_owned(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        main.with_file_name(match self.format {
            ExportFormat::Pdf => format!("{stem}.pdf"),
            ExportFormat::Png => format!("{stem}-{{p}}.png"),
            ExportFormat::Svg => format!("{stem}-{{p}}.svg"),
            ExportFormat::Epub => format!("{stem}.epub"),
        })
    }

    #[must_use]
    pub fn files(&self, main: &Path, pages: usize) -> Vec<PathBuf> {
        let template = self.template(main);
        if matches!(self.format, ExportFormat::Pdf | ExportFormat::Epub) {
            return vec![template];
        }
        let text = template.to_string_lossy().into_owned();
        let numbered = text.contains("{p}") || text.contains("{0p}");
        if !numbered && pages == 1 {
            return vec![template];
        }
        let text = if numbered { text } else { numbered_name(&text) };
        let width = pages.to_string().len();
        (1..=pages)
            .map(|page| {
                PathBuf::from(
                    text.replace("{0p}", &format!("{page:0width$}"))
                        .replace("{p}", &page.to_string()),
                )
            })
            .collect()
    }
}

/// The usual name of a standard, for example “PDF/A-2b” for `a-2b`.
#[must_use]
pub fn standard_label(name: &str) -> String {
    if name.starts_with(|character: char| character.is_ascii_digit()) {
        return format!("PDF {name}");
    }
    match name.split_once('-') {
        Some((family, version)) => format!("PDF/{}-{version}", family.to_uppercase()),
        None => format!("PDF/{}", name.to_uppercase()),
    }
}

fn among<'a>(standards: &'a [String], names: &[&str]) -> Vec<&'a str> {
    standards
        .iter()
        .map(String::as_str)
        .filter(|standard| names.iter().any(|name| name == standard))
        .collect()
}

fn standards_agree(standards: &[String]) -> bool {
    let version = among(standards, &PDF_VERSIONS);
    let archive = among(standards, &PDF_ARCHIVES);
    let accessible = among(standards, &[PDF_ACCESSIBLE]);
    let printer = among(standards, &[PDF_PRINTER]);
    let counts = [
        version.len(),
        archive.len(),
        accessible.len(),
        printer.len(),
    ];
    if counts.iter().any(|count| *count > 1) || counts.iter().sum::<usize>() != standards.len() {
        return false;
    }
    if !printer.is_empty() {
        return archive.is_empty()
            && accessible.is_empty()
            && version.iter().all(|version| *version == PRINTER_VERSION);
    }
    let archive = archive.first().copied().unwrap_or_default();
    let lowest = if archive.starts_with("a-4") {
        "2.0"
    } else {
        "1.4"
    };
    let highest = if archive.starts_with("a-1") {
        "1.4"
    } else if archive.starts_with("a-2") || archive.starts_with("a-3") || !accessible.is_empty() {
        "1.7"
    } else {
        "2.0"
    };
    lowest <= highest
        && version
            .first()
            .is_none_or(|version| (lowest..=highest).contains(version))
}

fn numbered_name(path: &str) -> String {
    let name_start = path.rfind(['/', '\\']).map_or(0, |separator| separator + 1);
    match path.rfind('.').filter(|dot| *dot > name_start) {
        Some(dot) => format!("{}-{{p}}{}", &path[..dot], &path[dot..]),
        None => format!("{path}-{{p}}"),
    }
}

#[derive(Deserialize)]
struct File {
    project: Section,
    #[serde(default, rename = "export")]
    exports: Vec<ExportProfile>,
    #[serde(default)]
    publication: Publication,
    #[serde(default)]
    pages: PageSettings,
    #[serde(default)]
    typeset: TypesetSettings,
    #[serde(default)]
    source: SourceChecks,
    #[serde(default)]
    tests: TestSettings,
    #[serde(default)]
    packages: BTreeMap<String, Place>,
}

/// An error in the text of a manifest.
#[derive(Debug)]
pub(crate) struct ReadError {
    pub(crate) message: String,
    pub(crate) range: Range<usize>,
}

impl ReadError {
    /// The message with the line of the error. An error about a part that is not there
    /// can have no place.
    fn in_text(self, text: &str) -> ProjectError {
        let before = text.get(..self.range.start).unwrap_or_default();
        ProjectError::InvalidManifest(if self.range.is_empty() {
            self.message
        } else {
            let line = before.matches('\n').count() + 1;
            format!("line {line}, {}", self.message)
        })
    }
}

impl File {
    fn read(text: &str) -> Result<Self, ReadError> {
        let file: Self = toml::from_str(text).map_err(|error| ReadError {
            message: error.message().to_owned(),
            range: error.span().unwrap_or_default(),
        })?;
        let wrong = |key: &str, message: &str| ReadError {
            message: message.to_owned(),
            range: Format::Toml
                .outline(text)
                .entry(&["typeset", key])
                .map_or(0..0, |entry| entry.value.clone()),
        };
        if file
            .typeset
            .baseline_grid
            .is_some_and(|grid| grid.thousandths == 0)
        {
            return Err(wrong(
                "baseline-grid",
                "the baseline-grid in [typeset] must be larger than 0",
            ));
        }
        if file.typeset.loose_spacing < 100 {
            return Err(wrong(
                "loose-spacing",
                "the loose-spacing in [typeset] must be 100 or more",
            ));
        }
        Ok(file)
    }
}

/// The error that stops Presswork from reading the manifest.
pub(crate) fn read_error(text: &str) -> Option<ReadError> {
    File::read(text).err()
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Section {
    name: String,
    #[serde(default = "default_main")]
    main: PathBuf,
    typst: Option<String>,
    #[serde(default = "default_corrections")]
    typst_corrections: bool,
}

fn default_corrections() -> bool {
    true
}

fn default_main() -> PathBuf {
    PathBuf::from("main.typ")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileChange {
    Add(ExportProfile),
    Edit(usize, ExportProfile),
    Remove(usize),
}

impl ProfileChange {
    pub(crate) fn index(&self) -> Option<usize> {
        match self {
            Self::Add(_) => None,
            Self::Edit(index, _) | Self::Remove(index) => Some(*index),
        }
    }

    pub(crate) fn profile(&self) -> Option<&ExportProfile> {
        match self {
            Self::Add(profile) | Self::Edit(_, profile) => Some(profile),
            Self::Remove(_) => None,
        }
    }
}

fn built_in() -> ExportProfile {
    ExportProfile::named("PDF", ExportFormat::Pdf)
}

fn no_export_table() -> ProjectError {
    ProjectError::InvalidManifest("the export profiles must be [[export]] tables".to_owned())
}

pub(crate) fn editable(text: &str) -> Result<toml_edit::DocumentMut, ProjectError> {
    text.parse().map_err(|error: toml_edit::TomlError| {
        ProjectError::InvalidManifest(error.message().to_owned())
    })
}

pub(crate) fn set_value(table: &mut dyn toml_edit::TableLike, key: &str, value: toml_edit::Value) {
    match table.get_mut(key).and_then(toml_edit::Item::as_value_mut) {
        Some(old) => {
            let decor = old.decor().clone();
            *old = value;
            *old.decor_mut() = decor;
        }
        None => {
            table.insert(key, toml_edit::value(value));
        }
    }
}

pub(crate) fn with_profile_change(
    text: &str,
    change: &ProfileChange,
) -> Result<String, ProjectError> {
    let saved = Manifest::parse(text)?.exports;
    match change {
        ProfileChange::Add(profile) if saved.is_empty() => {
            Ok(with_tables(text, &[&built_in(), profile]))
        }
        ProfileChange::Edit(_, profile) if saved.is_empty() => Ok(with_tables(text, &[profile])),
        ProfileChange::Add(profile) => Ok(with_tables(text, &[profile])),
        ProfileChange::Edit(index, profile) => {
            let old = saved.get(*index).ok_or_else(no_export_table)?;
            with_edited_table(text, *index, old, profile)
        }
        ProfileChange::Remove(index) => without_table(text, *index),
    }
}

fn line_end(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

fn with_tables(text: &str, profiles: &[&ExportProfile]) -> String {
    let line_end = line_end(text);
    let mut changed = text.to_owned();
    if !changed.is_empty() && !changed.ends_with('\n') {
        changed.push_str(line_end);
    }
    for profile in profiles {
        let mut table = toml_edit::DocumentMut::new();
        for (key, value) in settings(profile) {
            if let Some(value) = value {
                table.insert(key, toml_edit::value(value));
            }
        }
        let table = format!("\n[[export]]\n{table}");
        changed.push_str(&table.replace('\n', line_end));
    }
    changed
}

fn with_edited_table(
    text: &str,
    index: usize,
    old: &ExportProfile,
    new: &ExportProfile,
) -> Result<String, ProjectError> {
    let mut document = editable(text)?;
    let table = document
        .get_mut("export")
        .and_then(toml_edit::Item::as_array_of_tables_mut)
        .and_then(|tables| tables.get_mut(index))
        .ok_or_else(no_export_table)?;
    for ((key, before), (_, after)) in settings(old).into_iter().zip(settings(new)) {
        let before = before.map(|value| value.to_string());
        if before == after.as_ref().map(ToString::to_string) {
            continue;
        }
        match after {
            Some(value) => set_value(table, key, value),
            None => {
                table.remove(key);
            }
        }
    }
    Ok(document.to_string().replace('\n', line_end(text)))
}

fn line_start(text: &str, offset: usize) -> usize {
    text[..offset].rfind('\n').map_or(0, |end| end + 1)
}

fn without_table(text: &str, index: usize) -> Result<String, ProjectError> {
    let document = toml_edit::Document::parse(text)
        .map_err(|error| ProjectError::InvalidManifest(error.message().to_owned()))?;
    let table = document
        .get("export")
        .and_then(toml_edit::Item::as_array_of_tables)
        .and_then(|tables| tables.get(index))
        .ok_or_else(no_export_table)?;
    let header = table.span().ok_or_else(no_export_table)?;
    let last = table
        .iter()
        .filter_map(|(_, item)| item.span())
        .map(|span| span.end)
        .fold(header.end, usize::max);
    let mut start = line_start(text, header.start);
    while start > 0 {
        let above = line_start(text, start - 1);
        if !text[above..start].trim_start().starts_with('#') {
            break;
        }
        start = above;
    }
    let end = text[last..]
        .find('\n')
        .map_or(text.len(), |end| last + end + 1);
    let (before, after) = (&text[..start], &text[end..]);
    let line_end = line_end(text);
    if after.trim().is_empty() {
        return Ok(format!("{}{line_end}", before.trim_end()));
    }
    Ok(format!(
        "{before}{}",
        after.strip_prefix(line_end).unwrap_or(after)
    ))
}

fn settings(profile: &ExportProfile) -> [(&'static str, Option<toml_edit::Value>); 14] {
    let string = |text: &str| toml_edit::Value::from(text);
    let number = |number: u32| toml_edit::Value::from(i64::from(number));
    let format = profile.format;
    let standards: toml_edit::Array = profile.standards.iter().collect();
    let written = |path: &Option<PathBuf>| {
        path.as_ref()
            .map(|path| path.to_string_lossy().replace('\\', "/"))
    };
    let main = written(&profile.main);
    let (output, cover) = (written(&profile.output), written(&profile.cover));
    let icc_profile = written(&profile.icc_profile);
    let colors = profile.colors.map(|colors| match colors {
        Colors::Cmyk => "cmyk",
        Colors::Gray => "gray",
    });
    [
        ("name", Some(string(&profile.name))),
        (
            "format",
            (format != ExportFormat::Pdf).then(|| string(format.extension())),
        ),
        (
            "standards",
            (!profile.standards.is_empty()).then(|| toml_edit::Value::from(standards)),
        ),
        ("main", main.as_deref().map(string)),
        ("output", output.as_deref().map(string)),
        ("ppi", profile.ppi.map(number)),
        ("image-ppi", profile.image_ppi.map(number)),
        ("page-size", profile.page_size_text().as_deref().map(string)),
        ("colors", colors.map(string)),
        (
            "bleed",
            profile.bleed.map(|bleed| string(&bleed.to_string())),
        ),
        (
            "safe-margin",
            profile
                .safe_margin
                .map(|margin| string(&margin.to_string())),
        ),
        ("max-ink", profile.max_ink.map(number)),
        ("icc-profile", icc_profile.as_deref().map(string)),
        ("cover", cover.as_deref().map(string)),
    ]
}

pub(crate) fn with_pin(text: &str, pin: &str, corrections: bool) -> Result<String, ProjectError> {
    let mut document = editable(text)?;
    let project = document
        .get_mut("project")
        .and_then(toml_edit::Item::as_table_like_mut)
        .ok_or_else(|| ProjectError::InvalidManifest("missing [project] table".to_owned()))?;
    set_value(project, "typst", pin.into());
    if corrections {
        project.remove(CORRECTIONS);
    } else {
        set_value(project, CORRECTIONS, false.into());
    }
    Ok(document.to_string())
}

pub(crate) fn with_room_after_italics(text: &str, on: bool) -> Result<String, ProjectError> {
    with_choice(text, PAGES, ROOM_AFTER_ITALICS, on)
}

pub(crate) fn with_tests_before_export(text: &str, on: bool) -> Result<String, ProjectError> {
    with_choice(text, TESTS, BEFORE_EXPORT, on)
}

/// Writes a setting that is off at first. If it is off, the text does not have it.
fn with_choice(text: &str, name: &str, key: &str, on: bool) -> Result<String, ProjectError> {
    let mut document = editable(text)?;
    let table = document
        .entry(name)
        .or_insert_with(toml_edit::table)
        .as_table_like_mut()
        .ok_or_else(|| ProjectError::InvalidManifest(format!("the table [{name}]")))?;
    if on {
        set_value(table, key, true.into());
    } else {
        table.remove(key);
    }
    if table.is_empty() {
        document.remove(name);
    }
    Ok(document.to_string())
}

pub(crate) fn with_ignored_check(text: &str, name: &str) -> Result<String, ProjectError> {
    let invalid = || ProjectError::InvalidManifest("the ignore list in [source]".to_owned());
    let mut document = editable(text)?;
    let source = document
        .entry("source")
        .or_insert_with(toml_edit::table)
        .as_table_like_mut()
        .ok_or_else(invalid)?;
    if let Some(used) = source
        .get_mut("use")
        .and_then(toml_edit::Item::as_array_mut)
    {
        let before = used.len();
        used.retain(|known| known.as_str() != Some(name));
        if used.len() < before {
            return Ok(document.to_string());
        }
    }
    let ignore = source
        .entry("ignore")
        .or_insert_with(|| toml_edit::value(toml_edit::Array::new()))
        .as_array_mut()
        .ok_or_else(invalid)?;
    if !ignore.iter().any(|known| known.as_str() == Some(name)) {
        ignore.push(name);
    }
    Ok(document.to_string())
}

impl Manifest {
    #[must_use]
    pub fn export_profiles(&self) -> Vec<ExportProfile> {
        if self.exports.is_empty() {
            return vec![built_in()];
        }
        self.exports.clone()
    }

    pub fn parse(text: &str) -> Result<Self, ProjectError> {
        let file = File::read(text).map_err(|error| error.in_text(text))?;
        Ok(Self {
            name: file.project.name,
            main: file.project.main,
            typst: file.project.typst,
            typst_corrections: file.project.typst_corrections,
            pages: file.pages,
            exports: file.exports,
            typeset: file.typeset,
            source: file.source,
            tests: file.tests,
            publication: file.publication,
            packages: repositories(file.packages),
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use serde::de::Error as _;
    use serde::de::value::Error;
    use serde::{Deserializer, forward_to_deserialize_any};

    use super::*;
    use crate::measure::Length;

    /// Reads only the names of the fields of a type.
    struct Fields<'a>(&'a mut &'static [&'static str]);

    impl<'de> Deserializer<'de> for Fields<'_> {
        type Error = Error;

        fn deserialize_struct<V: serde::de::Visitor<'de>>(
            self,
            _: &'static str,
            fields: &'static [&'static str],
            _: V,
        ) -> Result<V::Value, Error> {
            *self.0 = fields;
            Err(Error::custom("only the names"))
        }

        fn deserialize_any<V: serde::de::Visitor<'de>>(self, _: V) -> Result<V::Value, Error> {
            Err(Error::custom("not a table"))
        }

        forward_to_deserialize_any! {
            bool i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 char str string bytes byte_buf option unit
            unit_struct newtype_struct seq tuple tuple_struct map enum identifier ignored_any
        }
    }

    fn fields<T: for<'de> Deserialize<'de>>() -> &'static [&'static str] {
        let mut fields: &[&str] = &[];
        assert!(T::deserialize(Fields(&mut fields)).is_err());
        fields
    }

    /// The names of the tables that a manifest can have, with their fields.
    pub(crate) fn fields_of_tables() -> Vec<(&'static str, &'static [&'static str])> {
        fields::<File>()
            .iter()
            .map(|table| {
                let fields = match *table {
                    "project" => fields::<Section>(),
                    "export" => fields::<ExportProfile>(),
                    "publication" => fields::<Publication>(),
                    "pages" => fields::<PageSettings>(),
                    "typeset" => fields::<TypesetSettings>(),
                    "source" => fields::<SourceChecks>(),
                    "tests" => fields::<TestSettings>(),
                    "packages" => &[presswork_data::ANY_NAME],
                    _ => &[],
                };
                (*table, fields)
            })
            .collect()
    }

    #[test]
    fn a_manifest_gives_the_name_the_main_file_and_the_pin() {
        let manifest = Manifest::parse(
            "[project]\nname = \"The Book\"\nmain = \"book.typ\"\ntypst = \"0.15\"\n",
        )
        .unwrap();

        assert_eq!(
            manifest,
            Manifest {
                name: "The Book".to_owned(),
                main: PathBuf::from("book.typ"),
                typst: Some("0.15".to_owned()),
                typst_corrections: true,
                pages: PageSettings::default(),
                exports: Vec::new(),
                typeset: TypesetSettings::default(),
                source: SourceChecks::default(),
                tests: TestSettings::default(),
                publication: Publication::default(),
                packages: Repositories::default(),
            }
        );
    }

    #[test]
    fn the_source_table_gives_the_ignored_checks() {
        let text = "[project]\nname = \"A\"\n\n[source]\nignore = [\"unused-figure\", \"later\"]\n";
        assert_eq!(
            Manifest::parse(text).unwrap().source.ignored,
            ["unused-figure", "later"]
        );
    }

    #[test]
    fn an_ignored_check_goes_into_the_source_table_one_time() {
        let text = "[project]\nname = \"A\" # ours\n";

        let one = with_ignored_check(text, "unused-figure").unwrap();
        let two = with_ignored_check(&one, "unused-import").unwrap();
        let again = with_ignored_check(&two, "unused-import").unwrap();

        assert!(two.starts_with(text));
        assert_eq!(
            Manifest::parse(&two).unwrap().source.ignored,
            ["unused-figure", "unused-import"]
        );
        assert_eq!(again, two);
    }

    #[test]
    fn a_check_that_the_project_turned_on_goes_out_of_its_list() {
        let text = "[project]\nname = \"A\"\n\n[source]\nuse = [\"manual-layout\", \"later\"]\n";

        let changed = with_ignored_check(text, "manual-layout").unwrap();

        let source = Manifest::parse(&changed).unwrap().source;
        assert_eq!(source.used, ["later"]);
        assert_eq!(source.ignored, [""; 0]);
    }

    #[test]
    fn an_ignore_list_that_is_not_a_list_refuses_the_change() {
        let text = "[project]\nname = \"A\"\n\n[source]\nignore = 1\n";
        assert!(with_ignored_check(text, "unused-figure").is_err());
        assert!(with_ignored_check("source = 1\n", "unused-figure").is_err());
    }

    #[test]
    fn the_typeset_table_gives_the_baseline_grid() {
        let manifest = Manifest::parse(
            "[project]\nname = \"Book\"\n\n[typeset]\nbaseline-grid = \"13pt\"\nbaseline-start = \"30mm\"\nbaseline-from = \"margin\"\n",
        )
        .unwrap();

        assert_eq!(
            manifest.typeset,
            TypesetSettings {
                baseline_grid: Some(Length::parse("13pt").unwrap()),
                baseline_start: Some(Length::parse("30mm").unwrap()),
                baseline_from: BaselineFrom::Margin,
                ..TypesetSettings::default()
            }
        );
    }

    #[test]
    fn the_typeset_table_gives_the_limits_of_the_qa_report() {
        let manifest = Manifest::parse(
            "[project]\nname = \"Book\"\n\n[typeset]\nmargins = false\nwidows = false\norphans = false\n\
             stacked-hyphens = 2\nshort-last-line = 8\nloose-spacing = 180\n",
        )
        .unwrap();

        assert_eq!(
            manifest.typeset,
            TypesetSettings {
                margins: false,
                widows: false,
                orphans: false,
                stacked_hyphens: 2,
                short_last_line: 8,
                loose_spacing: 180,
                ..TypesetSettings::default()
            }
        );
    }

    #[test]
    fn the_limits_of_the_qa_report_have_defaults() {
        let settings =
            Manifest::parse("[project]\nname = \"Book\"\n\n[typeset]\nbaseline-grid = \"12pt\"\n")
                .unwrap()
                .typeset;

        assert!(settings.widows && settings.orphans && settings.margins);
        assert_eq!(
            (
                settings.stacked_hyphens,
                settings.short_last_line,
                settings.loose_spacing
            ),
            (3, 5, 150)
        );
        assert_eq!(
            TypesetSettings::default(),
            TypesetSettings {
                baseline_grid: None,
                ..settings
            }
        );
    }

    #[test]
    fn a_loose_spacing_below_one_hundred_percent_is_not_valid() {
        let error =
            Manifest::parse("[project]\nname = \"Book\"\n\n[typeset]\nloose-spacing = 90\n")
                .unwrap_err();

        assert!(
            matches!(&error, ProjectError::InvalidManifest(message) if message.contains("loose-spacing")),
            "{error:?}"
        );
    }

    #[test]
    fn without_a_typeset_table_there_is_no_baseline_grid() {
        let manifest = Manifest::parse("[project]\nname = \"Book\"\n").unwrap();

        assert_eq!(manifest.typeset, TypesetSettings::default());
    }

    #[test]
    fn a_baseline_grid_of_zero_is_not_valid() {
        let error =
            Manifest::parse("[project]\nname = \"Book\"\n\n[typeset]\nbaseline-grid = \"0pt\"\n")
                .unwrap_err();

        assert!(
            matches!(&error, ProjectError::InvalidManifest(message) if message.contains("baseline-grid")),
            "{error:?}"
        );
    }

    #[test]
    fn the_main_file_is_main_typ_by_default() {
        let manifest = Manifest::parse("[project]\nname = \"Notes\"\n").unwrap();

        assert_eq!(manifest.main, PathBuf::from("main.typ"));
        assert_eq!(manifest.typst, None);
    }

    #[test]
    fn unknown_keys_are_permitted_for_later_versions() {
        let text = "[project]\nname = \"Notes\"\nfuture = 1\n\n[[export]]\nname = \"print\"\n";

        assert!(Manifest::parse(text).is_ok());
    }

    #[test]
    fn a_pin_goes_into_the_project_table() {
        let text = with_pin("[project]\nname = \"Notes\"\n", "0.14", true).unwrap();

        assert_eq!(
            Manifest::parse(&text).unwrap().typst.as_deref(),
            Some("0.14")
        );
    }

    #[test]
    fn a_new_pin_keeps_the_comments_and_the_layout() {
        let text = "# The field notes\n[project]\nname = \"Notes\"  # short name\ntypst = \"0.13\"  # for the printer\n\n[[export]]\nname = \"print\"\n";

        assert_eq!(
            with_pin(text, "0.14", true).unwrap(),
            "# The field notes\n[project]\nname = \"Notes\"  # short name\ntypst = \"0.14\"  # for the printer\n\n[[export]]\nname = \"print\"\n"
        );
    }

    #[test]
    fn the_room_after_italics_is_off_until_the_project_selects_it() {
        let text = "[project]\nname = \"Notes\"\n";
        assert!(!Manifest::parse(text).unwrap().pages.room_after_italics);

        let on = with_room_after_italics(text, true).unwrap();

        assert!(on.contains("[pages]\nroom-after-italics = true\n"));
        assert!(Manifest::parse(&on).unwrap().pages.room_after_italics);
    }

    #[test]
    fn no_room_after_italics_leaves_no_empty_table() {
        let text = "[project]\nname = \"Notes\"\n";
        let on = with_room_after_italics(text, true).unwrap();

        assert_eq!(with_room_after_italics(&on, false).unwrap(), text);
    }

    #[test]
    fn a_project_can_need_its_tests_before_an_export() {
        let text = "[project]\nname = \"Notes\"\n";
        assert!(!Manifest::parse(text).unwrap().tests.before_export);

        let on = with_tests_before_export(text, true).unwrap();

        assert!(on.contains("[tests]\nbefore-export = true\n"));
        assert!(Manifest::parse(&on).unwrap().tests.before_export);
        assert_eq!(with_tests_before_export(&on, false).unwrap(), text);
    }

    #[test]
    fn the_official_pages_are_a_choice_of_the_project() {
        let text = "[project]\nname = \"Notes\"\n";
        assert!(Manifest::parse(text).unwrap().typst_corrections);

        let official = with_pin(text, "=0.15.1", false).unwrap();

        assert!(official.contains("typst-corrections = false"));
        assert!(!Manifest::parse(&official).unwrap().typst_corrections);
    }

    #[test]
    fn a_pin_with_the_corrections_removes_the_choice_of_the_official_pages() {
        let text = "[project]\nname = \"Notes\"\ntypst-corrections = false\n";

        let corrected = with_pin(text, "=0.15.1", true).unwrap();

        assert!(!corrected.contains("typst-corrections"));
        assert!(Manifest::parse(&corrected).unwrap().typst_corrections);
    }

    #[test]
    fn a_pin_needs_a_project_table() {
        let error = with_pin("name = \"Notes\"\n", "0.14", true).unwrap_err();

        assert!(matches!(error, ProjectError::InvalidManifest(_)));
    }

    #[test]
    fn export_profiles_come_from_the_export_tables() {
        let manifest = Manifest::parse(
            "[project]\nname = \"Book\"\n\n\
             [[export]]\nname = \"print\"\nstandards = [\"a-2b\"]\noutput = \"out/book.pdf\"\nimage-ppi = 300\n\n\
             [[export]]\nname = \"screen\"\nformat = \"png\"\nppi = 144\n",
        )
        .unwrap();

        assert_eq!(
            manifest.exports,
            [
                ExportProfile {
                    name: "print".to_owned(),
                    format: ExportFormat::Pdf,
                    main: None,
                    standards: vec!["a-2b".to_owned()],
                    output: Some(PathBuf::from("out/book.pdf")),
                    ppi: None,
                    image_ppi: Some(300),
                    page_size: None,
                    colors: None,
                    bleed: None,
                    safe_margin: None,
                    max_ink: None,
                    icc_profile: None,
                    cover: None,
                },
                ExportProfile {
                    name: "screen".to_owned(),
                    format: ExportFormat::Png,
                    main: None,
                    standards: Vec::new(),
                    output: None,
                    ppi: Some(144),
                    image_ppi: None,
                    page_size: None,
                    colors: None,
                    bleed: None,
                    safe_margin: None,
                    max_ink: None,
                    icc_profile: None,
                    cover: None,
                },
            ]
        );
    }

    const COMMENTED: &str = "# The field notes\n[project]\nname = \"Notes\"  # short name\n\n\
        # All the exports\n\n# For the printer\n[[export]]\nname = \"print\"  # offset\n\
        colors = \"cmyk\"  # no RGB\nfuture = 1\n\n[typeset]\nwidows = false\n\n\
        # For the web\n[[export]]\nname = \"screen\"\nstandards = [\n  \"ua-1\", # accessible\n]\n\n\
        # The end\n";

    fn profile(text: &str, index: usize) -> ExportProfile {
        Manifest::parse(text).unwrap().exports[index].clone()
    }

    #[test]
    fn a_new_profile_goes_after_the_content_of_the_manifest() {
        let pages = ExportProfile {
            output: Some(PathBuf::from("out/page-{0p}.png")),
            ppi: Some(300),
            ..ExportProfile::named("pages", ExportFormat::Png)
        };

        let text = with_profile_change(COMMENTED, &ProfileChange::Add(pages.clone())).unwrap();

        assert_eq!(
            text,
            format!(
                "{COMMENTED}\n[[export]]\nname = \"pages\"\nformat = \"png\"\noutput = \"out/page-{{0p}}.png\"\nppi = 300\n"
            )
        );
        assert_eq!(profile(&text, 2), pages);
    }

    #[test]
    fn a_profile_keeps_each_setting_in_the_manifest() {
        let full = ExportProfile {
            standards: vec!["a-2b".to_owned(), "ua-1".to_owned()],
            output: Some(PathBuf::from("out/book.pdf")),
            image_ppi: Some(300),
            page_size: Some(PageSize::parse("5.875in x 9in").unwrap()),
            colors: Some(Colors::Cmyk),
            ..ExportProfile::named("The \"last\" proof", ExportFormat::Pdf)
        };

        let text = with_profile_change(
            "[project]\nname = \"A\"\n\n[[export]]\nname = \"a\"",
            &ProfileChange::Add(full.clone()),
        )
        .unwrap();

        assert_eq!(profile(&text, 1), full);
        assert!(text.contains("page-size = \"5.875in x 9in\""), "{text}");
    }

    #[test]
    fn the_first_new_profile_keeps_the_built_in_profile() {
        let text = with_profile_change(
            "[project]\nname = \"A\"\n",
            &ProfileChange::Add(ExportProfile::named("print", ExportFormat::Pdf)),
        )
        .unwrap();

        assert_eq!(
            text,
            "[project]\nname = \"A\"\n\n[[export]]\nname = \"PDF\"\n\n[[export]]\nname = \"print\"\n"
        );
    }

    #[test]
    fn an_edit_of_the_built_in_profile_writes_one_table() {
        let text = with_profile_change(
            "[project]\nname = \"A\"\n",
            &ProfileChange::Edit(0, ExportProfile::named("print", ExportFormat::Pdf)),
        )
        .unwrap();

        assert_eq!(
            text,
            "[project]\nname = \"A\"\n\n[[export]]\nname = \"print\"\n"
        );
    }

    #[test]
    fn an_edit_changes_only_its_values_and_keeps_the_comments() {
        let mut print = profile(COMMENTED, 0);
        print.name = "press".to_owned();
        print.colors = Some(Colors::Gray);
        print.image_ppi = Some(300);

        let text = with_profile_change(COMMENTED, &ProfileChange::Edit(0, print)).unwrap();

        assert_eq!(
            text,
            COMMENTED
                .replace("\"print\"", "\"press\"")
                .replace("\"cmyk\"", "\"gray\"")
                .replace("future = 1\n", "future = 1\nimage-ppi = 300\n")
        );
    }

    #[test]
    fn an_edit_removes_the_values_that_go_back_to_the_default() {
        let mut print = profile(COMMENTED, 0);
        print.colors = None;

        let text = with_profile_change(COMMENTED, &ProfileChange::Edit(0, print)).unwrap();

        assert_eq!(text, COMMENTED.replace("colors = \"cmyk\"  # no RGB\n", ""));
    }

    #[test]
    fn an_edit_without_a_change_keeps_the_text() {
        for index in [0, 1] {
            let same = ProfileChange::Edit(index, profile(COMMENTED, index));

            assert_eq!(with_profile_change(COMMENTED, &same).unwrap(), COMMENTED);
        }
    }

    #[test]
    fn a_removed_profile_takes_only_its_own_comment() {
        assert_eq!(
            with_profile_change(COMMENTED, &ProfileChange::Remove(0)).unwrap(),
            COMMENTED.replace(
                "# For the printer\n[[export]]\nname = \"print\"  # offset\n\
                 colors = \"cmyk\"  # no RGB\nfuture = 1\n\n",
                ""
            )
        );
        assert_eq!(
            with_profile_change(COMMENTED, &ProfileChange::Remove(1)).unwrap(),
            COMMENTED.replace(
                "# For the web\n[[export]]\nname = \"screen\"\nstandards = [\n  \"ua-1\", # accessible\n]\n\n",
                ""
            )
        );
    }

    #[test]
    fn the_last_profile_goes_away_without_an_empty_line_at_the_end() {
        let text = "[project]\nname = \"A\"\n\n[[export]]\nname = \"print\"\n";

        assert_eq!(
            with_profile_change(text, &ProfileChange::Remove(0)).unwrap(),
            "[project]\nname = \"A\"\n"
        );
    }

    #[test]
    fn a_profile_at_the_edges_of_the_manifest_goes_in_and_out() {
        let add = ProfileChange::Add(ExportProfile::named("web", ExportFormat::Pdf));
        assert_eq!(
            with_profile_change(
                "[project]\nname = \"A\"\n\n[[export]]\nname = \"print\"",
                &add
            )
            .unwrap(),
            "[project]\nname = \"A\"\n\n[[export]]\nname = \"print\"\n\n[[export]]\nname = \"web\"\n"
        );

        let first = "# For the printer\n[[export]]\nname = \"print\"\n\n[project]\nname = \"A\"\n";
        assert_eq!(
            with_profile_change(first, &ProfileChange::Remove(0)).unwrap(),
            "[project]\nname = \"A\"\n"
        );
    }

    #[test]
    fn a_change_keeps_the_line_ends_of_windows() {
        let text = COMMENTED.replace('\n', "\r\n");
        let mut screen = profile(COMMENTED, 1);
        screen.name = "web".to_owned();
        for change in [
            ProfileChange::Add(ExportProfile::named("pages", ExportFormat::Svg)),
            ProfileChange::Edit(1, screen),
            ProfileChange::Remove(0),
        ] {
            assert_eq!(
                with_profile_change(&text, &change).unwrap(),
                with_profile_change(COMMENTED, &change)
                    .unwrap()
                    .replace('\n', "\r\n")
            );
        }
    }

    #[test]
    fn profiles_in_a_list_on_one_line_stay_as_they_are() {
        let text = "export = [{ name = \"print\" }]\n\n[project]\nname = \"A\"\n";
        let print = ExportProfile::named("press", ExportFormat::Pdf);

        for change in [ProfileChange::Edit(0, print), ProfileChange::Remove(0)] {
            assert!(matches!(
                with_profile_change(text, &change),
                Err(ProjectError::InvalidManifest(_))
            ));
        }
    }

    #[test]
    fn a_profile_tells_each_value_that_is_not_valid() {
        let main = Path::new("main.typ");
        let others = [ExportProfile::named("print", ExportFormat::Pdf)];
        let problems = |change: fn(&mut ExportProfile)| {
            let mut profile = ExportProfile::named("screen", ExportFormat::Png);
            change(&mut profile);
            profile.problems(&others, main)
        };

        assert_eq!(problems(|_| {}).len(), 0);
        assert_eq!(
            problems(|profile| profile.name = " ".to_owned()),
            [ProfileProblem::NoName]
        );
        assert_eq!(
            problems(|profile| profile.name = "print ".to_owned()),
            [ProfileProblem::NameUsed]
        );
        assert_eq!(
            problems(|profile| profile.ppi = Some(0)),
            [ProfileProblem::Ppi]
        );
        assert_eq!(
            problems(|profile| profile.image_ppi = Some(70_000)),
            [ProfileProblem::ImagePpi]
        );
        let unknown = vec!["x-9".to_owned()];
        for (format, found) in [
            (ExportFormat::Pdf, vec![ProfileProblem::Standards]),
            (ExportFormat::Svg, Vec::new()),
        ] {
            let profile = ExportProfile {
                standards: unknown.clone(),
                ..ExportProfile::named("screen", format)
            };
            assert_eq!(profile.problems(&others, main), found, "{format:?}");
        }
    }

    #[test]
    fn an_output_path_must_be_a_file_of_the_format_in_the_project_folder() {
        let problem = |output: &str| {
            let profile = ExportProfile {
                output: Some(PathBuf::from(output)),
                ..ExportProfile::named("print", ExportFormat::Pdf)
            };
            profile.output_problem(Path::new("main.typ"))
        };

        assert_eq!(problem("out/book.pdf"), None);
        assert_eq!(problem("out/Book.PDF"), None);
        assert_eq!(problem("../book.pdf"), Some(ProfileProblem::OutputOutside));
        assert_eq!(problem("out/book?.pdf"), Some(ProfileProblem::OutputName));
        assert_eq!(problem("out/"), Some(ProfileProblem::OutputName));
        assert_eq!(problem("main.typ"), Some(ProfileProblem::OutputExtension));
        assert_eq!(problem("book"), Some(ProfileProblem::OutputExtension));
    }

    #[test]
    fn standards_have_the_names_of_the_standards() {
        assert_eq!(standard_label("a-2b"), "PDF/A-2b");
        assert_eq!(standard_label("ua-1"), "PDF/UA-1");
        assert_eq!(standard_label("1.7"), "PDF 1.7");
    }

    #[test]
    fn pdf_standards_agree_as_in_the_export() {
        let agree = |names: &[&str]| {
            let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
            standards_agree(&names)
        };

        let good: [&[&str]; 8] = [
            &[],
            &["2.0"],
            &["a-2b", "ua-1"],
            &["1.4", "a-1b"],
            &["1.7", "a-3u", "ua-1"],
            &["2.0", "a-4"],
            &["x-4"],
            &["1.6", "x-4"],
        ];
        let wrong: [&[&str]; 12] = [
            &["2.0", "a-2b"],
            &["2.0", "a-3b"],
            &["x-9"],
            &["a-2b", "a-3b"],
            &["1.4", "1.7"],
            &["1.7", "a-1b"],
            &["1.7", "a-4"],
            &["a-4", "ua-1"],
            &["2.0", "ua-1"],
            &["1.7", "x-4"],
            &["x-4", "a-2b"],
            &["x-4", "ua-1"],
        ];
        for names in good {
            assert!(agree(names), "{names:?}");
        }
        for names in wrong {
            assert!(!agree(names), "{names:?}");
        }
    }

    #[test]
    fn an_unknown_export_format_is_not_valid() {
        let error = Manifest::parse(
            "[project]\nname = \"Book\"\n\n[[export]]\nname = \"x\"\nformat = \"doc\"\n",
        )
        .unwrap_err();

        assert!(matches!(error, ProjectError::InvalidManifest(_)));
    }

    #[test]
    fn the_output_follows_the_main_file_by_default() {
        let pdf = ExportProfile::named("PDF", ExportFormat::Pdf);
        let png = ExportProfile::named("Images", ExportFormat::Png);
        let main = Path::new("chapters/book.typ");

        assert_eq!(pdf.files(main, 1), [PathBuf::from("chapters/book.pdf")]);
        assert_eq!(
            png.files(main, 2),
            [
                PathBuf::from("chapters/book-1.png"),
                PathBuf::from("chapters/book-2.png")
            ]
        );
    }

    #[test]
    fn an_epub_profile_has_one_file_and_a_cover() {
        let manifest = Manifest::parse(
            "[project]\nname = \"Book\"\n\n[[export]]\nname = \"reader\"\nformat = \"epub\"\ncover = \"art/cover.png\"\n",
        )
        .unwrap();
        let mut profile = manifest.export_profiles().remove(0);

        assert_eq!(profile.format, ExportFormat::Epub);
        assert_eq!(profile.cover, Some(PathBuf::from("art/cover.png")));
        assert_eq!(
            profile.files(Path::new("main.typ"), 12),
            [PathBuf::from("main.epub")]
        );
        assert_eq!(profile.problems(&[], Path::new("main.typ")), []);
        let (key, _) = settings(&profile).into_iter().next_back().unwrap();
        assert_eq!(key, "cover");

        profile.cover = Some(PathBuf::from("../cover.png"));
        assert_eq!(
            profile.problems(&[], Path::new("main.typ")),
            [ProfileProblem::CoverOutside]
        );
    }

    #[test]
    fn a_profile_for_a_printer_needs_an_icc_profile_in_the_project() {
        let text = "[project]\nname = \"Book\"\n\n[[export]]\nname = \"print\"\nstandards = [\"x-4\"]\nicc-profile = \"print/coated.icc\"\n";
        let mut profile = profile(text, 0);
        let main = Path::new("main.typ");

        assert!(profile.is_for_printer());
        assert_eq!(profile.icc_profile, Some(PathBuf::from("print/coated.icc")));
        assert_eq!(profile.problems(&[], main), []);
        assert!(settings(&profile).iter().any(|(key, value)| {
            *key == "icc-profile"
                && value.as_ref().and_then(toml_edit::Value::as_str) == Some("print/coated.icc")
        }));

        profile.icc_profile = Some(PathBuf::from("../coated.icc"));
        assert_eq!(profile.problems(&[], main), [ProfileProblem::IccOutside]);

        profile.icc_profile = None;
        assert_eq!(profile.problems(&[], main), [ProfileProblem::NoIccProfile]);

        profile.format = ExportFormat::Png;
        assert_eq!(profile.problems(&[], main), []);
    }

    #[test]
    fn an_export_table_can_name_a_different_document() {
        let text = "[project]\nname = \"Book\"\n\n[[export]]\nname = \"cover\"\nmain = \"art/cover.typ\"\n";
        let mut profile = profile(text, 0);

        assert_eq!(
            profile.main_in(Path::new("main.typ")),
            Path::new("art/cover.typ")
        );
        assert_eq!(
            profile.files(Path::new("main.typ"), 1),
            [PathBuf::from("art").join("cover.pdf")]
        );
        assert_eq!(profile.problems(&[], Path::new("main.typ")), []);
        assert!(settings(&profile).iter().any(|(key, value)| {
            *key == "main"
                && value.as_ref().and_then(toml_edit::Value::as_str) == Some("art/cover.typ")
        }));

        profile.main = Some(PathBuf::from("../cover.typ"));
        assert!(
            profile
                .problems(&[], Path::new("main.typ"))
                .contains(&ProfileProblem::MainOutside)
        );
    }

    #[test]
    fn export_tables_take_the_ink_and_the_safe_margin() {
        let text = "[project]\nname = \"Book\"\n\n[[export]]\nname = \"print\"\nsafe-margin = \"0.5in\"\nmax-ink = 240\n";
        let mut profile = profile(text, 0);

        assert_eq!(profile.safe_margin, Some(Length::parse("0.5in").unwrap()));
        assert_eq!(profile.max_ink, Some(240));
        let written: Vec<&str> = settings(&profile)
            .into_iter()
            .filter_map(|(key, value)| value.map(|_| key))
            .collect();
        assert_eq!(written, ["name", "safe-margin", "max-ink"]);
        assert_eq!(profile.problems(&[], Path::new("main.typ")), []);

        profile.max_ink = Some(40);
        assert_eq!(
            profile.problems(&[], Path::new("main.typ")),
            [ProfileProblem::Ink]
        );
    }

    #[test]
    fn export_tables_take_the_bleed() {
        let profile = profile(
            "[project]\nname = \"Book\"\n\n[[export]]\nname = \"print\"\nbleed = \"3mm\"\n",
            0,
        );

        assert_eq!(profile.bleed, Some(Length::parse("3mm").unwrap()));
        let settings = settings(&profile);
        let (_, value) = settings.iter().find(|(key, _)| *key == "bleed").unwrap();
        assert_eq!(
            value.as_ref().and_then(toml_edit::Value::as_str),
            Some("3mm")
        );
    }

    #[test]
    fn export_tables_take_the_page_size_and_the_colors() {
        let manifest = Manifest::parse(
            "[project]\nname = \"Book\"\n\n\
             [[export]]\nname = \"print\"\npage-size = \"148mm x 210mm\"\ncolors = \"cmyk\"\n",
        )
        .unwrap();

        let profile = &manifest.exports[0];
        assert_eq!(profile.page_size.map(|size| size.width), Some(148_000));
        assert_eq!(profile.colors, Some(Colors::Cmyk));
    }

    #[test]
    fn a_wrong_page_size_or_color_rule_is_not_valid() {
        for table in ["page-size = \"a5\"", "colors = \"rgb\""] {
            let result = Manifest::parse(&format!(
                "[project]\nname = \"Book\"\n\n[[export]]\nname = \"print\"\n{table}\n"
            ));

            assert!(
                matches!(result, Err(ProjectError::InvalidManifest(_))),
                "{table}"
            );
        }
    }

    #[test]
    fn a_manifest_without_export_tables_gives_one_pdf_profile() {
        let manifest = Manifest::parse("[project]\nname = \"Notes\"\n").unwrap();

        assert_eq!(
            manifest.export_profiles(),
            [ExportProfile::named("PDF", ExportFormat::Pdf)]
        );
    }

    #[test]
    fn export_tables_replace_the_pdf_profile() {
        let manifest =
            Manifest::parse("[project]\nname = \"Notes\"\n\n[[export]]\nname = \"print\"\n")
                .unwrap();

        assert_eq!(
            manifest.export_profiles(),
            [ExportProfile::named("print", ExportFormat::Pdf)]
        );
    }

    #[test]
    fn an_output_outside_the_project_folder_is_found() {
        let main = Path::new("main.typ");
        let mut profile = ExportProfile::named("print", ExportFormat::Pdf);
        assert_eq!(profile.outside(main), None);

        profile.output = Some(PathBuf::from("../book.pdf"));
        assert_eq!(profile.outside(main), Some(PathBuf::from("../book.pdf")));

        let absolute = std::env::temp_dir().join("book.pdf");
        profile.output = Some(absolute.clone());
        assert_eq!(profile.outside(main), Some(absolute));
    }

    #[test]
    fn page_images_have_144_ppi_by_default() {
        let mut profile = ExportProfile::named("pages", ExportFormat::Png);
        assert_eq!(profile.resolution(), 144);

        profile.ppi = Some(300);
        assert_eq!(profile.resolution(), 300);
    }

    #[test]
    fn the_template_keeps_the_page_number_pattern() {
        let mut profile = ExportProfile::named("Pages", ExportFormat::Png);
        let main = Path::new("chapters/book.typ");

        assert_eq!(
            profile.template(main),
            PathBuf::from("chapters/book-{p}.png")
        );
        profile.output = Some(PathBuf::from("out/page-{0p}.png"));
        assert_eq!(profile.template(main), PathBuf::from("out/page-{0p}.png"));
    }

    #[test]
    fn page_files_take_the_page_number() {
        let mut profile = ExportProfile::named("Pages", ExportFormat::Svg);
        let main = Path::new("main.typ");

        profile.output = Some(PathBuf::from("out/page-{0p}.svg"));
        assert_eq!(
            profile.files(main, 10)[..2],
            [
                PathBuf::from("out/page-01.svg"),
                PathBuf::from("out/page-02.svg")
            ]
        );

        profile.output = Some(PathBuf::from("out/page.svg"));
        assert_eq!(profile.files(main, 1), [PathBuf::from("out/page.svg")]);
        assert_eq!(
            profile.files(main, 2),
            [
                PathBuf::from("out/page-1.svg"),
                PathBuf::from("out/page-2.svg")
            ]
        );

        profile.output = Some(PathBuf::from("out/.svg"));
        assert_eq!(
            profile.files(main, 2),
            [PathBuf::from("out/.svg-1"), PathBuf::from("out/.svg-2")]
        );
    }

    #[test]
    fn the_loose_spacing_can_be_100_but_not_less() {
        let parse = |value: u32| {
            Manifest::parse(&format!(
                "[project]\nname = \"A\"\n\n[typeset]\nloose-spacing = {value}\n"
            ))
        };

        assert_eq!(parse(100).unwrap().typeset.loose_spacing, 100);
        assert!(parse(99).is_err());
    }

    #[test]
    fn a_manifest_without_a_name_is_not_valid() {
        let error = Manifest::parse("[project]\nmain = \"a.typ\"\n").unwrap_err();

        assert!(
            matches!(error, ProjectError::InvalidManifest(message) if message.contains("name"))
        );
    }
}
