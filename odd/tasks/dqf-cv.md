# ODD Feature Document — `dqf-cv` (MVP)
Objective: Build `dqf-cv`, a single zero-dependency Rust binary for ATS-strict Harvard CV generation (ES/EN) from bilingual YAML + variants, with CLI (`setup`, `build`, `check`, `mcp`, `skill`), MCP stdio server, in-memory ATS audit, and embedded LLM-first skill.
Branch: `feat/dqf-cv-mvp` | Delivery: `ask-on-risk` | Forecast: ~1,660 authored lines (6 slices) | Test runner: `cargo test` | Execution: Orchestrator delegates all build tasks via `hc` to interactive `opencode` (`openai/gpt-6.2-sol`) subagents.

## Specs

### S1 — Zero-dependency single Rust binary with embedded Typst Harvard ATS template
> User verbatim: "quiero crear un generador de cv para mi, que cumpla lo mejor que se pueda con filtros ATS automatizados, y sea bueno" / "Me gustaria que tuviera formato harvard, me gusta la idea de YAML + typst" / "Como podemos hacer para que ya venga con todas las dependencias? Que solo sea instalar una cosa, mis bots viven en un servidor, entonces, que sea solo instalar una cosa mi dqf-cv y listo" / "Me voy por rust"
- Scope & acceptance criteria:
  - Single standalone Rust binary (`dqf-cv`) embedding the Typst engine (`typst` / `typst-as-lib` + `typst-pdf`), Harvard single-column ATS-strict `.typ` template, and open-license ATS-safe fonts (`Liberation Serif` default, optional `Liberation Sans` [Assumption]) via compile-time embedding.
  - Strictly single-column layout, US Letter (`8.5in x 11in`), contact details in body (never in PDF header/footer), clickable links, dates right-aligned with linear reading flow (`h(1fr)`), optional sections (`projects`, `certifications`) omitted cleanly when absent.
  - Zero external runtime dependencies (no `typst` CLI, no `pdftotext`, no system fonts required at runtime).
- Checks: `cargo test` unit/integration tests + `cargo build --release` producing a self-contained binary.

### S2 — Bilingual YAML master (`es`/`en`) + optional variants + JSON Schema
> User verbatim: "Me gustaria que soporte exportar o crear en varios idiomas, ES y EN" / "el primero" (single bilingual `cv.master.yaml` with `{ es, en }`) / "que haya opcion de pasarle rutas de otras variantes o todo el contexto por mcp y asi"
- Scope & acceptance criteria:
  - Strict Rust domain schema (`serde`, `serde_yml`, `schemars`) covering all sections present in `examples/cv_diego_quintana*.pdf` (name, headline, location, email, phone, links, summary, experience with company/role/start/end/location/work_mode/bullets/id/tags, categorized technical skills, education, languages) plus optional `projects` and `certifications`.
  - `LocalizedText` supports `{ es, en }` bilingual objects in `cv.master.yaml` AND plain strings for monolingual inline overrides/payloads.
  - Variant overlay (`CvVariant`) supports filtering entries by `id`/`tags` and overriding headline, summary, skills, or experience bullets without ever mutating `cv.master.yaml`.
  - Localized section headings and date formatting (`Nov 2025 – Present` vs `Nov. 2025 – Actualidad`).
- Checks: `cargo test` covering valid/invalid YAML, bilingual resolution (`es`/`en`), plain-string fallback, variant merging, and JSON Schema export.

### S3 — In-memory ATS PDF audit (`check`)
> User verbatim: "que cumpla lo mejor que se pueda con filtros ATS automatizados"
- Scope & acceptance criteria:
  - In-memory PDF inspection in Rust (e.g., `lopdf` / `pdf-extract`) with zero external binaries required at runtime.
  - Reports: extracted text character count, linear section-order validation, contact presence in extracted text, page count vs configurable `max_pages` (default `1`), broken/empty text detection, and actionable ATS warnings/errors.
- Checks: `cargo test` asserting pass on valid 1-page Harvard PDF, warnings/failure on overflow (>1 page) or empty/corrupted text, plus dev-time cross-check against `pdftotext` on Diego's CV fixture.

