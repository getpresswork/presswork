const EMPTY: [&str; 13] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];
const RAW: [&str; 2] = ["script", "style"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Node {
    Element(Element),
    Text(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Element {
    pub(crate) name: String,
    pub(crate) attributes: Vec<(String, String)>,
    pub(crate) children: Vec<Node>,
}

impl Node {
    pub(crate) fn is_blank(&self) -> bool {
        matches!(self, Self::Text(text) if text.trim().is_empty())
    }
}

impl Element {
    pub(crate) fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, value)| value.as_str())
    }

    pub(crate) fn set(&mut self, name: &str, value: &str) {
        match self.attributes.iter_mut().find(|(known, _)| known == name) {
            Some((_, known)) => value.clone_into(known),
            None => self.attributes.push((name.to_owned(), value.to_owned())),
        }
    }
}

pub(crate) fn parse(html: &str) -> Vec<Node> {
    let mut open = vec![Element::default()];
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        add(&mut open, Node::Text(rest[..start].to_owned()));
        rest = &rest[start + 1..];
        if rest.starts_with(['/', '!']) {
            if rest.starts_with('/') {
                close(&mut open);
            }
            rest = rest.split_once('>').map_or("", |(_, after)| after);
            continue;
        }
        let (element, closed, after) = tag(rest);
        rest = after;
        if RAW.contains(&element.name.as_str()) {
            let end = format!("</{}>", element.name);
            let (raw, after) = rest.split_once(&end).unwrap_or((rest, ""));
            let children = vec![Node::Text(raw.to_owned())];
            add(
                &mut open,
                Node::Element(Element {
                    children,
                    ..element
                }),
            );
            rest = after;
        } else if closed || EMPTY.contains(&element.name.as_str()) {
            add(&mut open, Node::Element(element));
        } else {
            open.push(element);
        }
    }
    add(&mut open, Node::Text(rest.to_owned()));
    while open.len() > 1 {
        close(&mut open);
    }
    open.pop().map_or_else(Vec::new, |root| root.children)
}

fn add(open: &mut [Element], node: Node) {
    if matches!(&node, Node::Text(text) if text.is_empty()) {
        return;
    }
    if let Some(parent) = open.last_mut() {
        parent.children.push(node);
    }
}

fn close(open: &mut Vec<Element>) {
    if open.len() > 1
        && let Some(element) = open.pop()
    {
        add(open, Node::Element(element));
    }
}

fn tag(text: &str) -> (Element, bool, &str) {
    let ends = |character: char| character.is_whitespace() || matches!(character, '/' | '>');
    let end = text.find(ends).unwrap_or(text.len());
    let mut element = Element {
        name: text[..end].to_owned(),
        ..Element::default()
    };
    let mut rest = text[end..].trim_start();
    loop {
        if let Some(after) = rest.strip_prefix("/>") {
            return (element, true, after);
        }
        if let Some(after) = rest.strip_prefix('>') {
            return (element, false, after);
        }
        let end = rest
            .find(|character: char| character == '=' || ends(character))
            .unwrap_or(rest.len());
        if end == 0 {
            return (element, false, rest.get(1..).unwrap_or_default());
        }
        let name = rest[..end].to_owned();
        rest = &rest[end..];
        let value = match rest.strip_prefix("=\"") {
            Some(quoted) => {
                let (value, after) = quoted.split_once('"').unwrap_or((quoted, ""));
                rest = after;
                value.to_owned()
            }
            None => String::new(),
        };
        element.attributes.push((name, value));
        rest = rest.trim_start();
    }
}

pub(crate) fn visit(nodes: &mut [Node], see: &mut impl FnMut(&mut Element)) {
    for node in nodes {
        if let Node::Element(element) = node {
            see(element);
            visit(&mut element.children, see);
        }
    }
}

/// The elements in which HTML permits only text and other such elements.
const TEXT_LEVEL: [&str; 15] = [
    "a", "b", "code", "em", "i", "mark", "q", "s", "small", "span", "strong", "sub", "sup", "u",
    "var",
];
const BLOCKS: [&str; 30] = [
    "aside",
    "blockquote",
    "caption",
    "dd",
    "details",
    "div",
    "dl",
    "dt",
    "figcaption",
    "figure",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "li",
    "ol",
    "p",
    "pre",
    "section",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr",
    "ul",
];

fn is_block(node: &Node) -> bool {
    matches!(node, Node::Element(element) if BLOCKS.contains(&element.name.as_str()))
}

fn is_space(node: &Node) -> bool {
    match node {
        Node::Text(text) => text.replace("&#x20;", "").trim().is_empty(),
        Node::Element(element) => {
            element.name == "span"
                && element.attribute("id").is_none()
                && element.children.iter().all(is_space)
        }
    }
}

/// HTML permits no blocks in a paragraph or in an element such as `<em>`. So `<em><p>…</p></em>`
/// becomes `<p><em>…</em></p>`, and a paragraph ends before a block and starts again after it.
pub(crate) fn blocks_outside_text(nodes: Vec<Node>) -> Vec<Node> {
    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        let Node::Element(mut element) = node else {
            out.push(node);
            continue;
        };
        element.children = blocks_outside_text(std::mem::take(&mut element.children));
        let is_paragraph = element.name == "p";
        let is_text = is_paragraph || TEXT_LEVEL.contains(&element.name.as_str());
        if is_text && element.children.iter().any(is_block) {
            let children = std::mem::take(&mut element.children);
            out.extend(around_text(&mut element, children, !is_paragraph));
        } else {
            out.push(Node::Element(element));
        }
    }
    out
}

