//! The tables of the measurement. Their content is known, so each answer has a score.

use presswork_api::{ColumnSide, MergedCell, TableContent};

pub(crate) struct Sample {
    pub(crate) name: &'static str,
    pub(crate) content: TableContent,
    /// The page design of the book, in Typst code.
    pub(crate) design: &'static str,
}

fn rows(text: &str) -> Vec<Vec<String>> {
    let cells = |line: &str| line.split('|').map(|cell| cell.trim().to_owned()).collect();
    text.trim().lines().map(cells).collect()
}

fn sides(text: &str) -> Vec<ColumnSide> {
    text.chars()
        .map(|side| match side {
            'l' => ColumnSide::Left,
            'c' => ColumnSide::Center,
            _ => ColumnSide::Right,
        })
        .collect()
}

fn merged(row: u32, column: u32, down: u32, across: u32) -> MergedCell {
    MergedCell {
        row,
        column,
        down,
        across,
    }
}

pub(crate) fn samples() -> Vec<Sample> {
    vec![
        weights(),
        prices(),
        plants(),
        remedies(),
        stock(),
        logarithms(),
        type_sizes(),
        towns(),
    ]
}

fn weights() -> Sample {
    Sample {
        name: "Paper weights",
        content: TableContent {
            caption: "Papers for the text and the cover".to_owned(),
            columns: sides("lrrr"),
            header_rows: 2,
            rows: rows(
                "Paper | Weight | | Sheets
                 | g/m<sup>2</sup> | lb | per cm
                 Bible paper | 40 | 27 | 213
                 Book, uncoated | 80 | 54 | 104
                 Book, coated | 115 | 78 | 118
                 Laid, handmade | 120 | 81 | 57
                 Cover, matte<sup>a</sup> | 270 | 100 | 31
                 Cover, linen | 300 | 111 | 26",
            ),
            merged: vec![merged(0, 0, 2, 1), merged(0, 1, 1, 2)],
            lines: vec![0, 2, 8],
            notes: vec!["<sup>a</sup> With a film on the outer side.".to_owned()],
        },
        design: "#set text(font: \"Libertinus Serif\", size: 9.5pt)",
    }
}

fn prices() -> Sample {
    Sample {
        name: "Prices in pounds",
        content: TableContent {
            caption: "Cost of an edition of 500 copies".to_owned(),
            columns: sides("lrrrr"),
            header_rows: 1,
            rows: rows(
                "Item | £ | s. | d. | Share
                 Paper, 22 reams | 26 | 8 | – | 31.6%
                 Composition, 18 sheets | 24 | 6 | – | 29.1%
                 Press work | 13 | 10 | 6 | 16.2%
                 Corrections | 2 | 17 | 9 | 3.5%
                 Plates (6) | 9 | 9 | – | 11.3%
                 Sewing and boards | 6 | 19 | 11 | 8.4%
                 <b>Total</b> | <b>83</b> | <b>11</b> | <b>2</b> | <b>100.1%</b>",
            ),
            merged: Vec::new(),
            lines: vec![0, 1, 7, 8],
            notes: vec!["The shares are rounded.".to_owned()],
        },
        design: "#set text(font: \"New Computer Modern\", size: 10pt)",
    }
}

fn plants() -> Sample {
    Sample {
        name: "Plants for dyes",
        content: TableContent {
            caption: "Plants for the colors of <i>marbled</i> paper".to_owned(),
            columns: sides("lllr"),
            header_rows: 1,
            rows: rows(
                "Plant | Name | Part | °C
                 Madder | <i>Rubia tinctorum</i> L. | Root | 70–75
                 Weld | <i>Reseda luteola</i> L. | Leaf, stem | 90
                 Woad | <i>Isatis tinctoria</i> L. | Leaf | 50
                 Walnut | <i>Juglans regia</i> L. | Husk | 95–98
                 Oak gall | <i>Quercus infectoria</i> G. Olivier | Gall | 100
                 Buckthorn | <i>Rhamnus cathartica</i> L. | Berry | 85",
            ),
            merged: Vec::new(),
            lines: vec![0, 1, 7],
            notes: Vec::new(),
        },
        design: "#set text(font: \"Libertinus Serif\", size: 8.5pt)",
    }
}

fn remedies() -> Sample {
    Sample {
        name: "Faults of a sheet",
        content: TableContent {
            caption: String::new(),
            columns: sides("lll"),
            header_rows: 1,
            rows: rows(
                "Fault | Cause | Remedy
                 The print is gray. | The ink is too thin, or the roller is dry. | Work the ink \
                 on the stone, then put a new film on the roller.
                 The letters have a halo. | Too much ink, or a packing that is too soft. | Take \
                 ink off. Use a harder packing of three sheets.
                 One corner is weak. | The bed is not level. | Put a slip of tissue behind the \
                 corner, not behind the full page.
                 The sheet has folds. | The paper was damp on one side only. | Turn the pile \
                 each hour for one day.",
            ),
            merged: Vec::new(),
            lines: vec![0, 1, 2, 3, 4, 5],
            notes: Vec::new(),
        },
        design: "#set text(font: \"Libertinus Serif\", size: 9pt)\n#show table: set par(leading: 0.5em)",
    }
}

