use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dqf_cv::domain::{CvDocument, CvVariant};
use serde_json::{Value, json};

const MASTER: &str = include_str!("fixtures/synthetic-cv.yaml");
const VARIANT: &str = "filter: { ids: [current] }\nheadline: Variant headline\n";
const TIMEOUT: Duration = Duration::from_secs(30);

struct Session {
    dir: PathBuf,
    child: Option<Child>,
    stdout: Receiver<std::io::Result<String>>,
    next_id: u32,
}

impl Session {
    fn start() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let temp = std::env::temp_dir().canonicalize().unwrap();
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
            .canonicalize()
            .unwrap();
        assert!(
            !temp.starts_with(workspace),
            "use a TMPDIR outside the repo"
        );
        let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let dir = temp.join(format!(
            "dqf-cv-mcp-{}-{}-{}",
            std::process::id(),
            timestamp.as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        fs::create_dir(&dir).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_dqf-cv"))
            .arg("mcp")
            .current_dir(&dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let (send, receive) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        let mut session = Self {
            dir,
            child: Some(child),
            stdout: receive,
            next_id: 1,
        };
        let result = session.request(
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": { "name": "dqf-cv-integration", "version": "1.0.0" }
            }),
        );
        assert_eq!(result["protocolVersion"], "2025-11-25");
        assert_eq!(result["serverInfo"]["name"], "dqf-cv");
        assert!(result["capabilities"]["tools"].is_object());
        session.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        session
    }

    fn send(&mut self, message: Value) {
        let stdin = self.child.as_mut().unwrap().stdin.as_mut().unwrap();
        writeln!(stdin, "{message}").unwrap();
        stdin.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let line = self
            .stdout
            .recv_timeout(TIMEOUT)
            .unwrap_or_else(|error| {
                panic!("{method}: no response on stdout: {error}");
            })
            .unwrap();
        let frame: Value = serde_json::from_str(&line)
            .unwrap_or_else(|error| panic!("{method}: non-JSON-RPC line {line:?}: {error}"));
        assert_eq!(frame["jsonrpc"], "2.0", "{frame}");
        assert_eq!(frame["id"], id, "{frame}");
        assert!(
            frame["result"].is_object() && frame.get("error").is_none(),
            "{frame}"
        );
        frame["result"].clone()
    }

    fn call(&mut self, name: &str, arguments: Value) -> Value {
        self.request("tools/call", json!({"name": name, "arguments": arguments}))
    }

    fn data(&mut self, name: &str, arguments: Value) -> Value {
        let result = self.call(name, arguments);
        assert_ne!(result["isError"], true, "{result}");
        assert!(result["structuredContent"].is_object(), "{result}");
        result["structuredContent"].clone()
    }

    fn write_inputs(&self) {
        fs::write(self.dir.join("master.yaml"), MASTER).unwrap();
        fs::write(self.dir.join("variant.yaml"), VARIANT).unwrap();
    }

    fn assert_inputs_unchanged(&self) {
        assert_eq!(
            fs::read(self.dir.join("master.yaml")).unwrap(),
            MASTER.as_bytes()
        );
        assert_eq!(
            fs::read(self.dir.join("variant.yaml")).unwrap(),
            VARIANT.as_bytes()
        );
    }

    fn assert_pdf(&self, data: &Value, path: &str, lang: &str, limit: u32, text: &str) {
        assert_eq!(data["pdf_path"], path);
        assert_eq!(data["language"], lang);
        assert_eq!(data["pages"], 1);
        assert_eq!(data.as_object().unwrap().len(), 4, "{data}");
        let report = &data["ats_report"];
        assert_eq!(report["max_pages"], limit);
        assert_eq!(report["page_count"], data["pages"]);
        assert_eq!(report["passed"], true, "{report}");
        assert!(
            report["extracted_text"].as_str().unwrap().contains(text),
            "{report}"
        );
        let bytes = fs::read(self.dir.join(path)).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
        assert_eq!(
            lopdf::Document::load_mem(&bytes).unwrap().get_pages().len(),
            1
        );
    }

