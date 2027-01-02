//! The papers of `IngramSpark`, which has a spine calculator and no formula.
//!
//! The Python module `presswork.cover.ingramspark` has the same widths, and a test compares them.

use std::fmt::Write as _;

const FEWEST_PAGES: u32 = 18;
const MOST_PAGES: u32 = 900;
const THOUSANDTHS: f64 = 1000.0;
const PAIRS_IN_LINE: usize = 10;

enum Widths {
    /// The paper has one thickness for each page.
    PagesInInch(u32),
    /// Counts of pages with the width of their spine in thousandths of an inch.
    Table(&'static str),
}

const WHITE_50: &str = "
    18:37 20:41 30:62 40:83 50:104 60:124 70:145 80:166 90:186 100:207 110:229 120:254 130:278
    140:300 150:321 160:342 170:363 180:383 190:404 200:424 210:444 220:464 230:485 240:505
    250:526 260:547 270:567 280:588 290:608 300:629 310:649 320:669 330:689 340:709 350:728
    360:747 370:766 380:785 390:803 400:821 410:839 420:857 430:875 440:893 450:911 460:929
    470:947 480:966 490:985 500:1005 510:1025 520:1046 530:1068 540:1090 550:1113 560:1137
    570:1156 580:1175 590:1194 600:1213 610:1232 620:1250 630:1269 640:1288 650:1307 660:1326
    670:1345 680:1364 690:1382 700:1401 710:1420 720:1439 730:1458 740:1477 750:1495 760:1514
    770:1533 780:1552 790:1571 800:1590 810:1609 820:1627 830:1646 840:1665 850:1684 860:1703
    870:1722 880:1741 890:1759 900:1778 910:1797 920:1816 930:1835 940:1854 950:1873 960:1891
    970:1910 980:1929 990:1948 1000:1967 1010:1986 1020:2005 1030:2023 1040:2042 1050:2061
    1060:2080 1070:2099 1080:2118 1090:2136 1100:2155 1110:2174 1120:2193 1130:2212 1140:2231
    1150:2250 1160:2268 1170:2287 1180:2306 1190:2325 1200:2344
";
const CREME: &str = "
    18:43 20:48 30:72 40:96 50:120 60:144 70:168 80:192 90:216 100:240 110:263 120:284 130:305
    140:327 150:348 160:370 170:392 180:414 190:436 200:458 210:480 220:502 230:524 240:545
    250:567 260:588 270:610 280:631 290:653 300:674 310:695 320:717 330:738 340:760 350:781
    360:803 370:824 380:846 390:868 400:890 410:912 420:934 430:957 440:979 450:1002 460:1024
    470:1047 480:1069 490:1092 500:1114 510:1137 520:1159 530:1182 540:1204 550:1226 560:1248
    570:1269 580:1291 590:1312 600:1333 610:1354 620:1375 630:1395 640:1416 650:1436 660:1456
    670:1476 680:1497 690:1517 700:1538 710:1559 720:1581 730:1603 740:1626 750:1650 760:1673
    770:1697 780:1720 790:1743 800:1767 810:1790 820:1814 830:1837 840:1860 850:1884 860:1907
    870:1931 880:1954 890:1977 900:2001 910:2024 920:2047 930:2071 940:2094 950:2118 960:2141
    970:2165 980:2188 990:2211 1000:2235 1010:2258 1020:2282 1030:2305 1040:2328 1050:2352
";
const GROUNDWOOD: &str = "
    18:53 60:157 90:230 130:329 140:354 150:378 180:452 250:625 340:847 350:871 420:1044
    450:1118 510:1266 520:1290 540:1340 550:1364 640:1586 650:1611 750:1857 760:1882 800:1980
    840:2079 850:2104 900:2227
";

const PAPERS: [(&str, Widths); 8] = [
    ("ingramspark white 50", Widths::Table(WHITE_50)),
    ("ingramspark white 70", Widths::PagesInInch(368)),
    ("ingramspark creme", Widths::Table(CREME)),
    ("ingramspark groundwood", Widths::Table(GROUNDWOOD)),
    ("ingramspark standard color 50", Widths::Table(WHITE_50)),
    ("ingramspark standard color 70", Widths::PagesInInch(368)),
    ("ingramspark premium color", Widths::PagesInInch(385)),
    ("ingramspark ultra premium color", Widths::PagesInInch(385)),
];

/// The lines of an older cover file that calculate the spine.
pub(crate) const OLD_SPINE: &str =
    "#let sheets = calc.ceil(pages / 2)\n#let spine = sheets * sheet + extra\n";

const START: &str = "#let sheets = calc.ceil(pages / 2)

// IngramSpark has a spine calculator and no formula. For its papers, this list has
// the pages in one inch, or counts of pages with their spine in thousandths of an inch.
#let _papers = (
";
const END: &str = ")
#let _paper-spine(widths, pages) = {
  let even = pages + calc.rem(pages, 2)
  let message = \"IngramSpark does not print \" + str(pages) + \" pages on this paper\"
  if type(widths) == int {
    assert(even >= 18 and even <= 900, message: message)
    return calc.round(even / widths * 1000) / 1000 * 1in
  }
  assert(even >= widths.first().first() and even <= widths.last().first(), message: message)
  let (more-pages, more) = widths.find(point => point.first() >= even)
  let (fewer-pages, fewer) = widths.rev().find(point => point.first() <= even)
  if more-pages == fewer-pages {
    return more / 1000 * 1in
  }
  let part = (even - fewer-pages) / (more-pages - fewer-pages)
  calc.round(fewer + (more - fewer) * part) / 1000 * 1in
}
#let spine = if paper in _papers { _paper-spine(_papers.at(paper), pages) } else { sheets * sheet + extra }
";

