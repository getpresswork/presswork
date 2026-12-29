use presswork_i18n::numbers;
use presswork_project::{Colors, LengthUnit};
use presswork_typst::{Problem, ProblemKind};

use crate::i18n::{FluentArgs, Localizer};

pub(crate) fn problem_text(problem: &Problem, localizer: &Localizer) -> String {
    on_page(problem, problem_sentence(problem, localizer), localizer)
}

pub(crate) fn profile_text(profile: &str, problem: &Problem, localizer: &Localizer) -> String {
    let text = profile_sentence(profile, problem, localizer);
    on_page(problem, text, localizer)
}

pub(crate) fn profile_sentence(profile: &str, problem: &Problem, localizer: &Localizer) -> String {
    let text = problem_sentence(problem, localizer);
    if !problem.kind.depends_on_profile() {
        return text;
    }
    let mut args = FluentArgs::new();
    args.set("profile", profile.to_owned());
    args.set("problem", text);
    localizer.format("problem-in-profile", &args)
}

fn on_page(problem: &Problem, text: String, localizer: &Localizer) -> String {
    let Some(page) = &problem.page_name else {
        return text;
    };
    let mut args = FluentArgs::new();
    args.set("page", page.clone());
    args.set("problem", text);
    localizer.format("problem-on-page", &args)
}

pub(crate) fn problem_sentence(problem: &Problem, localizer: &Localizer) -> String {
    let length = |written: String| numbers::decimal(localizer, &written);
    let mut args = FluentArgs::new();
    let id = match &problem.kind {
        ProblemKind::LowResolution { ppi, minimum } => {
            args.set("ppi", *ppi);
            args.set("minimum", *minimum);
            "problem-resolution"
        }
        ProblemKind::MissingAltText => "problem-alt",
        ProblemKind::PdfImage => "problem-pdf-image",
        ProblemKind::SkippedHeading { level, previous } => {
            args.set("level", *level);
            args.set("previous", *previous);
            "problem-heading-level"
        }
        ProblemKind::TableWithoutHeader => "problem-table-header",
        ProblemKind::NotInEpub { element } => {
            args.set("element", element.clone());
            "problem-epub"
        }
        ProblemKind::MissingFont { family } => {
            args.set("family", family.clone());
            "problem-font"
        }
        ProblemKind::MissingGlyphs { characters } => {
            args.set("characters", characters.clone());
            "problem-glyphs"
        }
        ProblemKind::PageSize {
            width,
            height,
            needed,
        } => {
            args.set("width", length(needed.unit.format(*width)));
            args.set("height", length(needed.unit.format(*height)));
            args.set("needed_width", length(needed.unit.format(needed.width)));
            args.set("needed_height", length(needed.unit.format(needed.height)));
            args.set("unit", needed.unit.name());
            "problem-page-size"
        }
        ProblemKind::Color { color, permitted } => {
            args.set("color", color.clone());
            args.set("permitted", localizer.text(colors_id(*permitted)));
            "problem-color"
        }
        ProblemKind::GradientSpace { space, permitted } => {
            args.set("space", space.clone());
            args.set("permitted", localizer.text(colors_id(*permitted)));
            "problem-gradient"
        }
        ProblemKind::Bleed { bleed, needed } => {
            args.set("bleed", length(needed.unit.format(*bleed)));
            args.set("needed", length(needed.words()));
            args.set("unit", needed.unit.name());
            "problem-bleed"
        }
        ProblemKind::NearEdge { distance, needed } => {
            args.set("distance", length(needed.unit.format(*distance)));
            args.set("needed", length(needed.words()));
            args.set("unit", needed.unit.name());
            "problem-near-edge"
        }
        ProblemKind::Ink { percent, maximum } => {
            args.set("percent", *percent);
            args.set("maximum", *maximum);
            "problem-ink"
        }
        ProblemKind::Widow => "problem-widow",
        ProblemKind::Orphan => "problem-orphan",
        ProblemKind::StackedHyphens { lines } => {
            args.set("lines", *lines);
            "problem-hyphens"
        }
        ProblemKind::ShortLastLine { characters } => {
            args.set("characters", *characters);
            "problem-short-line"
        }
        ProblemKind::LooseLine { spacing } => {
            args.set("spacing", *spacing);
            "problem-loose-line"
        }
        ProblemKind::OutsideMargins { distance } => {
            args.set(
                "distance",
                length(LengthUnit::Mm.format(distance.unsigned_abs())),
            );
            "problem-outside-margins"
        }
        ProblemKind::OffGrid { offset, unit } => {
            args.set("offset", length(unit.format(offset.unsigned_abs())));
            args.set("unit", unit.name());
            args.set("direction", if *offset < 0 { "above" } else { "below" });
            "problem-grid"
        }
    };
    localizer.format(id, &args)
}

fn colors_id(colors: Colors) -> &'static str {
    match colors {
        Colors::Cmyk => "colors-cmyk",
        Colors::Gray => "colors-gray",
    }
}

