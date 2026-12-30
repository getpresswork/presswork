use std::fmt::Write as _;

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use presswork_api::ProofComment;
use presswork_i18n::{Language, Localizer, Region, Texts, dates};

use crate::proofs::{SharedPage, SharedProof};

pub(crate) const STYLE: &str = include_str!("../web/proof.css");
pub(crate) const SCRIPT: &str = include_str!("../web/proof.js");

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            character => escaped.push(character),
        }
    }
    escaped
}

/// The page is in English, and its dates have the form of the country.
fn formats(region: Option<Region>) -> Localizer {
    let texts = Texts {
        english: "",
        spanish: "",
    };
    Localizer::new(Language::English, texts).in_region(region)
}

fn day(formats: &Localizer, time: Timestamp) -> String {
    let date = time.to_zoned_datetime(TimeZone::UTC).date();
    dates::day(formats, date, Date::MIN)
}

fn counted(count: usize, one: &str, more: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { more })
}

fn document(title: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"robots\" content=\"noindex\">\n<title>{}</title>\n\
         <link rel=\"stylesheet\" href=\"/assets/proof.css\">\n\
         <script src=\"/assets/proof.js\" defer></script>\n</head>\n<body>\n{body}</body>\n</html>\n",
        escape(title)
    )
}

pub(crate) fn notice(title: &str, text: &str) -> String {
    let body = format!(
        "<main class=\"notice\">\n<h1>{}</h1>\n<p>{}</p>\n</main>\n",
        escape(title),
        escape(text)
    );
    document(title, &body)
}

pub(crate) fn proof(proof: &SharedProof, token: &str, region: Option<Region>) -> String {
    let formats = formats(region);
    let title = escape(&proof.title);
    let pages = counted(proof.pages.len(), "page", "pages");
    let mut body = format!(
        "<header>\n<h1>{title}</h1>\n<p>{pages}. This link works until {}.</p>\n\
         <p>To comment on a place, select it on the page. Each person with this link can read \
         the comments.</p>\n</header>\n<main>\n",
        day(&formats, proof.expires_at)
    );
    for page in &proof.pages {
        let comments: Vec<&ProofComment> = proof
            .comments
            .iter()
            .filter(|comment| comment.page == page.number)
            .collect();
        push_page(&mut body, page, &comments, token, &formats);
    }
    body.push_str("</main>\n");
    document(&proof.title, &body)
}

fn push_page(
    body: &mut String,
    page: &SharedPage,
    comments: &[&ProofComment],
    token: &str,
    formats: &Localizer,
) {
    let number = page.number;
    let token = escape(token);
    let _ = write!(
        body,
        "<section class=\"page\" id=\"page-{number}\" aria-labelledby=\"title-{number}\">\n\
         <div class=\"sheet\">\n<img src=\"/proofs/{token}/pages/{number}\" width=\"{}\" \
         height=\"{}\" alt=\"Page {number}\" loading=\"lazy\">\n",
        page.width, page.height
    );
    for (index, comment) in comments.iter().enumerate() {
        if let (Some(x), Some(y)) = (comment.x, comment.y) {
            let mark = index + 1;
            let _ = writeln!(
                body,
                "<a class=\"mark\" href=\"#comment-{}\" data-x=\"{x:.4}\" data-y=\"{y:.4}\" \
                 aria-label=\"Comment {mark} on page {number}\" hidden>{mark}</a>",
                comment.id
            );
        }
    }
    let _ = write!(
        body,
        "<span class=\"place\" aria-hidden=\"true\" hidden></span>\n</div>\n<aside>\n\
         <h2 id=\"title-{number}\">Page {number}</h2>\n"
    );
    push_comments(body, comments, formats);
    let _ = write!(
        body,
        "<form method=\"post\" action=\"/proofs/{token}/comments\">\n\
         <input type=\"hidden\" name=\"page\" value=\"{number}\">\n\
         <input type=\"hidden\" name=\"x\">\n<input type=\"hidden\" name=\"y\">\n\
         <label>Your name <input name=\"name\" required maxlength=\"80\" \
         autocomplete=\"name\"></label>\n\
         <label>Comment on page {number} <textarea name=\"text\" required \
         maxlength=\"5000\"></textarea></label>\n\
         <p class=\"chosen muted\" hidden>The comment is for the marked place. \
         <button type=\"button\">Use the full page</button></p>\n\
         <button>Send comment</button>\n</form>\n"
    );
    if !page.text.trim().is_empty() {
        let _ = write!(
            body,
            "<details>\n<summary>Text of page {number}</summary>\n<p>{}</p>\n</details>\n",
            escape(page.text.trim())
        );
    }
    body.push_str("</aside>\n</section>\n");
}