### S4 — `dqf-cv setup` starter scaffold and generic PDFs
> User verbatim: "crear un tool tipo dqf-cv setup y cree la base del maestro, y ese genere los basicos, genericos, y ahi el agente edita y coloca la informacion"
- Scope & acceptance criteria:
  - `dqf-cv setup [dir]` creates a well-commented bilingual `cv.master.yaml` with valid generic placeholder data, a sample variant (`variants/example.yaml`), and renders generic starter PDFs (`out/cv-es.pdf`, `out/cv-en.pdf`).
  - Refuses to overwrite existing files unless `--force` is passed.
- Checks: Integration test in `mktemp -d` verifying created files, non-zero exit without `--force` on existing files, exit `0` on clean run, and valid generated ES/EN PDFs.

### S5 — Complete CLI with progressive `-h` and `--help`
> User verbatim: "hay que diseniar un buen -h ==help que explique todo"
- Scope & acceptance criteria:
  - `clap` CLI exposing `setup`, `build`, `check`, `mcp`, and `skill`.
  - `-h` prints compact, scannable usage and key flags; `--help` (root and every subcommand) prints complete workflow guidance, copyable examples (master, variant, language, MCP config), exit codes, and ATS best-practice notes.
- Checks: Integration tests verifying `-h`, `--help`, subcommand `--help`, invalid args exit codes, and `build`/`check`/`skill` behavior.

### S6 — MCP `stdio` server (`dqf-cv mcp`)
> User verbatim: "una CLI + MCP I/O" / "que haya opcion de pasarle rutas de otras variantes o todo el contexto por mcp y asi"
- Scope & acceptance criteria:
  - Official Rust MCP SDK (`rmcp`) over `stdio` transport; `stdout` strictly reserved for JSON-RPC frames, all logs routed to `stderr`.
  - Tools:
    - `get_schema`: returns JSON Schema for `CvDocument` / `CvVariant` plus concise ATS rules.
    - `validate_cv`: validates YAML by file path(s) or inline payload and returns structured validation errors or OK summary.
    - `render_cv`: accepts (a) `master_path` (+ optional `variant_path` and/or inline `overrides`), OR (b) full inline `cv` payload, plus `lang` (`es`|`en`), `out_path`, and optional `max_pages`; compiles PDF, runs in-memory ATS audit, and returns `{ pdf_path, pages, ats_report }` without mutating `cv.master.yaml`.
- Checks: Integration test spawning `dqf-cv mcp` over stdio pipes and exercising JSON-RPC `initialize`, `tools/list`, `get_schema`, `validate_cv`, and `render_cv` (both file-path and inline-payload modes).

### S7 — LLM-first Skill (`skills/dqf-cv/`) embedded in binary
> User verbatim: "incluso diseniar un skill que explique como se usa a mas profundidad si hace falta"
- Scope & acceptance criteria:
  - `skills/dqf-cv/SKILL.md` following LLM-first skill rules: valid YAML frontmatter (`name`, single-line quoted `description` <=160 chars starting with `Trigger:`, `license`, `metadata.author`, `metadata.version`), concise body (180–450 tokens), sections in order (Activation Contract, Hard Rules, Decision Gates, Execution Steps, Output Contract, References).
  - Supporting files in `skills/dqf-cv/assets/` (example bilingual master YAML, variant YAML, schema) and `skills/dqf-cv/references/` (Harvard ATS guide & MCP workflow).
  - Embedded in the binary and exposed via `dqf-cv skill` (print to stdout or `--install <dir>`).
- Checks: Structural verification of frontmatter/token budget + CLI test verifying `dqf-cv skill` print and `--install`.

### S8 — Orchestrator-only delegation via `hc` + `opencode` (`openai/gpt-6.2-sol`) & `AGENTS.md`
> User verbatim: "Implementa utilizando hc --skill, utiliza sub agentes de opencode usando gpt 6.2 sol, tu eres un agente orquestador, solo unicamente, orquestaras y delegaras toda las tareas de construir a delgar, escribe un AGENTS.md con esas instrucciones y explicacion de hc --skill cuando descubras que es"
- Scope & acceptance criteria:
  - `AGENTS.md` documents the orchestrator-only model, `hc` (`herdr-core`) delegation workflow, and `dqf-cv` architecture invariants.
  - All build/implementation tasks T1–T6 are delegated through `hc` to interactive `opencode mini --model openai/gpt-6.2-sol` subagents.
