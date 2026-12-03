# dqf-cv

Generate ATS-friendly PDFs in English and Spanish from YAML, with single-column Harvard-style CVs and cover letters. The Linux release binary bundles the renderer, fonts, and PDF audit tools.

## Install from GitHub Releases

On Linux x86_64 or aarch64:

```sh
curl -fsSL https://github.com/diegoquinfa/dqf-cv/releases/latest/download/install.sh | sh
```

The installer verifies the archive against `SHA256SUMS.txt` and installs to `${HOME}/.local/bin` by default. Set `DQF_CV_INSTALL_DIR` to change the destination or if `HOME` is unset. Set `DQF_CV_VERSION` to a tag such as `v0.1.0` to pin a release. Add the install directory to your `PATH` if needed, then run `dqf-cv --version`.

**Private repositories:** Export `GITHUB_TOKEN` with read access to the repository and use the GitHub CLI:

```sh
GH_TOKEN="$GITHUB_TOKEN" gh release download --repo diegoquinfa/dqf-cv --pattern install.sh --output install.sh
sh install.sh
```

Use `DQF_CV_REPO` for a different `owner/repo`, or `DQF_CV_BASE_URL` for a trusted mirror directory serving the archive and `SHA256SUMS.txt`. The installer does not send `GITHUB_TOKEN` to a mirror.

**Build from source:** With a current stable Rust toolchain, run `cargo install --locked --path .` from a checkout.

## Quickstart

1. Run `dqf-cv setup my-cv` to create starter PDFs, a bilingual `cv.master.yaml`, and an example variant.
2. Edit `my-cv/cv.master.yaml`, then run:

   ```sh
   cd my-cv
   dqf-cv build --input cv.master.yaml --lang en --out out/cv-en.pdf
   dqf-cv check out/cv-en.pdf --show-text
   ```

3. Run `dqf-cv skill` for the agent guide, or `dqf-cv skill --install ./skills` to export it. Run `dqf-cv --help` for the full CLI.

## Cover letters

Run `dqf-cv letter init` to create `letter.yaml`, then replace the example
with your own cover letter. Use `{es, en}` mappings for translated text and
plain strings for text shared across languages.

```sh
dqf-cv letter build --input letter.yaml --lang en --out out/letter-en.pdf
dqf-cv letter build --input letter.yaml --lang es --out out/letter-es.pdf
```

The build checks the PDF's text, reading order, links, and page count before
writing it. The page limit defaults to one, with `--max-pages N` to override
it. If the audit fails, any existing PDF stays in place. Use `--json` to get
the audit report with extracted text.

## MCP over stdio

Add this entry to a client that supports `mcpServers`. Use the binary's absolute path if the client cannot find it on `PATH`.

```json
{
  "mcpServers": {
    "dqf-cv": { "command": "dqf-cv", "args": ["mcp"] }
  }
}
```

The server exposes `get_schema`, `validate_cv`, and `render_cv`.

## Tag a release

From the commit to release, make sure `Cargo.toml` has the intended version, then push the matching tag:

```sh
git tag -a v0.1.0 -m "Release v0.1.0"
git push origin v0.1.0
```

The workflow publishes both musl archives, `SHA256SUMS.txt`, and `install.sh` after checks pass. A manual workflow run builds artifacts without publishing a release.