fn stock() -> Sample {
    Sample {
        name: "Stock in groups",
        content: TableContent {
            caption: "Stock of the bindery on 1 May and 1 November".to_owned(),
            columns: sides("llrrrr"),
            header_rows: 2,
            rows: rows(
                "Group | Item | 1 May | | 1 November |
                 | | Number | Value | Number | Value
                 Boards | 2 mm | 1,250 | 187.50 | 940 | 141.00
                 | 3 mm | 480 | 96.00 | 515 | 103.00
                 Cloth | Black | 62 | 434.00 | 58 | 406.00
                 | Red | 17 | 127.50 | – | –
                 | Blue | 9 | 67.50 | 21 | 157.50
                 Thread | No. 18 | 140 | 77.00 | 131 | 72.05
                 | No. 25 | 88 | 44.00 | 96 | 48.00",
            ),
            merged: vec![
                merged(0, 0, 2, 1),
                merged(0, 1, 2, 1),
                merged(0, 2, 1, 2),
                merged(0, 4, 1, 2),
                merged(2, 0, 2, 1),
                merged(4, 0, 3, 1),
                merged(7, 0, 2, 1),
            ],
            lines: vec![0, 2, 4, 7, 9],
            notes: Vec::new(),
        },
        design: "#set text(font: \"New Computer Modern\", size: 8.5pt)",
    }
}

/// A page of numbers without a pattern that a reader can complete.
fn logarithms() -> Sample {
    let digits = |number: u32| {
        let logarithm = (f64::from(number) / 1_000.0).log10();
        format!("{logarithm:.4}")
            .trim_start_matches("0.")
            .to_owned()
    };
    let mut rows = vec![
        std::iter::once("No.".to_owned())
            .chain((0..10).map(|digit| digit.to_string()))
            .collect::<Vec<_>>(),
    ];
    rows.extend((110..135).map(|number| {
        std::iter::once(number.to_string())
            .chain((0..10).map(|digit| digits(10 * number + digit)))
            .collect()
    }));
    Sample {
        name: "Logarithms",
        content: TableContent {
            caption: "Logarithms of the numbers from 1100 to 1349".to_owned(),
            columns: sides("lrrrrrrrrrr"),
            header_rows: 1,
            rows,
            merged: Vec::new(),
            lines: vec![0, 1, 26],
            notes: Vec::new(),
        },
        design: "#set text(font: \"New Computer Modern\", size: 7.5pt)\n#set table(inset: 3pt)",
    }
}

fn type_sizes() -> Sample {
    Sample {
        name: "Type sizes",
        content: TableContent {
            caption: "Names and sizes of type".to_owned(),
            columns: sides("lccl"),
            header_rows: 1,
            rows: rows(
                "Name | Points | Lines in 1 ft | French name
                 Nonpareil | 6 | 144 | Nonpareille
                 Brevier | 8 | 108 | Gaillarde
                 Bourgeois | 9 | 96 | Petit-romain
                 Long primer | 10 | 86½ | Philosophie
                 Small pica | 11 | 78½ | Cicéro
                 Pica | 12 | 72 | Saint-augustin
                 English | 14 | 61¾ | Gros-texte
                 Great primer | 18 | 48 | Gros-romain",
            ),
            merged: Vec::new(),
            lines: vec![0, 1, 9],
            notes: vec!["The French names do not have the same size in each foundry.".to_owned()],
        },
        design: "#set text(font: \"Libertinus Serif\", size: 9pt)",
    }
}

fn towns() -> Sample {
    Sample {
        name: "First presses",
        content: TableContent {
            caption: "Towns with an early press".to_owned(),
            columns: sides("lrll"),
            header_rows: 1,
            rows: rows(
                "Town | Year | Printer | Work
                 Straßburg | 1460 | Johann Mentelin | <i>Biblia Latina</i>
                 Köln | 1466 | Ulrich Zell | <i>Super psalmo quinquagesimo</i>
                 Plzeň | 1476? | – | <i>Kronika trojánská</i>
                 Kraków | 1474 | Kasper Straube | <i>Almanach cracoviense</i>
                 København | 1489 | Stephan Arndes | <i>Regulæ Donati</i>
                 Αθήνα | 1825 | – | <i>Ἐφημερίς Ἀθηνῶν</i>",
            ),
            merged: Vec::new(),
            lines: vec![0, 1, 7],
            notes: Vec::new(),
        },
        design: "#set text(font: \"Libertinus Serif\", size: 9pt)",
    }
}
