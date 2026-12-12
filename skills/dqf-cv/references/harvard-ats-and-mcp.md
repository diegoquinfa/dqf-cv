# Harvard ATS CV workflow

## Layout and audit

- Keep one US Letter column, conventional section headings, selectable text,
  and contact information in the body. Use visible short URLs as clickable link
  labels, such as `github.com/handle`, not just `GitHub`. Text-only ATS parsers
  may discard the hidden destination. Keep the full HTTPS URL in `url`.
- Avoid tables, icons, graphics, and text positioned outside the reading flow.
  Use concise, factual bullets and include relevant terms only when supported
  by the candidate's experience.
- Aim for one page. If content overflows, shorten or tailor it before raising
  the page limit. Review extracted text for order and missing content.
- `build` and `render_cv` audit against the source document, including
  clickable targets and visible labels for header and project links. A
  standalone `check` has no YAML for source-specific comparisons.
  Passing these checks does not guarantee acceptance by any particular ATS.

## YAML contract

Start from the [fictional master](../assets/cv.master.yaml) and see the
[fictional variant](../assets/example-variant.yaml). Fetch `get_schema` for the
JSON Schemas of the master (`cv_document`) and overlay (`cv_variant`).

- Use `{ es: ..., en: ... }` for translated values or a shared string when both
  languages should read the same.
- Use `{ year: 2025 }` when only the year is known, or `{ year: 2025, month: 11 }`
  when the month is known (`1`–`12`). A range can mix both forms. Omit `end` for
  a current role.
- Use stable experience IDs and factual bullets. Use tags for targeted
  variants. Omit `projects` and `certifications` if not needed.
- Keep URLs out of `projects[].name`. Put the full destination in
  `projects[].url`. The heading reads **Name** · `short-url`: the bold name
  is not a link, and the short URL after the middle dot is clickable. For
  example, `https://www.example.com/demo/` displays as `example.com/demo`.
  Set `projects[].url_label` only to override that label with a shared or
  bilingual short URL. It requires `url`.
- Add a short paragraph in `education[].description`, a list of achievements
  in `education[].bullets`, or both. These optional fields appear below the
  degree and dates. Each value can be bilingual or a shared string. Omit
  unused fields to keep the CV compact.
- The variant can filter experience by IDs and/or tags and override the
  headline, summary, skills, or bullets by experience ID. Applying it does
  not rewrite the master.

## CLI

```sh
dqf-cv setup workspace
# Edit workspace/cv.master.yaml with verified facts before exporting.
dqf-cv build --input workspace/cv.master.yaml --lang es --out workspace/out/cv-es.pdf
dqf-cv build --input workspace/cv.master.yaml --lang en --out workspace/out/cv-en.pdf
dqf-cv check workspace/out/cv-en.pdf --show-text
```

Pass `--variant PATH` to `build` for a targeted copy. Keep YAML inputs and PDF
outputs separate. Do not deliver a PDF whose source-aware build audit failed.

## MCP over stdio

Configure the client to launch `dqf-cv mcp`. Stdout carries only JSON-RPC.
Relative input and output paths use the server's working directory.

1. Call `get_schema` for the CV and variant schemas and ATS rules.
2. Call `validate_cv` with exactly one of `master_path`, `cv` (a full object),
   or `cv_yaml` (a full YAML string). Use `variant_path` only with `master_path`.
   Optional inline `overrides` apply after any file variant. Continue only if
   `valid` is true; otherwise use `errors` to correct the input.
3. Call `render_cv` with the same source fields plus `lang` (`es` or `en`) and
   `out_path`. Optionally set `max_pages` to override the resolved page limit.
   Inspect `pdf_path`, `pages`, and `ats_report.passed`; review findings before
   delivering the file. Rerun separately for the other language.
