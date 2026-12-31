use crate::document::{Block, Document, Inline};

pub fn parse_plain_text(input: &str) -> Document {
    let mut blocks = Vec::new();
    let mut paragraph = Vec::new();
    for line in input.lines() {
        if line.trim().is_empty() {
            if !paragraph.is_empty() {
                blocks.push(Block::Paragraph(std::mem::take(&mut paragraph)));
            }
        } else {
            if !paragraph.is_empty() {
                paragraph.push(Inline::LineBreak);
            }
            paragraph.push(Inline::Text(line.to_owned()));
        }
    }
    if !paragraph.is_empty() {
        blocks.push(Block::Paragraph(paragraph));
    }
    let mut document = Document {
        blocks,
        ..Document::default()
    };
    extract_explicit_metadata(&mut document);
    document
}

pub(super) fn extract_explicit_metadata(document: &mut Document) {
    let leading_index = usize::from(matches!(
        document.blocks.first(),
        Some(Block::Heading { level: 1, .. })
    ));
    let mut author_end = leading_index;
    while let Some(Block::Paragraph(content)) = document.blocks.get(author_end) {
        let Some(author_text) = explicit_author_value_from_inlines(content) else {
            break;
        };
        if document.metadata.authors.is_empty() {
            document.metadata.authors = author_text
                .split(';')
                .map(str::trim)
                .filter(|author| !author.is_empty())
                .map(str::to_owned)
                .collect();
        }
        author_end += 1;
    }
    document.blocks.drain(leading_index..author_end);

    let mut removed_sections = Vec::new();
    let mut index = 0;
    while index < document.blocks.len() {
        let Block::Heading { content, .. } = &document.blocks[index] else {
            index += 1;
            continue;
        };
        let heading = plain_text(content).trim().to_lowercase();
        let (kind, inline_value) = match metadata_heading(&heading) {
            Some(value) => value,
            None => {
                index += 1;
                continue;
            }
        };
        let metadata_already_exists = match kind {
            MetadataSection::Abstract => document.metadata.abstract_text.is_some(),
            MetadataSection::Keywords => !document.metadata.keywords.is_empty(),
        };
        if metadata_already_exists {
            index += 1;
            continue;
        }

        let start = index + 1;
        let mut end = start;
        while end < document.blocks.len() && !matches!(document.blocks[end], Block::Heading { .. })
        {
            end += 1;
        }
        let mut section_text = inline_value.to_owned();
        for block in &document.blocks[start..end] {
            let text = plain_block_text(block);
            if !text.trim().is_empty() {
                if !section_text.is_empty() {
                    section_text.push('\n');
                }
                section_text.push_str(text.trim());
            }
        }
        if section_text.trim().is_empty() {
            index += 1;
            continue;
        }
        match kind {
            MetadataSection::Abstract => document.metadata.abstract_text = Some(section_text),
            MetadataSection::Keywords => {
                document.metadata.keywords = section_text
                    .split([',', ';', '\n'])
                    .map(str::trim)
                    .filter(|keyword| !keyword.is_empty())
                    .map(str::to_owned)
                    .collect()
            }
        }
        removed_sections.push(index..end);
        index = end;
    }
    remove_metadata_sections(&mut document.blocks, removed_sections);
}