fn points(table: &str) -> Vec<(u32, u32)> {
    table
        .split_whitespace()
        .filter_map(|pair| {
            let (pages, width) = pair.split_once(':')?;
            Some((pages.parse().ok()?, width.parse().ok()?))
        })
        .collect()
}

/// The width of the spine in inches, if the printer makes a book with these pages on the paper.
pub(crate) fn spine_inches(paper: &str, pages: usize) -> Option<f64> {
    let (_, widths) = PAPERS.iter().find(|(name, _)| *name == paper)?;
    let pages = u32::try_from(pages + pages % 2).ok()?;
    match widths {
        Widths::PagesInInch(count) => (FEWEST_PAGES..=MOST_PAGES)
            .contains(&pages)
            .then(|| (f64::from(pages) / f64::from(*count) * THOUSANDTHS).round() / THOUSANDTHS),
        Widths::Table(table) => {
            let points = points(table);
            let (more_pages, more) = *points.iter().find(|(count, _)| *count >= pages)?;
            let (fewer_pages, fewer) = *points.iter().rev().find(|(count, _)| *count <= pages)?;
            if more_pages == fewer_pages {
                return Some(f64::from(more) / THOUSANDTHS);
            }
            let part = f64::from(pages - fewer_pages) / f64::from(more_pages - fewer_pages);
            let width = f64::from(fewer) + f64::from(more - fewer) * part;
            Some(width.round() / THOUSANDTHS)
        }
    }
}

pub(crate) fn is_paper(name: &str) -> bool {
    PAPERS.iter().any(|(paper, _)| *paper == name)
}

/// The Typst code of a cover file that calculates the spine.
pub(crate) fn code() -> String {
    let mut text = START.to_owned();
    for (name, widths) in &PAPERS {
        match widths {
            Widths::PagesInInch(count) => {
                let _ = writeln!(text, "  \"{name}\": {count},");
            }
            Widths::Table(table) => {
                let _ = writeln!(text, "  \"{name}\": (");
                for line in points(table).chunks(PAIRS_IN_LINE) {
                    text.push_str("   ");
                    for (pages, width) in line {
                        let _ = write!(text, " ({pages}, {width}),");
                    }
                    text.push('\n');
                }
                text.push_str("  ),\n");
            }
        }
    }
    text.push_str(END);
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const PYTHON: &str =
        include_str!("../../presswork-python/python/presswork/cover/ingramspark.py");

    fn words(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn the_python_module_has_the_same_widths() {
        let python = words(PYTHON);

        for table in [WHITE_50, CREME, GROUNDWOOD] {
            assert!(python.contains(&words(table)));
        }
        assert!(python.contains("\"white 70\": 368, \"standard color 70\": 368,"));
        assert!(python.contains("\"premium color\": 385, \"ultra premium color\": 385,"));
    }

    #[test]
    fn a_table_gives_the_widths_between_its_points() {
        let widths: Vec<f64> = [18, 19, 200, 204, 1200]
            .into_iter()
            .filter_map(|pages| spine_inches("ingramspark white 50", pages))
            .collect();

        assert_eq!(widths, [0.037, 0.041, 0.424, 0.432, 2.344]);
    }

    #[test]
    fn a_paper_with_one_thickness_divides_the_pages() {
        assert_eq!(spine_inches("ingramspark white 70", 368), Some(1.0));
        assert_eq!(spine_inches("ingramspark premium color", 199), Some(0.519));
    }

    #[test]
    fn a_book_outside_the_limits_of_the_printer_has_no_width() {
        assert_eq!(spine_inches("ingramspark creme", 16), None);
        assert_eq!(spine_inches("ingramspark creme", 1052), None);
        assert_eq!(spine_inches("ingramspark white 70", 902), None);
        assert_eq!(spine_inches("paper of a different printer", 200), None);
    }
}
