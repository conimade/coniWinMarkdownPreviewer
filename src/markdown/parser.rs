use pulldown_cmark::{Alignment as PdAlignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// A styled inline text fragment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSpan {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strikethrough: bool,
    pub code: bool,
    pub link_url: Option<String>,
}

/// Table column alignment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Alignment {
    Left,
    Center,
    Right,
    None,
}

/// A semantic Markdown block.
#[derive(Debug, Clone, PartialEq)]
pub enum DocBlock {
    Heading {
        level: u8,
        spans: Vec<TextSpan>,
    },
    Paragraph {
        spans: Vec<TextSpan>,
    },
    CodeBlock {
        language: Option<String>,
        code: String,
    },
    BlockQuote {
        blocks: Vec<DocBlock>,
    },
    ListItem {
        ordered: bool,
        index: u64,
        depth: u16,
        spans: Vec<TextSpan>,
    },
    Table {
        alignments: Vec<Alignment>,
        headers: Vec<Vec<TextSpan>>,
        rows: Vec<Vec<Vec<TextSpan>>>,
    },
    ThematicBreak,
}

fn heading_level_to_u8(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn collect_inline(events: &[Event], i: &mut usize, is_end: impl Fn(&Event) -> bool) -> Vec<TextSpan> {
    let mut spans = Vec::new();
    let mut bold = false;
    let mut italic = false;
    let mut strike = false;
    let mut link: Option<String> = None;

    while *i < events.len() && !is_end(&events[*i]) {
        match &events[*i] {
            Event::Start(Tag::Strong) => {
                bold = true;
                *i += 1;
            }
            Event::End(TagEnd::Strong) => {
                bold = false;
                *i += 1;
            }
            Event::Start(Tag::Emphasis) => {
                italic = true;
                *i += 1;
            }
            Event::End(TagEnd::Emphasis) => {
                italic = false;
                *i += 1;
            }
            Event::Start(Tag::Strikethrough) => {
                strike = true;
                *i += 1;
            }
            Event::End(TagEnd::Strikethrough) => {
                strike = false;
                *i += 1;
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                link = Some(dest_url.to_string());
                *i += 1;
            }
            Event::End(TagEnd::Link) => {
                link = None;
                *i += 1;
            }
            Event::Code(t) => {
                spans.push(TextSpan {
                    text: t.to_string(),
                    bold: false,
                    italic: false,
                    strikethrough: false,
                    code: true,
                    link_url: link.clone(),
                });
                *i += 1;
            }
            Event::Text(t) => {
                spans.push(TextSpan {
                    text: t.to_string(),
                    bold,
                    italic,
                    strikethrough: strike,
                    code: false,
                    link_url: link.clone(),
                });
                *i += 1;
            }
            Event::SoftBreak | Event::HardBreak => {
                spans.push(TextSpan {
                    text: "\n".to_string(),
                    bold,
                    italic,
                    strikethrough: strike,
                    code: false,
                    link_url: link.clone(),
                });
                *i += 1;
            }
            _ => {
                *i += 1;
            }
        }
    }
    spans
}

fn parse_list_items(
    events: &[Event],
    i: &mut usize,
    ordered: bool,
    start: u64,
    depth: u16,
    out: &mut Vec<DocBlock>,
) {
    let mut idx = start;
    while *i < events.len() && !matches!(events[*i], Event::End(TagEnd::List(_))) {
        if let Event::Start(Tag::Item) = &events[*i] {
            *i += 1;
            let mut spans = Vec::new();
            let mut bold = false;
            let mut italic = false;
            let mut strike = false;
            let mut link: Option<String> = None;
            let mut item_pushed = false;

            while *i < events.len() && !matches!(events[*i], Event::End(TagEnd::Item)) {
                match &events[*i] {
                    Event::Start(Tag::Paragraph) => {
                        *i += 1;
                    }
                    Event::End(TagEnd::Paragraph) => {
                        *i += 1;
                    }
                    Event::Start(Tag::Strong) => {
                        bold = true;
                        *i += 1;
                    }
                    Event::End(TagEnd::Strong) => {
                        bold = false;
                        *i += 1;
                    }
                    Event::Start(Tag::Emphasis) => {
                        italic = true;
                        *i += 1;
                    }
                    Event::End(TagEnd::Emphasis) => {
                        italic = false;
                        *i += 1;
                    }
                    Event::Start(Tag::Strikethrough) => {
                        strike = true;
                        *i += 1;
                    }
                    Event::End(TagEnd::Strikethrough) => {
                        strike = false;
                        *i += 1;
                    }
                    Event::Start(Tag::Link { dest_url, .. }) => {
                        link = Some(dest_url.to_string());
                        *i += 1;
                    }
                    Event::End(TagEnd::Link) => {
                        link = None;
                        *i += 1;
                    }
                    Event::Code(t) => {
                        spans.push(TextSpan {
                            text: t.to_string(),
                            bold: false,
                            italic: false,
                            strikethrough: false,
                            code: true,
                            link_url: link.clone(),
                        });
                        *i += 1;
                    }
                    Event::Text(t) => {
                        spans.push(TextSpan {
                            text: t.to_string(),
                            bold,
                            italic,
                            strikethrough: strike,
                            code: false,
                            link_url: link.clone(),
                        });
                        *i += 1;
                    }
                    Event::SoftBreak | Event::HardBreak => {
                        spans.push(TextSpan {
                            text: "\n".to_string(),
                            bold,
                            italic,
                            strikethrough: strike,
                            code: false,
                            link_url: link.clone(),
                        });
                        *i += 1;
                    }
                    Event::Start(Tag::List(first)) => {
                        let nested_ordered = first.is_some();
                        let nested_start = if nested_ordered {
                            first.unwrap_or(1)
                        } else {
                            0
                        };
                        out.push(DocBlock::ListItem {
                            ordered,
                            index: idx,
                            depth,
                            spans: std::mem::take(&mut spans),
                        });
                        item_pushed = true;
                        idx += 1;
                        *i += 1; // consume Start(List)
                        parse_list_items(events, i, nested_ordered, nested_start, depth + 1, out);
                        if *i < events.len() && matches!(events[*i], Event::End(TagEnd::List(_))) {
                            *i += 1;
                        }
                    }
                    _ => {
                        *i += 1;
                    }
                }
            }

            if *i < events.len() && matches!(events[*i], Event::End(TagEnd::Item)) {
                *i += 1;
            }
            if !item_pushed {
                out.push(DocBlock::ListItem {
                    ordered,
                    index: idx,
                    depth,
                    spans,
                });
                idx += 1;
            }
        } else {
            *i += 1;
        }
    }
}

fn parse_blocks(events: &[Event], i: &mut usize, stop: fn(&Event) -> bool) -> Vec<DocBlock> {
    let mut blocks = Vec::new();
    while *i < events.len() && !stop(&events[*i]) {
        match &events[*i] {
            Event::Start(Tag::Heading { level, .. }) => {
                *i += 1;
                let lvl = heading_level_to_u8(*level);
                let spans = collect_inline(events, i, |e| {
                    matches!(e, Event::End(TagEnd::Heading(_)))
                });
                if *i < events.len() {
                    *i += 1;
                }
                blocks.push(DocBlock::Heading {
                    level: lvl,
                    spans,
                });
            }
            Event::Start(Tag::Paragraph) => {
                *i += 1;
                let spans = collect_inline(events, i, |e| {
                    matches!(e, Event::End(TagEnd::Paragraph))
                });
                if *i < events.len() {
                    *i += 1;
                }
                if !spans.is_empty() {
                    blocks.push(DocBlock::Paragraph { spans });
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                *i += 1;
                let language = match kind {
                    CodeBlockKind::Fenced(lang) => {
                        let l = lang.to_string();
                        if l.is_empty() {
                            None
                        } else {
                            Some(l)
                        }
                    }
                    CodeBlockKind::Indented => None,
                };
                let mut code = String::new();
                while *i < events.len() && !matches!(events[*i], Event::End(TagEnd::CodeBlock)) {
                    match &events[*i] {
                        Event::Text(t) => code.push_str(t),
                        Event::SoftBreak | Event::HardBreak => code.push('\n'),
                        _ => {}
                    }
                    *i += 1;
                }
                if *i < events.len() {
                    *i += 1;
                }
                blocks.push(DocBlock::CodeBlock { language, code });
            }
            Event::Start(Tag::BlockQuote(_)) => {
                *i += 1;
                let inner = parse_blocks(events, i, |e| {
                    matches!(e, Event::End(TagEnd::BlockQuote(_)))
                });
                if *i < events.len() {
                    *i += 1;
                }
                blocks.push(DocBlock::BlockQuote { blocks: inner });
            }
            Event::Start(Tag::List(first)) => {
                let ordered = first.is_some();
                let start = if ordered {
                    first.unwrap_or(1)
                } else {
                    0
                };
                *i += 1;
                parse_list_items(events, i, ordered, start, 0, &mut blocks);
                if *i < events.len() && matches!(events[*i], Event::End(TagEnd::List(_))) {
                    *i += 1;
                }
            }
            Event::Start(Tag::Table(aligns)) => {
                *i += 1;
                let alignments: Vec<Alignment> = aligns
                    .iter()
                    .map(|a| match a {
                        PdAlignment::Left => Alignment::Left,
                        PdAlignment::Center => Alignment::Center,
                        PdAlignment::Right => Alignment::Right,
                        PdAlignment::None => Alignment::None,
                    })
                    .collect();
                let mut headers: Vec<Vec<TextSpan>> = Vec::new();
                let mut rows: Vec<Vec<Vec<TextSpan>>> = Vec::new();
                let mut current_row: Vec<Vec<TextSpan>> = Vec::new();
                let mut current_cell: Vec<TextSpan> = Vec::new();
                let mut in_head = false;
                let mut bold = false;
                let mut italic = false;
                let mut strike = false;
                let mut link: Option<String> = None;

                while *i < events.len() && !matches!(events[*i], Event::End(TagEnd::Table)) {
                    match &events[*i] {
                                                Event::Start(Tag::TableHead) => {
                            in_head = true;
                            *i += 1;
                        }
                        Event::End(TagEnd::TableHead) => {
                            if !current_row.is_empty() && headers.is_empty() {
                                headers = std::mem::take(&mut current_row);
                            }
                            current_row = Vec::new();
                            in_head = false;
                            *i += 1;
                        }
                        Event::Start(Tag::TableRow) => {
                            current_row = Vec::new();
                            *i += 1;
                        }
                        Event::End(TagEnd::TableRow) => {
                            let row = std::mem::take(&mut current_row);
                            if in_head {
                                if headers.is_empty() {
                                    headers = row;
                                }
                            } else {
                                rows.push(row);
                            }
                            *i += 1;
                        }
                        Event::Start(Tag::TableCell) => {
                            current_cell = Vec::new();
                            bold = false;
                            italic = false;
                            strike = false;
                            link = None;
                            *i += 1;
                        }
                        Event::End(TagEnd::TableCell) => {
                            current_row.push(std::mem::take(&mut current_cell));
                            *i += 1;
                        }
                        Event::Start(Tag::Strong) => {
                            bold = true;
                            *i += 1;
                        }
                        Event::End(TagEnd::Strong) => {
                            bold = false;
                            *i += 1;
                        }
                        Event::Start(Tag::Emphasis) => {
                            italic = true;
                            *i += 1;
                        }
                        Event::End(TagEnd::Emphasis) => {
                            italic = false;
                            *i += 1;
                        }
                        Event::Start(Tag::Strikethrough) => {
                            strike = true;
                            *i += 1;
                        }
                        Event::End(TagEnd::Strikethrough) => {
                            strike = false;
                            *i += 1;
                        }
                        Event::Start(Tag::Link { dest_url, .. }) => {
                            link = Some(dest_url.to_string());
                            *i += 1;
                        }
                        Event::End(TagEnd::Link) => {
                            link = None;
                            *i += 1;
                        }
                        Event::Code(t) => {
                            current_cell.push(TextSpan {
                                text: t.to_string(),
                                bold: false,
                                italic: false,
                                strikethrough: false,
                                code: true,
                                link_url: link.clone(),
                            });
                            *i += 1;
                        }
                        Event::Text(t) => {
                            current_cell.push(TextSpan {
                                text: t.to_string(),
                                bold,
                                italic,
                                strikethrough: strike,
                                code: false,
                                link_url: link.clone(),
                            });
                            *i += 1;
                        }
                        Event::SoftBreak | Event::HardBreak => {
                            current_cell.push(TextSpan {
                                text: "\n".to_string(),
                                bold,
                                italic,
                                strikethrough: strike,
                                code: false,
                                link_url: link.clone(),
                            });
                            *i += 1;
                        }
                        _ => {
                            *i += 1;
                        }
                    }
                }
                if *i < events.len() {
                    *i += 1;
                }
                blocks.push(DocBlock::Table {
                    alignments,
                    headers,
                    rows,
                });
            }
            Event::Rule => {
                blocks.push(DocBlock::ThematicBreak);
                *i += 1;
            }
            _ => {
                *i += 1;
            }
        }
    }
    blocks
}

/// Parse Markdown text into a flat list of semantic blocks.
pub fn parse_markdown(input: &str) -> Vec<DocBlock> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_HEADING_ATTRIBUTES);

    let parser = Parser::new_ext(input, options);
    let events: Vec<Event> = parser.collect();
    let mut i = 0;
    parse_blocks(&events, &mut i, |_| false)
}