pub(super) fn extract_explicit_metadata_for_structured_document(document: &mut Document) {
    let leading_index = usize::from(matches!(
        document.blocks.first(),
        Some(Block::Heading { level: 1, .. })
    ));
    let mut author_end = leading_index;
    while let Some(Block::Paragraph(content)) = document.blocks.get(author_end) {
        let Some(author_text) = explicit_author_value_from_inlines(content) else {
            break;
        };
        if document.metadata.authors.is_empty() {
            document.metadata.authors = author_text
                .split(';')
                .map(str::trim)
                .filter(|author| !author.is_empty())
                .map(str::to_owned)
                .collect();
        }
        author_end += 1;
    }
    document.blocks.drain(leading_index..author_end);

    let mut removed_sections = Vec::new();
    let mut index = 0;
    while index < document.blocks.len() {
        let Some(Block::Heading { content, .. }) = document.blocks.get(index) else {
            index += 1;
            continue;
        };
        let heading = plain_text(content).trim().to_lowercase();
        let (kind, inline_value) = match metadata_heading(&heading) {
            Some(value) => value,
            None => {
                index += 1;
                continue;
            }
        };
        let metadata_already_exists = match kind {
            MetadataSection::Abstract => document.metadata.abstract_text.is_some(),
            MetadataSection::Keywords => !document.metadata.keywords.is_empty(),
        };
        if metadata_already_exists {
            index += 1;
            continue;
        }

        let start = index + 1;
        let mut end = start;
        while end < document.blocks.len() && !matches!(document.blocks[end], Block::Heading { .. })
        {
            end += 1;
        }
        let mut section_text = inline_value.to_owned();
        for block in &document.blocks[start..end] {
            let text = plain_block_text(block);
            if !text.trim().is_empty() {
                if !section_text.is_empty() {
                    section_text.push('\n');
                }
                section_text.push_str(text.trim());
            }
        }
        if section_text.trim().is_empty() {
            index += 1;
            continue;
        }
        match kind {
            MetadataSection::Abstract => document.metadata.abstract_text = Some(section_text),
            MetadataSection::Keywords => {
                document.metadata.keywords = section_text
                    .split([',', ';', '\n'])
                    .map(str::trim)
                    .filter(|keyword| !keyword.is_empty())
                    .map(str::to_owned)
                    .collect()
            }
        }
        removed_sections.push(index..end);
        index = end;
    }
    remove_metadata_sections(&mut document.blocks, removed_sections);
}

fn remove_metadata_sections(blocks: &mut Vec<Block>, sections: Vec<std::ops::Range<usize>>) {
    if sections.is_empty() {
        return;
    }
    let mut sections = sections.into_iter().peekable();
    let mut index = 0;
    blocks.retain(|_| {
        while sections.peek().is_some_and(|section| section.end <= index) {
            sections.next();
        }
        let keep = !sections
            .peek()
            .is_some_and(|section| section.contains(&index));
        index += 1;
        keep
    });
}

#[derive(Clone, Copy)]
enum MetadataSection {
    Abstract,
    Keywords,
}

fn metadata_heading(heading: &str) -> Option<(MetadataSection, &str)> {
    let heading = heading.trim();
    for label in ["abstract:", "resumo:", "resumen:"] {
        if let Some(value) = heading.strip_prefix(label) {
            return Some((MetadataSection::Abstract, value.trim()));
        }
    }
    if matches!(heading, "abstract" | "resumo" | "resumen") {
        return Some((MetadataSection::Abstract, ""));
    }
    for label in [
        "keywords:",
        "palavras-chave:",
        "palavras chave:",
        "palabras clave:",
    ] {
        if let Some(value) = heading.strip_prefix(label) {
            return Some((MetadataSection::Keywords, value.trim()));
        }
    }
    if matches!(
        heading,
        "keywords" | "palavras-chave" | "palavras chave" | "palabras clave"
    ) {
        return Some((MetadataSection::Keywords, ""));
    }
    None
}

