use std::collections::HashMap;
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::iter::Peekable;

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::document::{Block, Document, Inline, ResourceReference};

use super::plain_text::extract_explicit_metadata;

pub fn parse_markdown(input: &str) -> Document {
    let options = markdown_options();
    let mut events = Parser::new_ext(input, options).peekable();
    let mut resources = Vec::new();
    let mut resource_sources = ResourceSourceIndex::default();
    let blocks = parse_blocks(
        &mut events,
        None,
        &mut resources,
        Some(&mut resource_sources),
    );
    let mut document = Document {
        blocks,
        resources,
        ..Document::default()
    };
    extract_explicit_metadata(&mut document);
    document
}

pub(super) fn markdown_options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_MATH
}

pub(super) fn parse_blocks(
    events: &mut Peekable<Parser<'_>>,
    closing: Option<TagEnd>,
    resources: &mut Vec<ResourceReference>,
    mut resource_sources: Option<&mut ResourceSourceIndex>,
) -> Vec<Block> {
    let mut blocks = Vec::new();
    while let Some(event) = events.next() {
        match event {
            Event::End(end) if Some(end) == closing => break,
            Event::Start(Tag::Paragraph) => blocks.push(Block::Paragraph(parse_inlines(
                events,
                TagEnd::Paragraph,
                resources,
                resource_sources.as_deref_mut(),
            ))),
            Event::Start(Tag::Heading { level, .. }) => blocks.push(Block::Heading {
                level: heading_level(level),
                content: parse_inlines(
                    events,
                    TagEnd::Heading(level),
                    resources,
                    resource_sources.as_deref_mut(),
                ),
            }),
            Event::Start(Tag::CodeBlock(kind)) => {
                let language = match kind {
                    CodeBlockKind::Fenced(language) if !language.is_empty() => {
                        Some(language.to_string())
                    }
                    CodeBlockKind::Fenced(_) | CodeBlockKind::Indented => None,
                };
                let mut content = String::new();
                for code_event in events.by_ref() {
                    match code_event {
                        Event::End(TagEnd::CodeBlock) => break,
                        Event::Text(text) | Event::Code(text) | Event::Html(text) => {
                            content.push_str(&text)
                        }
                        Event::SoftBreak | Event::HardBreak => content.push('\n'),
                        _ => {}
                    }
                }
                blocks.push(Block::CodeBlock { content, language });
            }
            Event::Start(Tag::List(start)) => {
                let mut items = Vec::new();
                while let Some(item_event) = events.next() {
                    match item_event {
                        Event::Start(Tag::Item) => items.push(parse_blocks(
                            events,
                            Some(TagEnd::Item),
                            resources,
                            resource_sources.as_deref_mut(),
                        )),
                        Event::End(TagEnd::List(_)) => break,
                        _ => {}
                    }
                }
                blocks.push(Block::List {
                    ordered: start.is_some(),
                    start,
                    item_labels: Vec::new(),
                    items,
                });
            }
            Event::Start(Tag::BlockQuote(kind)) => blocks.push(Block::Quote(parse_blocks(
                events,
                Some(TagEnd::BlockQuote(kind)),
                resources,
                resource_sources.as_deref_mut(),
            ))),
            Event::Start(Tag::Table(_)) => blocks.push(parse_table(
                events,
                resources,
                resource_sources.as_deref_mut(),
            )),
            Event::Start(Tag::FootnoteDefinition(label)) => {
                blocks.push(Block::FootnoteDefinition {
                    label: label.to_string(),
                    content: parse_blocks(
                        events,
                        Some(TagEnd::FootnoteDefinition),
                        resources,
                        resource_sources.as_deref_mut(),
                    ),
                })
            }
            Event::Start(Tag::HtmlBlock) => {
                let mut html = String::new();
                for html_event in events.by_ref() {
                    match html_event {
                        Event::End(TagEnd::HtmlBlock) => break,
                        Event::Html(text) | Event::Text(text) | Event::InlineHtml(text) => {
                            html.push_str(&text)
                        }
                        _ => {}
                    }
                }
                blocks.push(Block::Paragraph(vec![Inline::Text(html)]));
            }
            Event::DisplayMath(formula) => blocks.push(Block::DisplayMath(formula.to_string())),
            Event::Rule => blocks.push(Block::HorizontalRule),
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) => {
                blocks.push(Block::Paragraph(vec![Inline::Text(text.to_string())]));
            }
            Event::End(_)
            | Event::Start(_)
            | Event::Code(_)
            | Event::InlineMath(_)
            | Event::FootnoteReference(_)
            | Event::SoftBreak
            | Event::HardBreak
            | Event::TaskListMarker(_) => {}
        }
    }
    blocks
}

