---
name: dqf-cv
description: "Trigger: CV, resume, Harvard ATS, bilingual PDF, dqf-cv. Build and audit Spanish and English CVs from YAML."
license: Apache-2.0
metadata:
  author: diegoquinfa
  version: '1.0'
---

## Activation Contract

Use when asked to create, tailor, translate, render, or audit a Harvard-style CV with `dqf-cv`.

## Hard Rules

- Use supplied facts only. Ask for missing facts; never invent credentials, metrics, or translations of proper names.
- Keep the bilingual master unchanged during rendering. Tailor individual applications with a variant or inline overrides.
- Keep one US Letter column, standard headings, selectable text, and contact details in the body. Aim for one page.
- Treat an ATS failure as unresolved. Do not bypass the audit or claim a pass based on PDF creation alone.

## Decision Gates

| Input or goal | Action |
|---|---|
| New local workspace | Run `dqf-cv setup DIR`; replace synthetic values with verified facts. |
| Existing master | Use `build`; add `--variant` only for a targeted copy. |
| MCP client or inline content | Call `get_schema`, `validate_cv`, then `render_cv`. |
| Existing PDF only | Run `dqf-cv check PDF --show-text`; inspect reading order. |

## Execution Steps

1. Load the reference before writing YAML or calling MCP.
2. Keep translatable text in `{ es, en }`; share a plain string only when valid in both languages.
3. Build separately for each requested language, using distinct output paths.
4. Review audit findings and extracted text. Fix input or shorten verified content and rerender if needed.

## Output Contract

Return the PDF path, language, page count, and ATS result for each output. Report unresolved findings and the next correction without dumping personal data.

## References

- [Bilingual master](assets/cv.master.yaml)
- [Variant](assets/example-variant.yaml)
- [Harvard ATS, YAML, CLI, and MCP guide](references/harvard-ats-and-mcp.md)