fn push_comments(body: &mut String, comments: &[&ProofComment], formats: &Localizer) {
    if comments.is_empty() {
        body.push_str("<p class=\"muted\">No comments.</p>\n");
        return;
    }
    body.push_str("<ol>\n");
    for (index, comment) in comments.iter().enumerate() {
        let _ = write!(
            body,
            "<li id=\"comment-{}\">\n<strong>{}. {}</strong> <span class=\"muted\">{}</span>\n\
             <p>{}</p>\n</li>\n",
            comment.id,
            index + 1,
            escape(&comment.author_name),
            day(formats, comment.created_at),
            escape(&comment.text)
        );
    }
    body.push_str("</ol>\n");
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn shared() -> SharedProof {
        let time: Timestamp = "2026-12-21T10:00:00Z".parse().unwrap();
        let comment = |page, place: Option<(f64, f64)>, text: &str| ProofComment {
            id: Uuid::now_v7(),
            page,
            x: place.map(|(x, _)| x),
            y: place.map(|(_, y)| y),
            author_name: "Cleo <b>".to_owned(),
            text: text.to_owned(),
            created_at: time,
        };
        SharedProof {
            title: "Field Notes & more".to_owned(),
            expires_at: "2027-01-20T10:00:00Z".parse().unwrap(),
            pages: [1, 2]
                .map(|number| SharedPage {
                    number,
                    text: "Good books <start>".to_owned(),
                    width: 420,
                    height: 595,
                })
                .into(),
            comments: vec![
                comment(1, Some((0.25, 0.5)), "A wide space."),
                comment(1, None, "<script>alert(1)</script>"),
            ],
        }
    }

    #[test]
    fn the_page_shows_the_pages_and_the_comments_at_their_places() {
        let html = proof(&shared(), "pwp_abc", None);

        assert!(html.contains("<title>Field Notes &amp; more</title>"));
        assert!(html.contains("2 pages. This link works until January 20, 2027."));
        assert!(html.contains("src=\"/proofs/pwp_abc/pages/2\" width=\"420\" height=\"595\""));
        assert!(html.contains("data-x=\"0.2500\" data-y=\"0.5000\""));
        assert_eq!(html.matches("class=\"mark\"").count(), 1);
        assert_eq!(html.matches("<form method=\"post\"").count(), 2);
        assert_eq!(html.matches("No comments.").count(), 1);
    }

    #[test]
    fn a_date_has_the_form_of_the_country_of_the_reader() {
        let html = proof(&shared(), "pwp_abc", Region::of_tag("en-GB"));

        assert!(html.contains("until 20 January 2027."));
        assert!(html.contains("<span class=\"muted\">21 December 2026</span>"));
    }

    #[test]
    fn text_from_people_cannot_add_markup() {
        let html = proof(&shared(), "\"><script>", None);

        assert_eq!(html.matches("<script").count(), 1);
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("Cleo &lt;b&gt;"));
        assert!(html.contains("Good books &lt;start&gt;"));
        assert!(!html.contains("style="));
    }
}