#[cfg(test)]
mod tests {
    use presswork_project::PageSize;
    use presswork_typst::PageNames;

    use super::*;

    fn problem(page: Option<usize>, kind: ProblemKind) -> String {
        problem_text(
            &Problem {
                page,
                page_name: page.map(|page| PageNames::default().name(page)),
                kind,
                source: None,
                area: None,
            },
            &Localizer::english(),
        )
    }

    #[test]
    fn each_preflight_problem_has_a_sentence() {
        let needed = PageSize::parse("6in x 9in").unwrap();

        assert_eq!(
            problem(
                None,
                ProblemKind::MissingFont {
                    family: "garamond".to_owned()
                }
            ),
            "The font family garamond is not available. Typst uses a different font."
        );
        assert_eq!(
            problem(
                Some(0),
                ProblemKind::MissingGlyphs {
                    characters: "日 本".to_owned()
                }
            ),
            "Page 1: No font has these characters: 日 本"
        );
        assert_eq!(
            problem(
                Some(4),
                ProblemKind::PageSize {
                    width: 155_956,
                    height: 228_600,
                    needed
                }
            ),
            "Page 5: The page is 6.14 × 9 in. The profile needs 6 × 9 in."
        );
        assert_eq!(
            problem(
                Some(1),
                ProblemKind::Color {
                    color: "rgb(\"#ff0000\")".to_owned(),
                    permitted: Colors::Cmyk
                }
            ),
            "Page 2: The document uses the color rgb(\"#ff0000\"). The profile permits only CMYK, gray, and spot colors."
        );
        assert_eq!(
            problem(
                Some(1),
                ProblemKind::GradientSpace {
                    space: "oklab".to_owned(),
                    permitted: Colors::Gray
                }
            ),
            "Page 2: A gradient uses the color space oklab. The profile permits only gray colors."
        );
    }

    #[test]
    fn each_accessibility_problem_has_a_sentence() {
        assert_eq!(
            problem(
                Some(0),
                ProblemKind::SkippedHeading {
                    level: 3,
                    previous: 1
                }
            ),
            "Page 1: A heading of level 3 comes after a heading of level 1. Screen readers use the levels to move through the document."
        );
        assert_eq!(
            problem(Some(1), ProblemKind::TableWithoutHeader),
            "Page 2: The table has no header row. Add table.header() with the names of the columns."
        );
    }

    #[test]
    fn a_short_bleed_has_a_sentence() {
        assert_eq!(
            problem(
                Some(0),
                ProblemKind::Bleed {
                    bleed: 1_000,
                    needed: presswork_project::Length::parse("3mm").unwrap()
                }
            ),
            "Page 1: The page has a bleed of 1 mm. The profile needs 3 mm."
        );
    }

    #[test]
    fn a_problem_for_the_printer_has_a_sentence() {
        assert_eq!(
            problem(
                Some(0),
                ProblemKind::NearEdge {
                    distance: 6_350,
                    needed: presswork_project::Length::parse("0.5in").unwrap()
                }
            ),
            "Page 1: The text is 0.25 in from the edge of the page. The profile needs 0.5 in."
        );
        assert_eq!(
            problem(
                Some(1),
                ProblemKind::Ink {
                    percent: 320,
                    maximum: 240
                }
            ),
            "Page 2: The color has 320% of ink. The profile permits 240%."
        );
    }

    #[test]
    fn each_layout_problem_has_a_sentence() {
        assert_eq!(
            problem(Some(2), ProblemKind::Widow),
            "Page 3: The last line of a paragraph is alone at the top of a page or column."
        );
        assert_eq!(
            problem(Some(2), ProblemKind::Orphan),
            "Page 3: The first line of a paragraph is alone at the bottom of a page or column."
        );
        assert_eq!(
            problem(Some(0), ProblemKind::StackedHyphens { lines: 4 }),
            "Page 1: 4 lines in sequence end with a hyphen."
        );
        assert_eq!(
            problem(Some(0), ProblemKind::ShortLastLine { characters: 1 }),
            "Page 1: The last line of a paragraph has only 1 character."
        );
        assert_eq!(
            problem(Some(0), ProblemKind::LooseLine { spacing: 186 }),
            "Page 1: The word spaces in this line are 186% of their normal width."
        );
        assert_eq!(
            problem(Some(0), ProblemKind::OutsideMargins { distance: 4_200 }),
            "Page 1: This text goes 4.2 mm into the margin."
        );
        assert_eq!(
            problem(
                Some(0),
                ProblemKind::OffGrid {
                    offset: 1_764,
                    unit: LengthUnit::Pt
                }
            ),
            "Page 1: The baseline of this line is 5 pt below the baseline grid."
        );
        assert_eq!(
            problem(
                Some(0),
                ProblemKind::OffGrid {
                    offset: -353,
                    unit: LengthUnit::Pt
                }
            ),
            "Page 1: The baseline of this line is 1 pt above the baseline grid."
        );
    }
}