    fn finish(mut self) {
        self.child.as_mut().unwrap().stdin.take();
        assert!(
            matches!(
                self.stdout.recv_timeout(TIMEOUT),
                Err(mpsc::RecvTimeoutError::Disconnected)
            ),
            "expected EOF without trailing output"
        );
        let output = self.child.take().unwrap().wait_with_output().unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
        fs::remove_dir_all(&self.dir).unwrap();
    }
}

fn inline() -> Value {
    json!(CvDocument::from_yaml(MASTER).unwrap())
}

#[test]
fn reports_startup_failures_only_on_stderr() {
    let output = Command::new(env!("CARGO_BIN_EXE_dqf-cv"))
        .arg("mcp")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("MCP initialization failed")
    );
}

#[test]
fn lists_three_tools_and_exports_both_domain_schemas() {
    let mut mcp = Session::start();
    let list = mcp.request("tools/list", json!({}));
    let tools = list["tools"].as_array().unwrap();
    let mut names: Vec<_> = tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["get_schema", "render_cv", "validate_cv"]);
    for tool in tools {
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
    }
    let render = tools
        .iter()
        .find(|tool| tool["name"] == "render_cv")
        .unwrap();
    for key in [
        "master_path",
        "variant_path",
        "overrides",
        "cv",
        "cv_yaml",
        "lang",
        "out_path",
        "max_pages",
    ] {
        assert!(
            render["inputSchema"]["properties"].get(key).is_some(),
            "{key}: {render}"
        );
    }

    let data = mcp.data("get_schema", json!({}));
    assert_eq!(data["cv_document"], json!(CvDocument::json_schema()));
    let project = &data["cv_document"]["$defs"]["Project"];
    assert!(
        project["properties"]["url_label"]["anyOf"]
            .as_array()
            .unwrap()
            .iter()
            .any(|choice| choice["$ref"] == "#/$defs/LocalizedText")
    );
    assert_eq!(project["required"], json!(["name"]));
    assert_eq!(data["cv_variant"], json!(CvVariant::json_schema()));
    let rules = data["ats_rules"].as_array().unwrap();
    assert!(
        rules
            .iter()
            .any(|r| r.as_str().unwrap().contains("US Letter"))
    );
    mcp.finish();
}

#[test]
fn validates_path_and_both_inline_formats_with_overrides() {
    let mut mcp = Session::start();
    mcp.write_inputs();
    for args in [
        json!({"master_path": "master.yaml", "variant_path": "variant.yaml",
               "overrides": {"summary": "Targeted summary"}}),
        json!({"cv": inline(), "overrides": {"headline": "Inline headline"}}),
        json!({"cv_yaml": MASTER}),
    ] {
        let data = mcp.data("validate_cv", args);
        assert_eq!(data["valid"], true, "{data}");
        assert_eq!(data["errors"], json!([]));
    }
    mcp.assert_inputs_unchanged();
    mcp.finish();
}

#[test]
fn reports_clear_validation_errors_without_writing_files() {
    let mut mcp = Session::start();
    let mut invalid = inline();
    invalid["email"] = json!("not-an-email");
    for (args, expected) in [
        (json!({}), "exactly one"),
        (json!({"cv": inline(), "cv_yaml": MASTER}), "exactly one"),
        (
            json!({"cv": inline(), "variant_path": "variant.yaml"}),
            "requires master_path",
        ),
        (json!({"master_path": "missing.yaml"}), "missing.yaml"),
        (json!({"cv_yaml": "not: [valid"}), "invalid YAML"),
        (json!({"cv": {"email": "not-an-email"}}), "missing field"),
        (json!({"cv": invalid}), "email"),
        (
            json!({"cv": inline(), "overrides": {"experience_bullets": {"unknown": ["Not found"]}}}),
            "overrides: experience_bullets.unknown",
        ),
    ] {
        let data = mcp.data("validate_cv", args);
        assert_eq!(data["valid"], false, "{data}");
        assert!(
            data["errors"][0].as_str().unwrap().contains(expected),
            "{data}"
        );
    }
    assert!(fs::read_dir(&mcp.dir).unwrap().next().is_none());
    mcp.finish();
}

