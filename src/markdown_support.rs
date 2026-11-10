use markdown::{ParseOptions, mdast::Node};
use std::{collections::HashMap, ops::Range};

#[derive(Clone, Copy, Default)]
pub struct Format {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: bool,
    pub muted: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Paragraph,
    Heading(u8),
    Code,
    Rule,
    TableRow,
}
#[derive(Clone)]
pub struct Mapping {
    pub source: Range<usize>,
    pub display: Range<usize>,
}
#[derive(Clone)]
pub struct Block {
    pub kind: Kind,
    pub text: String,
    pub map: Vec<Mapping>,
    pub formats: Vec<(Range<usize>, Format)>,
    pub links: Vec<(Range<usize>, String)>,
    pub depth: usize,
    pub quote: bool,
    pub marker: Option<String>,
}
impl Block {
    fn new(kind: Kind, depth: usize, quote: bool, marker: Option<String>) -> Self {
        Self {
            kind,
            text: String::new(),
            map: vec![],
            formats: vec![],
            links: vec![],
            depth,
            quote,
            marker,
        }
    }
    pub fn project(&self, range: Range<usize>) -> Option<Range<usize>> {
        let mut spans = self
            .map
            .iter()
            .filter(|m| m.source.start < range.end && m.source.end > range.start)
            .map(|m| {
                if m.source.len() == m.display.len() {
                    m.display.start + range.start.max(m.source.start) - m.source.start
                        ..m.display.start + range.end.min(m.source.end) - m.source.start
                } else {
                    m.display.clone()
                }
            });
        let first = spans.next()?;
        let start = first.start;
        let end = spans.last().map_or(first.end, |r| r.end);
        Some(start..end)
    }
    fn append(&mut self, value: &str, source: Range<usize>, raw: &str, format: Format, soft: bool) {
        if raw == value {
            let start = self.text.len();
            if soft {
                self.text.push_str(&value.replace('\n', " "));
            } else {
                self.text.push_str(value);
            }
            if self.text.len() > start {
                self.map.push(Mapping {
                    source,
                    display: start..self.text.len(),
                });
                self.formats.push((start..self.text.len(), format));
            }
            return;
        }
        let mut units = Vec::new();
        let mut cursor = 0;
        while cursor < raw.len() {
            let ch = raw[cursor..].chars().next().unwrap();
            if !format.code && ch == '\\' {
                if let Some(next) = raw[cursor + 1..]
                    .chars()
                    .next()
                    .filter(|c| c.is_ascii_punctuation())
                {
                    units.push((next, cursor..cursor + 1 + next.len_utf8()));
                    cursor += 1 + next.len_utf8();
                    continue;
                }
            }
            if !format.code && ch == '&' {
                if let Some(end) = raw[cursor..].find(';').filter(|end| *end <= 40) {
                    let entity = &raw[cursor..cursor + end + 1];
                    let decoded = decode_entity(entity);
                    if decoded != entity {
                        units.extend(decoded.chars().map(|c| (c, cursor..cursor + end + 1)));
                        cursor += end + 1;
                        continue;
                    }
                }
            }
            units.push((ch, cursor..cursor + ch.len_utf8()));
            cursor += ch.len_utf8();
        }
        let start = self.text.len();
        let mut next = 0;
        for ch in value.chars() {
            let found =
                units.iter().enumerate().skip(next).find(|(_, (c, _))| {
                    *c == ch || (format.code && c.is_whitespace() && ch == ' ')
                });
            let range = if let Some((index, (_, range))) = found {
                next = index + 1;
                source.start + range.start..source.start + range.end
            } else {
                source.clone()
            };
            let display = self.text.len();
            self.text.push(if soft && ch == '\n' { ' ' } else { ch });
            self.map.push(Mapping {
                source: range,
                display: display..self.text.len(),
            });
        }
        if self.text.len() > start {
            self.formats.push((start..self.text.len(), format));
        }
    }
}
fn decode_entity(raw: &str) -> String {
    fn value(n: &Node) -> Option<String> {
        if let Node::Text(t) = n {
            return Some(t.value.clone());
        }
        n.children()?.iter().find_map(value)
    }
    markdown::to_mdast(raw, &ParseOptions::gfm())
        .ok()
        .as_ref()
        .and_then(value)
        .unwrap_or_else(|| raw.into())
}
fn range(node: &Node) -> Range<usize> {
    node.position()
        .map(|p| p.start.offset..p.end.offset)
        .unwrap_or(0..0)
}