- Checks: `AGENTS.md` verified; every build task T1–T6 executed by `hc` `opencode` subagent and verified by orchestrator before committing.

### S9 — GitHub Releases packaging, release profile optimization, and one-command installer
> User verbatim: "como lo podemos hacer para instalarlo por cargo ?" / "Que tan complicado seria usar crates.io? es mejor eso o github realeses?" / "github realeses"
- Scope & acceptance criteria:
  - Optimize `[profile.release]` in `Cargo.toml` (`strip = true`, `lto = "thin"`, `codegen-units = 1`) and add clean package metadata (`description`, `license`, `readme`).
  - Add `.github/workflows/release.yml` triggered on `v*.*.*` tags (and `workflow_dispatch`) running CI checks (`cargo test`, `clippy`, `fmt`), building portable Linux `x86_64` and `aarch64` release archives (`.tar.gz`, preferring static `musl` for zero glibc coupling) + `SHA256SUMS.txt`, and publishing a GitHub Release automatically.
  - Add POSIX `install.sh` (verifying `SHA256SUMS.txt`, detecting OS/arch, installing `dqf-cv` to `~/.local/bin` or `DQF_CV_INSTALL_DIR`) and a concise `README.md` with quickstart, GitHub Releases install, MCP setup, and tagging instructions.
- Checks: Local `cargo build --release` size & `PATH=""` smoke check, `cargo test`, `clippy`, `fmt`, `sh -n install.sh`, YAML syntax check on `.github/workflows/release.yml`, and installer dry/local test in `mktemp -d`.

### S10 — Optional month on `Date`, two-line Harvard Experience/Education layout, and ATS visible link guidance
> User verbatim: "Mira como se ve en open-resume.com archivo out/diego-e2e/cv-en.pdf" / "otra cosa que vale la pena corregir en educacion, pide el mes, podemos hacerlo opcional el mes. Esto es lo que hizo mi agente de ia."
- Scope & acceptance criteria:
  - Make `Date.month` optional (`Option<u8>`, omitting `month` formats as `"YYYY"`, e.g. `"2025"`, while keeping `{ year, month }` backward-compatible and validating `1..=12` when present, plus sensible `DateRange` comparison when either bound omits `month`).
  - Update Harvard Typst layout (`templates/harvard.typ` + `src/render/input.rs`) so ATS parsers (OpenResume, Workday, Greenhouse, Lever) cleanly separate fields:
    - Experience: Line 1 = **Company** (bold, left) + Location/Work mode (right via `h(1fr)`); Line 2 = *Role* (italic, left) + **DateRange** (right via `h(1fr)`), with graceful fallback when optional fields are omitted.
    - Education: Line 1 = **Institution** (bold, left) + Location (right via `h(1fr)`); Line 2 = *Degree* (italic/normal, left) + **Date / DateRange** (right via `h(1fr)`).
  - Update starter templates (`templates/cv.master.yaml`, `skills/dqf-cv/assets/cv.master.yaml`) and skill docs (`skills/dqf-cv/SKILL.md`, `skills/dqf-cv/references/harvard-ats-and-mcp.md`, `src/cli/help.rs`) to document optional `month` on `Date` and recommend visible short URLs (`domain.dev`, `github.com/handle`, `linkedin.com/in/handle`) as link `label` for text-only ATS parsers.
  - Regenerate gitignored `out/diego-e2e/cv.master.yaml`, `out/diego-e2e/cv-es.pdf`, and `out/diego-e2e/cv-en.pdf` using `{ year: 2025 }` on education and visible URL labels, verifying 1-page ATS PASS on both.