/// Puts a copy of `around` around each part of the text between the blocks, and also around the
/// text of the blocks if `into_blocks` is true. Only the first copy keeps the `id`.
fn around_text(around: &mut Element, nodes: Vec<Node>, into_blocks: bool) -> Vec<Node> {
    let mut out = Vec::with_capacity(nodes.len());
    let mut text = Vec::new();
    for node in nodes {
        match node {
            Node::Element(mut block) if BLOCKS.contains(&block.name.as_str()) => {
                put_around(around, &mut text, &mut out);
                if into_blocks {
                    block.children =
                        around_text(around, std::mem::take(&mut block.children), into_blocks);
                }
                out.push(Node::Element(block));
            }
            node => text.push(node),
        }
    }
    put_around(around, &mut text, &mut out);
    out
}

fn put_around(around: &mut Element, text: &mut Vec<Node>, out: &mut Vec<Node>) {
    let children = std::mem::take(text);
    if children.iter().all(is_space) {
        return;
    }
    out.push(Node::Element(Element {
        children,
        ..around.clone()
    }));
    around.attributes.retain(|(name, _)| name != "id");
}

pub(crate) fn text_of(nodes: &[Node]) -> String {
    nodes
        .iter()
        .map(|node| match node {
            Node::Text(text) => text.clone(),
            Node::Element(element) => text_of(&element.children),
        })
        .collect()
}

pub(crate) fn write_nodes(nodes: &[Node], out: &mut String) {
    for node in nodes {
        match node {
            Node::Text(text) => out.push_str(text),
            Node::Element(element) => write_element(element, out),
        }
    }
}

fn write_element(element: &Element, out: &mut String) {
    out.push('<');
    out.push_str(&element.name);
    for (name, value) in &element.attributes {
        out.push(' ');
        out.push_str(name);
        out.push_str("=\"");
        out.push_str(&value.replace('<', "&lt;"));
        out.push('"');
    }
    if EMPTY.contains(&element.name.as_str()) {
        out.push_str("/>");
        return;
    }
    out.push('>');
    write_nodes(&element.children, out);
    out.push_str("</");
    out.push_str(&element.name);
    out.push('>');
}

pub(crate) fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xml(html: &str) -> String {
        let mut out = String::new();
        write_nodes(&parse(html), &mut out);
        out
    }

    #[test]
    fn html_becomes_xml_with_the_same_content() {
        for (html, expected) in [
            (
                "<!DOCTYPE html><p>One<br>two <em>three</em></p>",
                "<p>One<br/>two <em>three</em></p>",
            ),
            (
                "<img src=\"a.png\" alt><input disabled>",
                "<img src=\"a.png\" alt=\"\"/><input disabled=\"\"/>",
            ),
            (
                "<a title=\"a < b > c\" href=\"#x\">&amp;</a>",
                "<a title=\"a &lt; b > c\" href=\"#x\">&amp;</a>",
            ),
            (
                "<svg viewBox=\"0 0 1 1\"><path d=\"M 0 0\"/></svg>",
                "<svg viewBox=\"0 0 1 1\"><path d=\"M 0 0\"></path></svg>",
            ),
            ("<ul><li>One<li>Two", "<ul><li>One<li>Two</li></li></ul>"),
        ] {
            assert_eq!(xml(html), expected);
        }
    }

    #[test]
    fn a_style_keeps_its_text() {
        let nodes = parse("<head><style>a > b { color: red }</style></head><p>x</p>");

        let Node::Element(head) = &nodes[0] else {
            panic!("the head is an element");
        };
        assert_eq!(text_of(&head.children), "a > b { color: red }");
        assert_eq!(text_of(&nodes[1..]), "x");
    }

    #[test]
    fn attributes_change_and_elements_are_visited_in_order() {
        let mut nodes = parse("<p id=\"a\"><b></b></p><i></i>");
        let mut names = Vec::new();

        visit(&mut nodes, &mut |element| {
            names.push(element.name.clone());
            element.set("id", "new");
        });

        assert_eq!(names, ["p", "b", "i"]);
        let Node::Element(first) = &nodes[0] else {
            panic!("the paragraph is an element");
        };
        assert_eq!(first.attribute("id"), Some("new"));
        assert_eq!(first.attributes.len(), 1);
        assert!(parse(" \n")[0].is_blank());
        assert_eq!(escaped("a < \"b\" & c"), "a &lt; &quot;b&quot; &amp; c");
    }

    fn outside(html: &str) -> String {
        let mut out = String::new();
        write_nodes(&blocks_outside_text(parse(html)), &mut out);
        out
    }

    #[test]
    fn a_text_element_goes_into_each_paragraph_that_it_contains() {
        assert_eq!(
            outside("<div><em id=\"a\"><p>One <b>two</b></p><p>Three</p></em></div>"),
            "<div><p><em id=\"a\">One <b>two</b></em></p><p><em>Three</em></p></div>"
        );
    }

    #[test]
    fn a_text_element_goes_around_the_text_between_two_blocks() {
        assert_eq!(
            outside("<strong>One<ul> <li>Two</li> </ul>three</strong>"),
            "<strong>One</strong><ul><li><strong>Two</strong></li></ul><strong>three</strong>"
        );
    }

    #[test]
    fn a_paragraph_ends_before_a_block_and_starts_again_after_it() {
        assert_eq!(
            outside(
                "<p id=\"a\">One<ul><li>Two</li></ul><span>&#x20;</span><em><p>Three</p></em> four</p>"
            ),
            "<p id=\"a\">One</p><ul><li>Two</li></ul><p><em>Three</em></p><p> four</p>"
        );
    }

    #[test]
    fn text_elements_without_blocks_do_not_change() {
        let html = "<p><em>One <strong>two</strong></em></p>";

        assert_eq!(outside(html), html);
    }
}