/// Alias for [`parse_markdown`].
pub fn parse(input: &str) -> Vec<DocBlock> {
    parse_markdown(input)
}

/// Alias for [`parse_markdown`].
pub fn parse_to_blocks(input: &str) -> Vec<DocBlock> {
    parse_markdown(input)
}

/// Alias for [`parse_markdown`].
pub fn to_doc_blocks(input: &str) -> Vec<DocBlock> {
    parse_markdown(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_and_paragraph() {
        let md = "# Title\n\nHello **world** and *rust*.\n";
        let blocks = parse_markdown(md);
        assert_eq!(blocks.len(), 2);
        match &blocks[0] {
            DocBlock::Heading { level, spans } => {
                assert_eq!(*level, 1);
                assert_eq!(spans[0].text, "Title");
            }
            _ => panic!("expected heading"),
        }
        match &blocks[1] {
            DocBlock::Paragraph { spans } => {
                assert!(spans.iter().any(|s| s.bold && s.text == "world"));
                assert!(spans.iter().any(|s| s.italic && s.text == "rust"));
            }
            _ => panic!("expected paragraph"),
        }
    }

    #[test]
    fn code_block() {
        let md = "```rust\nfn main() {}\n```\n";
        let blocks = parse_markdown(md);
        assert_eq!(blocks.len(), 1);
        match &blocks[0] {
            DocBlock::CodeBlock { language, code } => {
                assert_eq!(language.as_deref(), Some("rust"));
                assert!(code.contains("fn main()"));
            }
            _ => panic!("expected code block"),
        }
    }

    #[test]
    fn blockquote() {
        let md = "> quoted line\n";
        let blocks = parse_markdown(md);
        assert_eq!(blocks.len(), 1);
        match &blocks[0] {
            DocBlock::BlockQuote { blocks } => {
                assert!(!blocks.is_empty());
            }
            _ => panic!("expected blockquote"),
        }
    }

    #[test]
    fn nested_list() {
        let md = "- item one\n  - nested\n- item two\n";
        let blocks = parse_markdown(md);
        let items: Vec<_> = blocks
            .iter()
            .filter(|b| matches!(b, DocBlock::ListItem { .. }))
            .collect();
        assert_eq!(items.len(), 3);
    }

    #[test]
    fn table() {
        let md = "| a | b |\n|---|---|\n| 1 | 2 |\n";
        let blocks = parse_markdown(md);
        assert_eq!(blocks.len(), 1);
        match &blocks[0] {
            DocBlock::Table { headers, rows, .. } => {
                assert_eq!(headers.len(), 2);
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0].len(), 2);
            }
            _ => panic!("expected table"),
        }
    }

    #[test]
    fn inline_styles() {
        let md = "text ~~del~~ and `code` and [link](http://x.com)\n";
        let blocks = parse_markdown(md);
        match &blocks[0] {
            DocBlock::Paragraph { spans } => {
                assert!(spans.iter().any(|s| s.strikethrough));
                assert!(spans.iter().any(|s| s.code));
                assert!(spans.iter().any(|s| s.link_url.is_some()));
            }
            _ => panic!("expected paragraph"),
        }
    }

    #[test]
    fn thematic_break() {
        let md = "above\n\n---\n\nbelow\n";
        let blocks = parse_markdown(md);
        assert!(blocks.iter().any(|b| matches!(b, DocBlock::ThematicBreak)));
    }

    #[test]
    fn ordered_list_index() {
        let md = "1. first\n2. second\n";
        let blocks = parse_markdown(md);
        let items: Vec<_> = blocks
            .iter()
            .filter_map(|b| match b {
                DocBlock::ListItem { ordered, index, .. } if *ordered => Some(*index),
                _ => None,
            })
            .collect();
        assert_eq!(items, vec![1, 2]);
    }
}