fn parse_table(
    events: &mut Peekable<Parser<'_>>,
    resources: &mut Vec<ResourceReference>,
    mut resource_sources: Option<&mut ResourceSourceIndex>,
) -> Block {
    let mut rows = Vec::new();
    while let Some(event) = events.next() {
        match event {
            Event::End(TagEnd::Table) => break,
            Event::Start(Tag::TableHead) => rows.push(parse_table_row(
                events,
                TagEnd::TableHead,
                resources,
                resource_sources.as_deref_mut(),
            )),
            Event::Start(Tag::TableRow) => rows.push(parse_table_row(
                events,
                TagEnd::TableRow,
                resources,
                resource_sources.as_deref_mut(),
            )),
            _ => {}
        }
    }
    let headers = if rows.is_empty() {
        Vec::new()
    } else {
        rows.remove(0)
    };
    Block::Table { headers, rows }
}

fn parse_table_row(
    events: &mut Peekable<Parser<'_>>,
    closing: TagEnd,
    resources: &mut Vec<ResourceReference>,
    mut resource_sources: Option<&mut ResourceSourceIndex>,
) -> Vec<Vec<Inline>> {
    let mut cells = Vec::new();
    while let Some(event) = events.next() {
        match event {
            Event::End(end) if end == closing => break,
            Event::Start(Tag::TableCell) => cells.push(parse_inlines(
                events,
                TagEnd::TableCell,
                resources,
                resource_sources.as_deref_mut(),
            )),
            _ => {}
        }
    }
    cells
}

fn parse_inlines(
    events: &mut Peekable<Parser<'_>>,
    closing: TagEnd,
    resources: &mut Vec<ResourceReference>,
    mut resource_sources: Option<&mut ResourceSourceIndex>,
) -> Vec<Inline> {
    let mut inlines = Vec::new();
    while let Some(event) = events.next() {
        match event {
            Event::End(end) if end == closing => break,
            Event::Text(text) | Event::InlineHtml(text) | Event::Html(text) => {
                inlines.push(Inline::Text(text.to_string()))
            }
            Event::Code(text) => inlines.push(Inline::Code(text.to_string())),
            Event::InlineMath(formula) => inlines.push(Inline::Math(formula.to_string())),
            Event::FootnoteReference(label) => {
                inlines.push(Inline::FootnoteReference(label.to_string()))
            }
            Event::SoftBreak => inlines.push(Inline::Text(" ".into())),
            Event::HardBreak => inlines.push(Inline::LineBreak),
            Event::Start(Tag::Emphasis) => inlines.push(Inline::Emphasis(parse_inlines(
                events,
                TagEnd::Emphasis,
                resources,
                resource_sources.as_deref_mut(),
            ))),
            Event::Start(Tag::Strong) => inlines.push(Inline::Strong(parse_inlines(
                events,
                TagEnd::Strong,
                resources,
                resource_sources.as_deref_mut(),
            ))),
            Event::Start(Tag::Strikethrough) => inlines.push(Inline::Strikethrough(parse_inlines(
                events,
                TagEnd::Strikethrough,
                resources,
                resource_sources.as_deref_mut(),
            ))),
            Event::Start(Tag::Link {
                dest_url, title, ..
            }) => {
                let content = parse_inlines(
                    events,
                    TagEnd::Link,
                    resources,
                    resource_sources.as_deref_mut(),
                );
                inlines.push(Inline::Link {
                    target: dest_url.to_string(),
                    title: if title.is_empty() {
                        None
                    } else {
                        Some(title.to_string())
                    },
                    content,
                });
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                let source = dest_url.to_string();
                let alt = parse_inlines(
                    events,
                    TagEnd::Image,
                    resources,
                    resource_sources.as_deref_mut(),
                );
                register_resource(&source, resources, resource_sources.as_deref_mut());
                inlines.push(Inline::Image { source, alt });
            }
            Event::TaskListMarker(checked) => {
                inlines.push(Inline::Text(if checked { "[x] " } else { "[ ] " }.into()))
            }
            Event::Start(tag) => {
                let end = tag.to_end();
                inlines.extend(parse_inlines(
                    events,
                    end,
                    resources,
                    resource_sources.as_deref_mut(),
                ));
            }
            Event::End(_) | Event::DisplayMath(_) | Event::Rule => {}
        }
    }
    inlines
}