pub struct MarkdownDocument {
    pub source: String,
    pub blocks: Vec<Block>,
    pub editor_formats: Vec<(Range<usize>, Format)>,
    definitions: HashMap<String, String>,
}
impl MarkdownDocument {
    pub fn parse(source: &str) -> Self {
        let mut doc = Self {
            source: source.into(),
            blocks: vec![],
            editor_formats: vec![],
            definitions: HashMap::new(),
        };
        if let Ok(root) = markdown::to_mdast(source, &ParseOptions::gfm()) {
            doc.collect_definitions(&root);
            doc.blocks(&root, 0, false, None);
        } else {
            let mut block = Block::new(Kind::Paragraph, 0, false, None);
            block.append(source, 0..source.len(), source, Format::default(), false);
            doc.blocks.push(block);
        }
        doc
    }
    fn collect_definitions(&mut self, node: &Node) {
        if let Node::Definition(d) = node {
            self.definitions
                .entry(d.identifier.to_lowercase())
                .or_insert_with(|| d.url.clone());
        }
        if let Some(children) = node.children() {
            for n in children {
                self.collect_definitions(n);
            }
        }
    }
    fn blocks(&mut self, node: &Node, depth: usize, quote: bool, marker: Option<String>) {
        match node {
            Node::Root(n) => {
                for child in &n.children {
                    self.blocks(child, depth, quote, None);
                }
            }
            Node::Blockquote(n) => {
                for child in &n.children {
                    self.blocks(child, depth, true, marker.clone());
                }
            }
            Node::List(n) => {
                for (index, child) in n.children.iter().enumerate() {
                    let prefix = if let Node::ListItem(item) = child {
                        item.checked
                            .map(|checked| if checked { "☑".into() } else { "☐".into() })
                    } else {
                        None
                    };
                    let prefix = prefix.unwrap_or_else(|| {
                        if n.ordered {
                            format!("{}.", n.start.unwrap_or(1) + index as u32)
                        } else {
                            "•".into()
                        }
                    });
                    self.blocks(child, depth + 1, quote, Some(prefix));
                }
            }
            Node::ListItem(n) => {
                for (index, child) in n.children.iter().enumerate() {
                    self.blocks(
                        child,
                        depth,
                        quote,
                        if index == 0 { marker.clone() } else { None },
                    );
                }
            }
            Node::Paragraph(_) | Node::Heading(_) | Node::TableCell(_) => {
                let kind = if let Node::Heading(n) = node {
                    Kind::Heading(n.depth)
                } else {
                    Kind::Paragraph
                };
                let mut block = Block::new(kind.clone(), depth, quote, marker);
                let format = Format {
                    bold: matches!(kind, Kind::Heading(_)),
                    ..Default::default()
                };
                if format.bold {
                    self.editor_formats.push((range(node), format));
                }
                if let Some(children) = node.children() {
                    for child in children {
                        self.inline(child, &mut block, format);
                    }
                }
                self.blocks.push(block);
            }
            Node::Code(n) => {
                let mut block = Block::new(Kind::Code, depth, quote, marker);
                let r = range(node);
                let raw = self.source.get(r.clone()).unwrap_or("");
                let start = {
                    if raw.trim_start().starts_with("```") || raw.trim_start().starts_with("~~~") {
                        r.start + raw.find('\n').map_or(0, |i| i + 1)
                    } else {
                        r.start
                    }
                };
                block.append(
                    &n.value,
                    start..r.end,
                    self.source.get(start..r.end).unwrap_or(raw),
                    Format {
                        code: true,
                        ..Default::default()
                    },
                    false,
                );
                self.editor_formats.push((
                    r,
                    Format {
                        code: true,
                        ..Default::default()
                    },
                ));
                self.blocks.push(block);
            }
            Node::ThematicBreak(_) => {
                self.blocks
                    .push(Block::new(Kind::Rule, depth, quote, marker))
            }
            Node::Table(n) => {
                for (index, row) in n.children.iter().enumerate() {
                    let mut block = Block::new(Kind::TableRow, depth, quote, None);
                    if let Some(cells) = row.children() {
                        for (cell_index, cell) in cells.iter().enumerate() {
                            if cell_index > 0 {
                                block.text.push_str("   │   ");
                            }
                            if let Some(children) = cell.children() {
                                for child in children {
                                    self.inline(
                                        child,
                                        &mut block,
                                        Format {
                                            bold: index == 0,
                                            ..Default::default()
                                        },
                                    );
                                }
                            }
                        }
                    }
                    if index == 0 {
                        block.formats.push((
                            0..block.text.len(),
                            Format {
                                bold: true,
                                ..Default::default()
                            },
                        ));
                    }
                    self.blocks.push(block);
                }
            }
            Node::Definition(_) => {}
            _ => {
                if let Some(children) = node.children() {
                    for child in children {
                        self.blocks(child, depth, quote, marker.clone());
                    }
                } else {
                    let r = range(node);
                    if let Some(raw) = self.source.get(r.clone()).filter(|s| !s.is_empty()) {
                        let mut block = Block::new(Kind::Paragraph, depth, quote, marker);
                        block.append(raw, r, raw, Format::default(), false);
                        self.blocks.push(block);
                    }
                }
            }
        }
    }
    fn inline(&mut self, node: &Node, block: &mut Block, mut format: Format) {
        let r = range(node);
        let start = block.text.len();
        match node {
            Node::Text(n) => block.append(
                &n.value,
                r.clone(),
                self.source.get(r.clone()).unwrap_or(""),
                format,
                true,
            ),
            Node::Strong(_)
            | Node::Emphasis(_)
            | Node::Delete(_)
            | Node::Link(_)
            | Node::LinkReference(_) => {
                match node {
                    Node::Strong(_) => format.bold = true,
                    Node::Emphasis(_) => format.italic = true,
                    Node::Delete(_) => format.strike = true,
                    Node::Link(_) | Node::LinkReference(_) => format.link = true,
                    _ => {}
                }
                self.editor_formats.push((r.clone(), format));
                if let Some(children) = node.children() {
                    for child in children {
                        self.inline(child, block, format);
                    }
                }
                let url = match node {
                    Node::Link(n) => Some(n.url.clone()),
                    Node::LinkReference(n) => {
                        self.definitions.get(&n.identifier.to_lowercase()).cloned()
                    }
                    _ => None,
                };
                if let Some(url) = url {
                    if block.text.len() > start {
                        block.links.push((start..block.text.len(), url));
                    }
                }
            }
            Node::InlineCode(n) => {
                format.code = true;
                self.editor_formats.push((r.clone(), format));
                let raw = self.source.get(r.clone()).unwrap_or("");
                let ticks = raw.chars().take_while(|c| *c == '`').count();
                let inner = r.start + ticks..r.end.saturating_sub(ticks);
                block.append(
                    &n.value,
                    inner.clone(),
                    self.source.get(inner).unwrap_or(raw),
                    format,
                    false,
                );
            }
            Node::Break(_) => block.append(
                "\n",
                r.clone(),
                self.source.get(r).unwrap_or(""),
                format,
                false,
            ),
            Node::Image(n) => {
                format.link = true;
                let label = if n.alt.is_empty() { "image" } else { &n.alt };
                block.append(
                    label,
                    r.clone(),
                    self.source.get(r).unwrap_or(""),
                    format,
                    false,
                );
                block.links.push((start..block.text.len(), n.url.clone()));
            }
            Node::ImageReference(n) => {
                format.link = true;
                let label = if n.alt.is_empty() { "image" } else { &n.alt };
                block.append(
                    label,
                    r.clone(),
                    self.source.get(r).unwrap_or(""),
                    format,
                    false,
                );
                if let Some(url) = self.definitions.get(&n.identifier.to_lowercase()) {
                    block.links.push((start..block.text.len(), url.clone()));
                }
            }
            _ => {
                if let Some(children) = node.children() {
                    for child in children {
                        self.inline(child, block, format);
                    }
                } else {
                    if let Some(raw) = self.source.get(r.clone()) {
                        block.append(raw, r, raw, format, false);
                    }
                }
            }
        }
    }
}