#[test]
fn renders_path_variant_then_inline_overrides_without_mutating_inputs() {
    let mut mcp = Session::start();
    mcp.write_inputs();
    let out = "nested/out/en.pdf";
    let data = mcp.data(
        "render_cv",
        json!({
            "master_path": "master.yaml", "variant_path": "variant.yaml",
            "overrides": {"headline": "Targeted engineer", "settings": {"max_pages": 3}},
            "lang": "en", "out_path": out, "max_pages": 2
        }),
    );
    mcp.assert_pdf(&data, out, "en", 2, "Targeted engineer");
    let text = data["ats_report"]["extracted_text"].as_str().unwrap();
    assert!(
        text.contains("Example Labs") && !text.contains("Example Works"),
        "{text}"
    );
    assert!(!text.contains("Variant headline"), "{text}");
    mcp.assert_inputs_unchanged();
    mcp.finish();
}

#[test]
fn renders_inline_cv_and_yaml_to_valid_pdfs() {
    let mut mcp = Session::start();
    for (mut args, path, text) in [
        (
            json!({"cv": inline(), "overrides": {"headline": "Inline headline"}}),
            "out/object.pdf",
            "Inline headline",
        ),
        (json!({"cv_yaml": MASTER}), "out/yaml.pdf", "Resumen"),
    ] {
        args["lang"] = json!("es");
        args["out_path"] = json!(path);
        let data = mcp.data("render_cv", args);
        mcp.assert_pdf(&data, path, "es", 1, text);
    }
    assert!(!mcp.dir.join("cv.master.yaml").exists());
    mcp.finish();
}

#[test]
fn rejects_yaml_input_aliases_and_invalid_render_options_without_writing() {
    let mut mcp = Session::start();
    mcp.write_inputs();
    fs::hard_link(mcp.dir.join("master.yaml"), mcp.dir.join("alias.pdf")).unwrap();
    for out in ["master.yaml", "variant.yaml", "alias.pdf"] {
        let result = mcp.call(
            "render_cv",
            json!({
                "master_path": "master.yaml", "variant_path": "variant.yaml",
                "lang": "en", "out_path": out
            }),
        );
        assert_eq!(result["isError"], true, "{result}");
        assert!(
            result["structuredContent"]["error"]
                .as_str()
                .unwrap()
                .contains("must not overwrite"),
            "{result}"
        );
    }
    let result = mcp.call(
        "render_cv",
        json!({
            "master_path": "master.yaml", "lang": "en", "max_pages": 0,
            "out_path": "not-created/out.pdf"
        }),
    );
    assert_eq!(result["isError"], true, "{result}");
    assert!(
        result["structuredContent"]["error"]
            .as_str()
            .unwrap()
            .contains("max_pages"),
        "{result}"
    );
    assert!(!mcp.dir.join("not-created").exists());
    #[cfg(target_os = "linux")]
    {
        let result = mcp.call(
            "render_cv",
            json!({
                "master_path": "master.yaml", "lang": "en", "out_path": "/dev/stdout"
            }),
        );
        assert_eq!(result["isError"], true, "{result}");
        assert!(
            result["structuredContent"]["error"]
                .as_str()
                .unwrap()
                .contains("output must be"),
            "{result}"
        );
    }
    mcp.assert_inputs_unchanged();
    assert_eq!(
        fs::read(mcp.dir.join("alias.pdf")).unwrap(),
        MASTER.as_bytes()
    );
    mcp.finish();
}
