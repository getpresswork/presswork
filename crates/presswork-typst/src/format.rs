use typstyle_core::{Config, Typstyle};

const INDENTATION: usize = 2;
const LINE_WIDTH: usize = 80;

/// The Typst source in a standard format. The text in a paragraph keeps its lines,
/// and the file keeps the line breaks of Windows. A text with a syntax error has no
/// format.
#[must_use]
pub fn formatted(text: &str) -> Option<String> {
    let config = Config {
        tab_spaces: INDENTATION,
        max_width: LINE_WIDTH,
        ..Config::default()
    };
    if !text.contains("\r\n") {
        return Typstyle::new(config).format_text(text).render().ok();
    }
    let text = text.replace("\r\n", "\n");
    let formatted = Typstyle::new(config).format_text(text).render().ok()?;
    Some(formatted.replace('\n', "\r\n"))
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::job::analyze;
    use crate::{Fonts, World, page_prints};

    #[test]
    fn code_gets_a_standard_format() {
        assert_eq!(
            formatted("#let  a(x,y)={x+y}\n#rect( width:1pt,\n height : 2pt)\n").as_deref(),
            Some("#let a(x, y) = { x + y }\n#rect(width: 1pt, height: 2pt)\n")
        );
    }

    #[test]
    fn the_lines_of_a_paragraph_stay() {
        let text = format!(
            "{}\nand a short line.\n",
            "A long line of text. ".repeat(9).trim()
        );
        assert_eq!(formatted(&text), Some(text));
    }

    #[test]
    fn the_line_breaks_of_windows_stay() {
        assert_eq!(
            formatted("#let  a=1\r\n\r\nText.\r\n").as_deref(),
            Some("#let a = 1\r\n\r\nText.\r\n")
        );
    }

    #[test]
    fn a_text_with_a_syntax_error_has_no_format() {
        assert_eq!(formatted("#let a = (1,\n"), None);
    }

    #[test]
    fn a_second_format_changes_nothing() {
        let once = formatted("#figure( rect( ) ,caption:[A])<a>\n$ a+b &=c \\ d&=e $\n").unwrap();
        assert_eq!(formatted(&once), Some(once));
    }

    #[test]
    fn the_pages_stay_the_same() {
        let text = "#set page(width:200pt,height:auto)\n= One\n#figure( rect(width:20pt) ,caption:[A])<a>\n\
            See @a, #emph[ this ]  and $ sum_(i=0)^n i=x &=y \\ z&= 2 $\n- one\n    - two\n\n\
            #table(columns:2,[A],[B],[C],[D])\n";
        let prints = |text: &str| {
            let world = Mutex::new(World::new(Arc::new(Fonts::embedded()), None));
            let analysis = analyze(&world, text).analysis.unwrap();
            page_prints(analysis.document().unwrap())
        };
        assert_eq!(prints(&formatted(text).unwrap()), prints(text));
    }
}
