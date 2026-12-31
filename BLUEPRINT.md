# Technical Blueprint

## Purpose and scope
Bellbird is an offline desktop application that converts supported documents into structured LaTeX and exports one editable .tex file. Processing is local; the application does not compile PDFs or export separate image or bibliography files.

## Application structure
- src/main.rs starts the application.
- src/ui.rs contains the GTK interface and import/export flow.
- src/conversion/ parses supported inputs and maps content into the document model.
- src/document/ models content, renders LaTeX, and validates generated output.
- src/latex/ and src/templates/ provide LaTeX helpers and publication templates.
- data/ contains application metadata, icons, and styles.
- po/ stores interface translations; tests/ and examples/ support validation and demonstrations.
- packaging/ and scripts/ contain packaging and development support.

## Conversion boundaries
File readers produce structured document content that is rendered through the selected template. Preserve source author information and available image descriptions. Keep processing offline and validate imported content and generated LaTeX.

## Validation and maintenance
Keep documented input and export formats aligned with implementation. Preserve third-party template notices and run the repository's Rust and translation checks for relevant code changes.
