# AGENTS.md — `dqf-cv` Orchestration & `hc` (`herdr-core`) Guide

## Orchestration Model (MANDATORY)

This repository uses an **Orchestrator + Delegated Builders** workflow:

- **Orchestrator (Parent Agent):**
  - Strictly orchestrates, plans, tracks ODD progress (`odd/tasks/dqf-cv.md`), owns `git` commits, reviews diffs, and verifies results.
  - **NEVER writes or edits application/build code directly.** Every implementation, build, test, and skill-authoring task is delegated to an `opencode` subagent running **`openai/gpt-6.2-sol`** inside a persistent `hc` terminal.
- **Delegated Builders (`opencode` via `hc`):**
  - Execute assigned ODD tasks strictly within their declared `## Allowed edit surfaces`.
  - Read `odd/tasks/dqf-cv.md` up to `## Log` before editing.
  - Follow TDD (RED -> GREEN -> refactor with `cargo test`) and keep `stdout` clean in MCP code (`stderr` only for logs).
  - Do **NOT** spawn additional subagents or run `git commit`.
  - Report completion or blockers back to the orchestrator using `hc send <parent-id> "<summary>"`.

---

## What Is `hc` (`herdr-core`)?

`hc` is the CLI for **herdr-core**, a persistent terminal manager designed to run programs and interactive AI agents that stay alive, watchable, and steerable (distinct from the older `herdr` multiplexer; window layout belongs to `herdr-app --skill`).

- Every terminal has an address (`t23`, a `--name`, or `machine/t7`). Your own address is `$HC_TERMINAL_ID`.
- Child terminals you launch terminate when your terminal ends unless started with `--outlive-parent`.
- Piped output is JSON except for `run`, `exec`, `read`, and `file read`.

### Delegating to `opencode` (`openai/gpt-6.2-sol`) with `hc`

1. **Check templates first:** `hc templates` (templates live in `~/.config/herdr-core/templates/<name>.md`).
2. **Launch interactively in the background (`--bg`) — NEVER use one-shot print modes:**
   ```sh
   hc run --bg --name t1-domain --cwd /home/diego/Projects/dqf-cv \
     opencode mini --model openai/gpt-6.2-sol
   ```
3. **Wait for readiness before sending the task** (or inspect with `hc read` if a prompt/dialog blocks startup):
   ```sh
   hc wait t1-domain
   hc send t1-domain "Read odd/tasks/dqf-cv.md up to ## Log. Execute T1 (S2) only. Allowed edit surfaces: ... No subagents. Report with: hc send $HC_TERMINAL_ID '<result or blocker>'"
   ```
4. **Wait and monitor (never poll with `sleep`):**
   ```sh
   hc ls                        # list live terminals
   hc get t1-domain             # observed status: idle | working | done | blocked | error
   hc wait --children any       # wait for next child completion or incoming message
   hc wait --children all       # wait until all children stop working
   hc read --lines 100 t1-domain
   ```
5. **Handle child reports and recovery:**
   - Reports arrive as `<hc from="tXX name">...</hc>`. Always verify actual files and tests before accepting.
   - If status is `blocked` (permission/question), inspect via `hc read <t>` and resolve or escalate to the user. Never force-send past a permission prompt.
   - Do not blindly resend after a failed `send`; `hc read <t>` first to confirm whether it arrived.
6. **Clean up completed workers you started:**
   ```sh
   hc kill t1-domain && hc rm t1-domain
   ```
7. **Safety rules:**
   - Never run `hc server stop` or `hc server restart` unless explicitly asked (it affects every terminal on the host).
   - Never kill terminals you did not start (`hc ls` shows the user's other live sessions).

---

## Project Architecture Contract (`dqf-cv`)

- **Goal:** Single zero-dependency Rust binary (`dqf-cv`) generating ATS-strict Harvard CVs in ES and EN from a bilingual YAML master (`cv.master.yaml`) and optional variants.
- **Hexagonal layout:**
  - `src/domain/` — Bilingual YAML model (`LocalizedText`, `CvDocument`, `CvVariant`), validation, merge logic, `schemars` JSON Schema.
  - `src/render/` — Embedded Typst engine (`typst-as-lib` + `typst-pdf`), Harvard single-column `.typ` template, embedded open-license ATS-safe fonts (`Liberation Serif` / `Liberation Sans`).
  - `src/ats/` — In-memory PDF text extraction, reading-order check, link check, and page-count guard (zero runtime `pdftotext` dependency).
  - `src/cli/` — `clap` CLI (`setup`, `build`, `check`, `mcp`, `skill`) with progressive `-h` (concise) and `--help` (comprehensive examples & ATS rules).
  - `src/mcp/` — Official Rust MCP SDK (`rmcp`) over `stdio` exposing `get_schema`, `validate_cv`, and `render_cv`.
  - `skills/dqf-cv/` — LLM-first skill (`SKILL.md`, `assets/`, `references/`) embedded in the binary via `dqf-cv skill`.
- **Hard invariants:**
  - Never mutate `cv.master.yaml` during `build` or MCP `render_cv`.
  - `dqf-cv mcp` must write **only** JSON-RPC frames to `stdout`; all logs go to `stderr`.
  - Do not commit personal PDFs from `examples/` into git history.