- Checks: TDD unit + integration tests (`cargo test --locked`), `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, and `pdftotext` + `dqf-cv check` verification on regenerated `out/diego-e2e/cv-{es,en}.pdf`.

### S11 — Optional `description` and `bullets` on `Education` + Diego's 2020–2025 education details
> User verbatim: "Podes actualizar el cv-en para agregarle descripcion a la educacion? 2020 - 2025 Durante mi formación, participé en hackatones como IEEEXtreme 18.0, fortaleciendo habilidades en planificación, análisis de requisitos y resolución de problemas. Además, he desarrollado habilidades practicas de desarrollo enfocado en la web y DevOps."
- Scope & acceptance criteria:
  - Add optional `description: Option<LocalizedText>` and `#[serde(default)] bullets: Vec<LocalizedText>` to `Education` in `src/domain/document.rs` (backward-compatible, validated in `CvDocument::validate()`, reflected in `schemars` JSON Schema).
  - Render `description` and `bullets` under `Education` in `src/render/input.rs` and `templates/harvard.typ` (omitted when empty/absent).
  - Document `education[].description` and `education[].bullets` in `skills/dqf-cv/references/harvard-ats-and-mcp.md`.
  - Update gitignored `out/diego-e2e/cv.master.yaml` with `start: { year: 2020 }`, `end: { year: 2025 }`, and bilingual `description` for education, then rebuild `out/diego-e2e/cv-en.pdf` and `out/diego-e2e/cv-es.pdf` and verify 1-page `ATS PASS` on both.
- Checks: TDD tests in `tests/domain.rs` and `tests/render.rs`, `cargo test --locked`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, and `dqf-cv check` + `pdftotext` on `out/diego-e2e/cv-{en,es}.pdf`.

### S12 — Cover letter PDFs from editable YAML

- `dqf-cv letter init [YAML]` creates a synthetic bilingual starter without overwriting an existing file. `dqf-cv letter build` accepts plain text or `es`/`en` fields and renders the chosen language from the edited YAML.
- Render a single-column letter with the bundled fonts and Typst renderer. Audit extracted text in reading order and enforce a one-page default before writing the PDF.
- Verify both languages, clickable links, page limits, and input-file protection. Run the existing CV and MCP regression suite.

## Tasks

- [x] **T1** — Rust workspace scaffold + bilingual YAML domain model, variant merger, and `schemars` JSON Schema | Specs: S2 | Route: `delegated (hc opencode openai/gpt-6.2-sol)` | Risk: `item 5 (Cargo dependencies & initial build)` | Est: ~300 lines | Commit: `a3b0e84` (11/11 tests, clippy `-D warnings`, pure-Rust `serde-saphyr 2.2.0`)
- [x] **T2** — Embedded Typst Harvard ATS renderer + Liberation fonts + ES/EN headings & dates | Specs: S1, S2 | Route: `delegated (hc opencode openai/gpt-6.2-sol)` | Risk: `item 5 (Typst 0.15 dependencies)` | Est: ~320 lines | Commit: `1439e46` (17/17 tests, clippy `-D warnings`, fmt clean)
- [x] **T3** — In-memory ATS PDF auditor (`src/ats/`) + unit & cross-check tests | Specs: S3 | Route: `delegated (hc opencode openai/gpt-6.2-sol)` | Risk: `none` | Est: ~220 lines | Commit: `bd28a12` (25/25 tests, clippy `-D warnings`, fmt clean)
- [x] **T4** — CLI (`setup`, `build`, `check`, `skill`) + progressive `-h` / `--help` + integration tests | Specs: S4, S5 | Route: `delegated (hc opencode openai/gpt-6.2-sol)` | Risk: `item 5 (clap & same-file dependencies)` | Est: ~320 lines | Commit: `27c5e57` (35/35 tests, clippy `-D warnings`, fmt clean)
- [x] **T5** — MCP `stdio` server (`dqf-cv mcp`: `get_schema`, `validate_cv`, `render_cv`) + stdio JSON-RPC tests | Specs: S6 | Route: `delegated (hc opencode openai/gpt-6.2-sol)` | Risk: `item 5 (rmcp & tokio dependencies)` | Est: ~280 lines | Commit: `f70d70a` (42/42 tests, clippy `-D warnings`, fmt clean)
- [x] **T6** — LLM-first skill (`skills/dqf-cv/`) embedded via `dqf-cv skill` + E2E test with Diego's CV data + `--release` binary check | Specs: S1, S2, S3, S7 | Route: `delegated (hc opencode openai/gpt-6.2-sol)` | Risk: `item 5 (release binary & embedded assets)` | Est: ~220 lines | Commit: `f518268` (46/46 tests, `PATH=""` E2E ATS PASS on ES/EN 1-page PDFs, `ldd` glibc-only)
- [x] **T7** — GitHub Releases workflow (`.github/workflows/release.yml`), `[profile.release]` optimization, `install.sh`, and `README.md` | Specs: S9 | Route: `delegated (hc opencode openai/gpt-6.2-sol)` | Risk: `item 5 (release/CI/installer)` | Est: ~260 lines | Commit: `ed6154b` (46/46 Rust tests, 4/4 installer tests, release binary 43M, `-31%`)
- [x] **T8** — Optional `Date.month` (`Option<u8>`), 2-line Harvard Experience/Education layout, ATS visible-URL link guidance, and E2E PDF regeneration | Specs: S10 | Route: `delegated (hc opencode openai/gpt-6.2-sol)` | Risk: `item 3 (domain Date schema & render layout)` | Est: ~180 lines | Commit: `de8f6f4` (50/50 tests, `clippy -D warnings`, `fmt`, E2E ES/EN 1-page ATS PASS)
- [x] **T9** — Add optional `description` and `bullets` to `Education`, render in Harvard template, update docs, and regenerate `out/diego-e2e/cv-{en,es}.pdf` | Specs: S11 | Route: `delegated (hc opencode openai/gpt-6.2-sol)` | Risk: `none` | Est: ~90 lines | Commit: closing slice (55/55 tests, `clippy -D warnings`, `fmt`, E2E ES/EN 1-page ATS PASS)

