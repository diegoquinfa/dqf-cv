macro_rules! guide {
    ($command:literal) => {
        concat!(
            $command,
            "\n\nHarvard ATS rules:\n",
            "  Use one US Letter column, standard section headings, and selectable text.\n",
            "  Keep contact details in the body. Use short URLs as clickable link labels\n",
            "  (e.g. github.com/handle) so text-only parsers can read them. Avoid icons,\n",
            "  graphics, and tables. Aim for one page; check the extracted reading order."
        )
    };
}

pub(super) const ROOT: &str = guide!(
    "Workflow:
  Run setup, replace the synthetic data in cv.master.yaml, then build each
  language. Add variants for targeted copies without changing the master.
  Run check independently before submitting any PDF. To write a cover letter,
  start with dqf-cv letter init.

Examples:
  dqf-cv setup
  dqf-cv build --input cv.master.yaml --lang es --out out/cv-es.pdf
  dqf-cv build --input cv.master.yaml --variant variants/example.yaml --lang en --out out/targeted.pdf
  dqf-cv check out/targeted.pdf --show-text
  dqf-cv letter build --input letter.yaml --lang en --out out/letter-en.pdf
  MCP client config:
  {\"mcpServers\":{\"dqf-cv\":{\"command\":\"dqf-cv\",\"args\":[\"mcp\"]}}}

Exit codes:
  0  Success, help, or version.
  1  ATS failure or command error.
  2  Invalid command-line arguments.

Run dqf-cv <COMMAND> --help for the command's full guide."
);

pub(super) const SETUP: &str = guide!(
    "Workflow:
  Scaffold in DIR (default: the current directory). Edit cv.master.yaml,
  then rebuild the Spanish and English PDFs using dqf-cv build.
  Creates cv.master.yaml, variants/example.yaml, out/cv-es.pdf, and
  out/cv-en.pdf. Both PDFs are audited before any starter files are written.
  Existing starter files are refused unless --force is used. --force
  replaces those files, including any edits; it is not a merge.

Examples:
  dqf-cv setup
  dqf-cv setup starter
  dqf-cv setup starter --force

Exit codes:
  0  Starter files created, or help shown.
  1  File conflict, starter audit failure, or command error.
  2  Invalid command-line arguments."
);

pub(super) const BUILD: &str = guide!(
    "Workflow:
  Validate the input master and optional variant, render the selected language,
  and write the PDF (creating parent directories) before auditing it.
  Dates require a year: use { year: 2025 } or add an optional month (1–12).
  The variant and --max-pages affect only this build; the master is not changed.
  The page limit comes from the resolved CV (default: 1) unless overridden.
  A failed audit keeps the PDF for inspection. --allow-ats-errors changes the
  exit status of failed audits, not the report or handling of command errors.
  --json writes the audit report, including extracted text, to stdout.

Examples:
  dqf-cv build --input cv.master.yaml --lang es --out out/cv-es.pdf
  dqf-cv build --input cv.master.yaml --variant variants/example.yaml --lang en --out out/targeted.pdf
  dqf-cv build --input cv.master.yaml --lang en --out out/cv-en.pdf --json

Exit codes:
  0  Audit passed, ATS errors allowed, or help shown.
  1  Audit failed without --allow-ats-errors, or a command error occurred.
  2  Invalid command-line arguments."
);

pub(super) const CHECK: &str = guide!(
    "Workflow:
  Inspect any existing PDF for readable text and the page limit. No YAML
  is needed, so this does not verify source-specific headings or contacts.
  Use --show-text to inspect the reading order yourself. JSON output always
  includes the extracted text and findings. The PDF is not changed.

Examples:
  dqf-cv check out/cv-en.pdf --show-text
  dqf-cv check out/cv-en.pdf --max-pages 2 --json

Exit codes:
  0  Audit passed, or help shown.
  1  ATS errors or an unreadable/invalid PDF.
  2  Invalid command-line arguments."
);

pub(super) const MCP: &str = guide!(
    "Workflow:
  Configure your MCP client to launch dqf-cv mcp over stdio. Use the binary's
  full path if it is not on the client's PATH. Stdout carries only JSON-RPC;
  process diagnostics go to stderr.

  get_schema returns both CV schemas and ATS rules. validate_cv checks a
  document without writing files. render_cv writes a PDF and returns its
  path, page count, and ATS report. Check ats_report.passed before submitting.

  Pass exactly one of master_path, cv (object), or cv_yaml (YAML string).
  variant_path requires master_path. Inline overrides apply after any file
  variant. For rendering, also pass lang (es or en), out_path, and optionally
  max_pages. Relative paths are resolved from the server's working directory.

Examples:
  dqf-cv mcp --help
  MCP client config:
  {\"mcpServers\":{\"dqf-cv\":{\"command\":\"dqf-cv\",\"args\":[\"mcp\"]}}}

Exit codes:
  0  Server closed normally, or help shown.
  1  Server startup or runtime error; individual tool errors use JSON-RPC.
  2  Invalid command-line arguments."
);

pub(super) const SKILL: &str = guide!(
    "Workflow:
  Print the embedded SKILL.md to stdout, or use --install DIR to write
  DIR/dqf-cv with SKILL.md, example YAML assets, and the reference guide.
  The install checks all targets before writing. Use --force with --install
  only when you intend to replace existing bundled files.

Examples:
  dqf-cv skill --help
  dqf-cv skill
  dqf-cv skill --install ./skills

Exit codes:
  0  Skill printed or installed, or help shown.
  1  File conflict or command error.
  2  Invalid command-line arguments."
);

pub(super) const LETTER: &str = "Workflow:
  Create an editable YAML with letter init, replace the example text, then
  use letter build to render and audit the letter in English or Spanish.

Examples:
  dqf-cv letter init
  dqf-cv letter build --input letter.yaml --lang en --out out/letter-en.pdf

Exit codes:
  0  Success or help shown.
  1  ATS failure or command error.
  2  Invalid command-line arguments.

Run dqf-cv letter <COMMAND> --help for the command's full guide.";

pub(super) const LETTER_INIT: &str = "Workflow:
  Create a bilingual cover letter starter at the given YAML path
  (default: letter.yaml). A starter path that already exists is refused.
  Replace the example text before building. Use {es, en} mappings or plain
  strings for text shared between languages.

Examples:
  dqf-cv letter init
  dqf-cv letter init applications/letter.yaml

Exit codes:
  0  Starter created or help shown.
  1  File conflict or command error.
  2  Invalid command-line arguments.";

pub(super) const LETTER_BUILD: &str = "Workflow:
  Validate the YAML, render the selected language, and audit the PDF in
  memory before writing it. The default page limit is one. An ATS failure
  prints the audit and leaves any previous PDF in place. With --json, the
  report includes extracted text.
  Keep the letter concise and use readable URLs as clickable link labels.

Examples:
  dqf-cv letter build --input letter.yaml --lang en --out out/letter-en.pdf
  dqf-cv letter build --input letter.yaml --lang es --out out/letter-es.pdf --json

Exit codes:
  0  Audit passed and PDF written, or help shown.
  1  ATS failure or command error.
  2  Invalid command-line arguments.";
