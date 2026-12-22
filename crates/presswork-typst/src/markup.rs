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
}
