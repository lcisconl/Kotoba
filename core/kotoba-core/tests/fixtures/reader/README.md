# Reader fixtures

`mixed_text.json`: a real `POST /analyze/text` response (`save: false`) from the dev server
(`http://127.0.0.1:18090`, user `admin`, 2026-12-05), used by `tests/reader_fixtures.rs`. The
input text was built to exercise the reader rules:

- `𠮷` (outside the BMP, 2 UTF-16 units) at offset 0 and `🍣` mid-text, so every later offset
  differs between UTF-16 and chars;
- `。 ` between two sentences of one paragraph, then `\n\n` (paragraph break);
- a 4-sentence paragraph ended by `\n`;
- one 14-sentence paragraph of 434 UTF-16 units, cut after 13 sentences by the 400-unit rule (the
  next chunk is `continued`), ended by `\r\n　` (the server normalises `\r\n` to `\n`);
- `～ことだ` (in the admin's grammar library: solid underline) and `観光案内所` (a learning word);
- `日本語能力試験 N3 に合格した。` with spaces inside the sentence (gap units) and merged compounds.
