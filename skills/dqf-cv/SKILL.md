---
name: dqf-cv
description: "Trigger: CV, resume, Harvard ATS, bilingual PDF, dqf-cv. Build and audit Spanish and English CVs from YAML."
license: Apache-2.0
metadata:
  author: diegoquinfa
  version: '1.0'
---

## Activation Contract

Use to create, tailor, translate, render, or audit Harvard-style CVs with `dqf-cv`.

## Hard Rules

- Use supplied facts only. Ask for missing facts; never invent credentials, metrics, or proper-name translations.
- Keep the master unchanged during rendering. Tailor with a variant or inline overrides.
- Use one US Letter column, standard headings, selectable text, and body contact details. Aim for one page.
- Use visible short URLs as link labels, e.g. `github.com/handle`, for text-only ATS parsers.
- Use `{ year: 2025 }` when only the year is known; `month` is optional (1–12).
- Treat ATS failure as unresolved; PDF creation is not a pass.

## Decision Gates

| Input or goal | Action |
|---|---|
| New workspace | Run `dqf-cv setup DIR`; replace synthetic values with facts. |
| Existing master | Run `build`; add `--variant` for a targeted copy. |
| MCP or inline content | Call `get_schema`, `validate_cv`, then `render_cv`. |
| PDF only | Run `dqf-cv check PDF --show-text`. |

## Execution Steps

1. Load the reference before writing YAML or calling MCP.
2. Use `{ es, en }` for translations; share plain strings only when valid in both languages.
3. Build each language to a distinct path.
4. Inspect findings and extracted reading order. Fix input or shorten content and rerender.

## Output Contract

Return each PDF path, language, page count, and ATS result. Report unresolved findings and the next fix without exposing personal data.

## References

- [Bilingual master](assets/cv.master.yaml)
- [Variant](assets/example-variant.yaml)
- [Harvard ATS, YAML, CLI, and MCP guide](references/harvard-ats-and-mcp.md)