fn heading_level(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

#[derive(Default)]
pub(super) struct ResourceSourceIndex {
    first_indices: HashMap<u64, usize>,
    collision_indices: HashMap<u64, Vec<usize>>,
    hasher: RandomState,
}

impl ResourceSourceIndex {
    fn insert(&mut self, source: &str, resources: &mut Vec<ResourceReference>) {
        self.insert_with_hash(self.hasher.hash_one(source), source, resources);
    }

    fn insert_with_hash(
        &mut self,
        hash: u64,
        source: &str,
        resources: &mut Vec<ResourceReference>,
    ) {
        if let Some(&first_index) = self.first_indices.get(&hash) {
            if resources[first_index].source == source
                || self.collision_indices.get(&hash).is_some_and(|indices| {
                    indices
                        .iter()
                        .any(|&index| resources[index].source == source)
                })
            {
                return;
            }

            let index = resources.len();
            resources.push(ResourceReference {
                source: source.to_owned(),
            });
            self.collision_indices.entry(hash).or_default().push(index);
            return;
        }

        let index = resources.len();
        resources.push(ResourceReference {
            source: source.to_owned(),
        });
        self.first_indices.insert(hash, index);
    }
}

fn register_resource(
    source: &str,
    resources: &mut Vec<ResourceReference>,
    resource_sources: Option<&mut ResourceSourceIndex>,
) {
    if let Some(resource_sources) = resource_sources {
        resource_sources.insert(source, resources);
    } else if !resources.iter().any(|resource| resource.source == source) {
        resources.push(ResourceReference {
            source: source.to_owned(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{ResourceSourceIndex, parse_markdown};
    use crate::document::{Block, ResourceReference};

    #[test]
    fn markdown_resources_keep_order_and_deduplicate_repeated_images() {
        let document = parse_markdown(
            "![first](assets/shared.png)\n\n![second](assets/other.png)\n\n![third](assets/shared.png)",
        );

        let sources = document
            .resources
            .iter()
            .map(|resource| resource.source.as_str())
            .collect::<Vec<_>>();
        assert_eq!(sources, ["assets/shared.png", "assets/other.png"]);

        let image_count = document
            .blocks
            .iter()
            .filter_map(|block| match block {
                Block::Paragraph(inlines) => Some(inlines),
                _ => None,
            })
            .flatten()
            .filter(|inline| matches!(inline, crate::document::Inline::Image { .. }))
            .count();
        assert_eq!(image_count, 3);
    }

    #[test]
    fn resource_index_keeps_distinct_paths_when_hashes_collide() {
        let mut index = ResourceSourceIndex::default();
        let mut resources = Vec::new();
        index.insert_with_hash(42, "assets/first.png", &mut resources);
        index.insert_with_hash(42, "assets/second.png", &mut resources);
        index.insert_with_hash(42, "assets/first.png", &mut resources);

        assert_eq!(
            resources,
            [
                ResourceReference {
                    source: "assets/first.png".to_owned(),
                },
                ResourceReference {
                    source: "assets/second.png".to_owned(),
                },
            ]
        );
    }
}