pub fn safe_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn headings_links_nested_bullets_and_task_lists_render_without_syntax() {
        let source = "## Plans for **café** 🪴\n\nRead [the guide](https://example.com).\n\n- First **point**\n  - Nested point\n- [x] Finished\n\n3. Third\n4. Fourth\n";
        let doc = MarkdownDocument::parse(source);
        assert_eq!(doc.source, source);
        assert_eq!(doc.blocks[0].kind, Kind::Heading(2));
        assert_eq!(doc.blocks[0].text, "Plans for café 🪴");
        assert_eq!(doc.blocks[1].text, "Read the guide.");
        assert_eq!(doc.blocks[1].links[0].1, "https://example.com");
        let bullets: Vec<_> = doc
            .blocks
            .iter()
            .filter_map(|b| b.marker.as_deref())
            .collect();
        assert_eq!(bullets, vec!["•", "•", "☑", "3.", "4."]);
        assert_eq!(
            doc.blocks
                .iter()
                .find(|b| b.text == "Nested point")
                .unwrap()
                .depth,
            2
        );
        let start = source.find("café").unwrap();
        let mapped = doc.blocks[0].project(start..start + "café".len()).unwrap();
        assert_eq!(&doc.blocks[0].text[mapped], "café");
    }
    #[test]
    fn source_maps_preserve_unicode_entities_escapes_and_link_labels() {
        let source = "A **café 🪴** and [guide](https://example.com). R&amp;D and \\*literal\\*. `a  b`.\n\n[reference][docs]\n\n[docs]: https://example.com\n";
        let doc = MarkdownDocument::parse(source);
        assert_eq!(
            doc.blocks[0].text,
            "A café 🪴 and guide. R&D and *literal*. a  b."
        );
        for (raw, visible) in [
            ("café 🪴", "café 🪴"),
            ("&amp;", "&"),
            ("\\*literal\\*", "*literal*"),
            ("[guide](https://example.com)", "guide"),
        ] {
            let start = source.find(raw).unwrap();
            let mapped = doc.blocks[0].project(start..start + raw.len()).unwrap();
            assert_eq!(&doc.blocks[0].text[mapped], visible);
        }
        assert_eq!(doc.blocks[1].text, "reference");
        assert_eq!(doc.blocks[1].links[0].1, "https://example.com");
        assert_eq!(doc.blocks.len(), 2);
    }
    #[test]
    fn code_block_quotes_rules_and_unfinished_markup_keep_their_text() {
        let source = "> A *quiet* thought.\n\n```rust\nlet café = 1;\nprintln!(\"hi\");\n```\n\n---\n\nAn **unfinished thought";
        let doc = MarkdownDocument::parse(source);
        assert!(doc.blocks[0].quote);
        assert_eq!(doc.blocks[0].text, "A quiet thought.");
        assert_eq!(doc.blocks[1].kind, Kind::Code);
        assert_eq!(doc.blocks[1].text, "let café = 1;\nprintln!(\"hi\");");
        assert_eq!(doc.blocks[2].kind, Kind::Rule);
        assert_eq!(doc.blocks[3].text, "An **unfinished thought");
        assert!(safe_url("https://example.com"));
        assert!(safe_url("mailto:hello@example.com"));
        assert!(!safe_url("javascript:alert(1)"));
        let code = "```rust\nrust\n```";
        let parsed = MarkdownDocument::parse(code);
        let start = code.rfind("rust").unwrap();
        assert_eq!(parsed.blocks[0].project(start..start + 4), Some(0..4));
    }
}