fn explicit_author_value(text: &str) -> Option<&str> {
    let text = text.trim();
    if text.contains('\n') {
        return None;
    }
    let lower = text.to_lowercase();
    ["author:", "authors:", "autor:", "autores:"]
        .iter()
        .find_map(|label| lower.strip_prefix(label).map(|_| &text[label.len()..]))
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn explicit_author_value_from_inlines(inlines: &[Inline]) -> Option<String> {
    if !has_explicit_author_prefix(inlines) {
        return None;
    }
    let text = plain_text(inlines);
    explicit_author_value(&text).map(str::to_owned)
}

fn has_explicit_author_prefix(inlines: &[Inline]) -> bool {
    let mut prefix = String::with_capacity("authors:".len());
    scan_author_prefix(inlines, &mut prefix) == AuthorPrefixMatch::Matched
}

#[derive(PartialEq, Eq)]
enum AuthorPrefixMatch {
    Matched,
    Impossible,
    Incomplete,
}

fn scan_author_prefix(inlines: &[Inline], prefix: &mut String) -> AuthorPrefixMatch {
    const LABELS: [&str; 4] = ["author:", "authors:", "autor:", "autores:"];

    for inline in inlines {
        let result = match inline {
            Inline::Text(text) | Inline::Code(text) | Inline::Math(text) => {
                scan_author_prefix_text(text, prefix)
            }
            Inline::Emphasis(children)
            | Inline::Strong(children)
            | Inline::Strikethrough(children)
            | Inline::Underline(children)
            | Inline::Subscript(children)
            | Inline::Superscript(children)
            | Inline::Link {
                content: children, ..
            }
            | Inline::Image { alt: children, .. } => scan_author_prefix(children, prefix),
            Inline::FootnoteReference(label) => scan_author_prefix_text(label, prefix),
            Inline::Citation(_) => AuthorPrefixMatch::Incomplete,
            Inline::LineBreak => AuthorPrefixMatch::Impossible,
        };
        match result {
            AuthorPrefixMatch::Matched | AuthorPrefixMatch::Impossible => return result,
            AuthorPrefixMatch::Incomplete => {}
        }
    }

    if LABELS.contains(&prefix.as_str()) {
        AuthorPrefixMatch::Matched
    } else {
        AuthorPrefixMatch::Incomplete
    }
}

fn scan_author_prefix_text(text: &str, prefix: &mut String) -> AuthorPrefixMatch {
    const LABELS: [&str; 4] = ["author:", "authors:", "autor:", "autores:"];

    for character in text.chars() {
        if prefix.is_empty() && character.is_whitespace() {
            if character == '\n' {
                return AuthorPrefixMatch::Impossible;
            }
            continue;
        }
        if character == '\n' || !character.is_ascii() {
            return AuthorPrefixMatch::Impossible;
        }
        prefix.push(character.to_ascii_lowercase());
        if LABELS.contains(&prefix.as_str()) {
            return AuthorPrefixMatch::Matched;
        }
        if !LABELS
            .iter()
            .any(|label| label.starts_with(prefix.as_str()))
        {
            return AuthorPrefixMatch::Impossible;
        }
    }

    AuthorPrefixMatch::Incomplete
}

fn plain_text(inlines: &[Inline]) -> String {
    let mut output = String::new();
    for inline in inlines {
        match inline {
            Inline::Text(text) | Inline::Code(text) | Inline::Math(text) => output.push_str(text),
            Inline::Emphasis(children)
            | Inline::Strong(children)
            | Inline::Strikethrough(children)
            | Inline::Underline(children)
            | Inline::Subscript(children)
            | Inline::Superscript(children) => output.push_str(&plain_text(children)),
            Inline::Link { content, .. } => output.push_str(&plain_text(content)),
            Inline::Image { alt, .. } => output.push_str(&plain_text(alt)),
            Inline::Citation(_) => {}
            Inline::FootnoteReference(label) => output.push_str(label),
            Inline::LineBreak => output.push('\n'),
        }
    }
    output
}

pub(super) fn plain_block_text(block: &Block) -> String {
    match block {
        Block::Paragraph(content) | Block::Heading { content, .. } => plain_text(content),
        Block::List { items, .. } => items
            .iter()
            .flat_map(|item| item.iter())
            .map(plain_block_text)
            .filter(|text| !text.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        Block::Quote(items) => items
            .iter()
            .map(plain_block_text)
            .filter(|text| !text.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        Block::Table { headers, rows } => headers
            .iter()
            .chain(rows.iter().flatten())
            .map(|cell| plain_text(cell))
            .collect::<Vec<_>>()
            .join(" "),
        Block::CodeBlock { .. }
        | Block::DisplayMath(_)
        | Block::FootnoteDefinition { .. }
        | Block::HorizontalRule => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::{extract_explicit_metadata, extract_explicit_metadata_for_structured_document};
    use crate::document::{Block, Document, Inline, Metadata};

    fn heading(level: u8, text: &str) -> Block {
        Block::Heading {
            level,
            content: vec![Inline::Text(text.to_owned())],
        }
    }

    fn paragraph(text: &str) -> Block {
        Block::Paragraph(vec![Inline::Text(text.to_owned())])
    }

    #[test]
    fn leaves_non_metadata_blocks_in_their_original_order() {
        let blocks = vec![
            heading(1, "Title"),
            paragraph("First paragraph."),
            Block::CodeBlock {
                content: "let value = 1;".to_owned(),
                language: Some("rust".to_owned()),
            },
            Block::HorizontalRule,
            heading(2, "Introduction"),
            paragraph("Last paragraph."),
        ];
        let mut document = Document {
            blocks: blocks.clone(),
            ..Document::default()
        };

        extract_explicit_metadata(&mut document);

        assert_eq!(document.blocks, blocks);
    }

    #[test]
    fn extracts_abstract_and_keywords_and_keeps_the_remaining_sections() {
        let mut document = Document {
            blocks: vec![
                heading(1, "Title"),
                heading(2, "Abstract"),
                paragraph("First sentence."),
                paragraph("Second sentence."),
                heading(2, "Keywords: alpha, beta"),
                paragraph("gamma; delta"),
                heading(2, "Introduction"),
                paragraph("Body."),
            ],
            ..Document::default()
        };

        extract_explicit_metadata(&mut document);

        assert_eq!(
            document.metadata.abstract_text.as_deref(),
            Some("First sentence.\nSecond sentence.")
        );
        assert_eq!(
            document.metadata.keywords,
            ["alpha", "beta", "gamma", "delta"]
        );
        assert_eq!(
            document.blocks,
            [
                heading(1, "Title"),
                heading(2, "Introduction"),
                paragraph("Body."),
            ]
        );
    }

    #[test]
    fn removes_leading_author_paragraphs_and_preserves_existing_authors() {
        let title = heading(1, "Title");
        let body = paragraph("Body.");
        let mut document = Document {
            blocks: vec![
                title.clone(),
                paragraph("Authors: Ada Lovelace; Grace Hopper"),
                body.clone(),
            ],
            ..Document::default()
        };

        extract_explicit_metadata(&mut document);

        assert_eq!(document.metadata.authors, ["Ada Lovelace", "Grace Hopper"]);
        assert_eq!(document.blocks, [title.clone(), body.clone()]);

        let mut document = Document {
            metadata: Metadata {
                authors: vec!["Existing Author".to_owned()],
                ..Metadata::default()
            },
            blocks: vec![
                title.clone(),
                paragraph("Author: Ignored Author"),
                body.clone(),
            ],
            ..Document::default()
        };

        extract_explicit_metadata(&mut document);

        assert_eq!(document.metadata.authors, ["Existing Author"]);
        assert_eq!(document.blocks, [title, body]);
    }

    #[test]
    fn recognizes_author_labels_split_across_inline_runs() {
        let title = heading(1, "Title");
        let authors = Block::Paragraph(vec![
            Inline::Strong(vec![Inline::Text("AUTH".to_owned())]),
            Inline::Text("ORS: Ada Lovelace".to_owned()),
        ]);
        let mut document = Document {
            blocks: vec![title.clone(), authors],
            ..Document::default()
        };

        extract_explicit_metadata(&mut document);

        assert_eq!(document.metadata.authors, ["Ada Lovelace"]);
        assert_eq!(document.blocks, [title]);

        let multiline_authors = Block::Paragraph(vec![
            Inline::Text("Authors: Ada".to_owned()),
            Inline::LineBreak,
            Inline::Text("Lovelace".to_owned()),
        ]);
        let mut document = Document {
            blocks: vec![multiline_authors.clone()],
            ..Document::default()
        };

        extract_explicit_metadata(&mut document);

        assert!(document.metadata.authors.is_empty());
        assert_eq!(document.blocks, [multiline_authors]);
    }

    #[test]
    fn metadata_extraction_paths_keep_the_same_results() {
        let documents = [
            Document {
                blocks: vec![
                    heading(1, "Title"),
                    paragraph("Authors: Ada Lovelace; Grace Hopper"),
                    heading(2, "Abstract"),
                    paragraph("Summary."),
                    heading(2, "Keywords: compiler, language"),
                    heading(2, "Introduction"),
                    paragraph("Body."),
                ],
                ..Document::default()
            },
            Document {
                metadata: Metadata {
                    abstract_text: Some("Stored abstract.".to_owned()),
                    keywords: vec!["stored".to_owned()],
                    ..Metadata::default()
                },
                blocks: vec![
                    heading(2, "Abstract"),
                    paragraph("Source abstract."),
                    heading(2, "Keywords"),
                    paragraph("source"),
                ],
                ..Document::default()
            },
            Document {
                blocks: vec![
                    heading(2, "Abstract"),
                    Block::Paragraph(Vec::new()),
                    heading(2, "Introduction"),
                    paragraph("Body."),
                ],
                ..Document::default()
            },
        ];

        for mut text_document in documents {
            let mut structured_document = text_document.clone();

            extract_explicit_metadata(&mut text_document);
            extract_explicit_metadata_for_structured_document(&mut structured_document);

            assert_eq!(structured_document, text_document);
        }
    }

    #[test]
    fn removes_consecutive_authors_without_copying_retained_blocks() {
        let body = paragraph("A long body paragraph that should remain in place as a string.");
        let Block::Paragraph(inlines) = &body else {
            unreachable!();
        };
        let Inline::Text(text) = &inlines[0] else {
            unreachable!();
        };
        let original_text = text.as_ptr();
        let mut blocks = vec![heading(1, "Title")];
        blocks.extend((0..4096).map(|_| paragraph("Author: Ada")));
        blocks.extend([
            heading(2, "Abstract"),
            paragraph("Summary."),
            heading(2, "Body"),
            body,
        ]);
        let mut document = Document {
            blocks,
            ..Document::default()
        };

        extract_explicit_metadata_for_structured_document(&mut document);

        assert_eq!(document.metadata.authors, ["Ada"]);
        assert_eq!(document.metadata.abstract_text.as_deref(), Some("Summary."));
        assert_eq!(document.blocks.len(), 3);
        let Block::Paragraph(inlines) = &document.blocks[2] else {
            panic!("expected body paragraph");
        };
        let Inline::Text(text) = &inlines[0] else {
            panic!("expected body text");
        };
        assert_eq!(text.as_ptr(), original_text);
    }

    #[test]
    fn removes_multiple_empty_keyword_sections_in_both_paths() {
        let mut text_document = Document {
            blocks: vec![
                heading(2, "Keywords: ,"),
                heading(2, "Keywords: ;"),
                heading(2, "Body"),
                paragraph("Text."),
            ],
            ..Document::default()
        };
        let mut structured_document = text_document.clone();
        extract_explicit_metadata(&mut text_document);
        extract_explicit_metadata_for_structured_document(&mut structured_document);

        assert_eq!(text_document, structured_document);
        assert_eq!(
            text_document.blocks,
            [heading(2, "Body"), paragraph("Text.")]
        );
    }

    #[test]
    fn keeps_existing_metadata_sections_and_empty_sections() {
        let abstract_heading = heading(2, "Abstract");
        let abstract_body = paragraph("Existing abstract.");
        let keywords_heading = heading(2, "Keywords");
        let keywords_body = paragraph("existing");
        let mut document = Document {
            metadata: Metadata {
                abstract_text: Some("Stored abstract.".to_owned()),
                keywords: vec!["stored".to_owned()],
                ..Metadata::default()
            },
            blocks: vec![
                abstract_heading.clone(),
                abstract_body.clone(),
                keywords_heading.clone(),
                keywords_body.clone(),
            ],
            ..Document::default()
        };

        extract_explicit_metadata(&mut document);

        assert_eq!(
            document.blocks,
            [
                abstract_heading,
                abstract_body,
                keywords_heading,
                keywords_body,
            ]
        );

        let empty_heading = heading(2, "Abstract");
        let empty_body = Block::Paragraph(Vec::new());
        let intro_heading = heading(2, "Introduction");
        let intro_body = paragraph("Body.");
        let mut document = Document {
            blocks: vec![
                empty_heading.clone(),
                empty_body.clone(),
                intro_heading.clone(),
                intro_body.clone(),
            ],
            ..Document::default()
        };

        extract_explicit_metadata(&mut document);

        assert_eq!(
            document.blocks,
            [empty_heading, empty_body, intro_heading, intro_body]
        );
        assert_eq!(document.metadata.abstract_text, None);
    }
}