- [x] **T10** — Implement and verify the cover letter CLI, YAML model, template, and PDF audit | Specs: S12

## Log

- **L1 (2026-11-27):** User original request: "compae, pilla, quiero crear un generador de cv para mi, que cumpla lo mejor que se pueda con filtros ATS automatizados, y sea bueno. antes de iniciar cualquier desarrollo, quiero que me ayudes a elegir las mejores herramientas para esto"
- **L2 (2026-11-27):** Architecture decisions locked with user:
  - "Me gustaria que tuviera formato harvard, me gusta la idea de YAML + typst."
  - "Me gustaria que soporte exportar o crear en varios idiomas, ES y EN"
  - "Como podemos hacer para que ya venga con todas las dependencias? Que solo sea instalar una cosa, mis bots viven en un servidor, entonces, que sea solo instalar una cosa mi dqf-cv y listo" -> "Me voy por rust"
  - "que opinas de crear un tool tipo dqf-cv setup y cree la base del maestro, y ese genere los basicos, genericos, y ahi el agente edita y coloca la informacion y que haya opcion de pasarle rutas de otras variantes o todo el contexto por mcp y asi"
  - Bilingual model chosen: "el primero" (single bilingual `cv.master.yaml` with `{ es, en }`).
  - "hay que diseniar un buen -h ==help que explique todo, incluso diseniar un skill que explique como se usa a mas profundidad si hace falta"
- **L3 (2026-11-27):** User provided real CVs in `examples/` (`cv_diego_quintana.pdf`, `cv_diego_quintana_en.pdf`; both 1-page US Letter) and requested ODD plan: "Vale, cree una carpeta @[examples] con un CV mio (ingles y espaniol) con informacion mia, para que tengas para probar haz el plan usando odd"
- **L4 (2026-11-27):** User authorized implementation with strict orchestration constraint: "Implementa utilizando hc --skill, utiliza sub agentes de opencode usando gpt 6.2 sol, tu eres un agente orquestador, solo unicamente, orquestaras y delegaras toda las tareas de construir a delgar, escribe un AGENTS.md con esas instrucciones y explicacion de hc --skill cuando descubras que es"
- **L5 (2026-11-27):** Discovered `hc` = `herdr-core` (current terminal `HC_TERMINAL_ID=t23`), verified `opencode mini --model openai/gpt-6.2-sol` and OpenAI auth available, verified `rustc 1.99.1`, `pdftotext 26.10.0`, and open-license Liberation fonts in `/usr/share/fonts/liberation/`. Created `AGENTS.md`, `.gitignore`, and `odd/tasks/dqf-cv.md`. Ready to initialize git branch `feat/dqf-cv-mvp` and launch T1 via `hc`.
- **L6 (2026-11-27):** Completed all 6 ODD tasks (`T1`–`T6`) strictly via delegated `hc` `opencode mini --model openai/gpt-6.2-sol` workers (`a3b0e84`, `1439e46`, `bd28a12`, `27c5e57`, `f70d70a`, `f518268`). Independent orchestrator verification: 46/46 `cargo test` passed, `cargo clippy --all-targets -- -D warnings` passed, `cargo fmt --check` passed, `target/release/dqf-cv` (63M) links only standard libc/libm/libgcc_s (`ldd`), and `PATH="" ./target/release/dqf-cv check` passed ATS (1 page) on both `out/diego-e2e/cv-es.pdf` (2,176 chars) and `out/diego-e2e/cv-en.pdf` (2,076 chars). All temporary `hc` workers killed and removed. Engram mirror pending project registration in Engram store.
- **L7 (2026-11-27):** User chose GitHub Releases distribution: "como lo podemos hacer para instalarlo por cargo ?" -> "Que tan complicado seria usar crates.io? es mejor eso o github realeses?" -> "github realeses". Added S9 and T7; launching `t7-release` via `hc`.
- **L8 (2026-11-27):** Completed T7 via `t7-release` (`opencode mini --model openai/gpt-6.2-sol`). Independent verification: 46/46 `cargo test --locked`, 4/4 `sh tests/install.sh`, `sh -n install.sh`, `clippy -D warnings`, `fmt --check`, `PATH="" ./target/release/dqf-cv --version` -> `dqf-cv 0.1.0`, optimized release binary 43M (-31% vs 63M). Worker cleaned up.
- **L9 (2026-11-27):** User tested `out/diego-e2e/cv-en.pdf` in OpenResume Parser and ran his live bot with the published `v0.1.0` Release. Feedback: (1) OpenResume merged Company/Job Title and School/Degree/Date because Harvard Experience & Education were single-line concatenated; (2) Links were blank because generic labels (`Portfolio`/`GitHub`/`LinkedIn`) hid URLs from text-only parsers; (3) "otra cosa que vale la pena corregir en educacion, pide el mes, podemos hacerlo opcional el mes. Esto es lo que hizo mi agente de ia." Added S10 and T8; launching `t8-ats-polish` via `hc`.
- **L10 (2026-11-27):** Completed T8 via `t8-ats-polish` (`opencode mini --model openai/gpt-6.2-sol`). Independent verification: 50/50 `cargo test --locked`, `clippy -D warnings`, `fmt --check`, `dqf-cv check` ATS PASS (1 page) on regenerated `out/diego-e2e/cv-en.pdf` (2,110 chars) and `cv-es.pdf` (2,209 chars), `pdftotext -layout` confirmed clean 2-line Harvard Company/Role and Institution/Degree+2025 separation with unbroken visible URLs. Worker cleaned up.
- **L11 (2026-11-27):** User requested adding education description + 2020–2025 range to `cv-en`: "Podes actualizar el cv-en para agregarle descripcion a la educacion? 2020 - 2025 Durante mi formación, participé en hackatones como IEEEXtreme 18.0, fortaleciendo habilidades en planificación, análisis de requisitos y resolución de problemas. Además, he desarrollado habilidades practicas de desarrollo enfocado en la web y DevOps." Added S11/T9 (optional `description` & `bullets` on `Education`) and launched `t9-edu-desc` via `hc`.
- **L12 (2026-11-27):** Completed T9 via `t9-edu-desc` (`opencode mini --model openai/gpt-6.2-sol`). Independent verification: 55/55 `cargo test --locked`, `clippy -D warnings`, `fmt --check`, `dqf-cv check` ATS PASS (1 page) on regenerated `out/diego-e2e/cv-en.pdf` (2,329 chars) and `cv-es.pdf` (2,470 chars) with `2020 – 2025` and education description. Worker cleaned up.
- **L13 (2026-12-03)** — Completed T10 in the local `feat/cover-letter` checkout. The session's delegated builders were used because `hc` was unavailable and OpenCode did not start on this host. All 61 Rust tests and four installer checks passed, along with formatting and Clippy. The reference letter passed the one-page audit and independent PDF extraction. Rebuilt Spanish and English CVs matched the text, links, and page counts of the existing PDFs.
