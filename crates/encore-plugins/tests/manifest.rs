use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use encore_plugins::codec::{HandledMessage, Id, RequestMatcher};
use encore_plugins::manifest::{
    resolve_command, CommandResolutionError, Manifest, OptionType,
};
use encore_plugins::ECHO_MANIFEST_TOML;
use tempfile::tempdir;

const DOC_31_EXAMPLE: &str = r#"
api = 1                           # host API version this plugin is written for

[plugin]
id          = "usdb"
name        = "USDB"
version     = "1.0.0"
description = "The UltraStar community song database"
homepage    = "https://usdb.animux.de"
icon        = "icon.png"

[run.macos]                       # one universal binary for both Mac architectures
command = "bin/usdb-macos"

[run.windows-x86_64]
command = "bin/usdb.exe"

[run.linux-x86_64]
command = "bin/usdb-linux-x86_64"
args    = ["--log", "info"]
env     = { RUST_LOG = "info" }

[run.default]                     # any other computer: a script and an interpreter from PATH
command = "python3"
args    = ["main.py"]

[[options]]
key      = "username"
type     = "text"
label    = "Username"
required = true

[[options]]
key      = "password"
type     = "password"
label    = "Password"
required = true

[[options]]
key     = "videoQuality"
type    = "select"
label   = "Video quality"
default = "1080"
choices = [
  { value = "1080", label = "1080p" },
  { value = "720",  label = "720p" },
  { value = "none", label = "No video" },
]

[[options]]
key     = "languages"
type    = "multiselect"
label   = "Languages"
help    = "Only show songs in these languages"
default = ["en", "de"]
choices = [
  { value = "en", label = "English" },
  { value = "de", label = "German" },
  { value = "fr", label = "French" },
]

[[options]]
key     = "duetsOnly"
type    = "checkbox"
label   = "Duets only"
default = false
"#;

#[test]
fn test_parse_doc_31_example() {
    let manifest = Manifest::parse(DOC_31_EXAMPLE).expect("valid doc-31 example");
    assert_eq!(manifest.api, 1);
    assert_eq!(manifest.plugin.id, "usdb");
    assert_eq!(manifest.plugin.name, "USDB");
    assert_eq!(manifest.plugin.version.to_string(), "1.0.0");
    assert_eq!(manifest.plugin.description.as_deref(), Some("The UltraStar community song database"));
    assert_eq!(manifest.plugin.homepage.as_deref(), Some("https://usdb.animux.de"));
    assert_eq!(manifest.plugin.icon.as_deref(), Some("icon.png"));

    assert!(manifest.run.contains_key("macos"));
    assert!(manifest.run.contains_key("windows-x86_64"));
    assert!(manifest.run.contains_key("linux-x86_64"));
    assert!(manifest.run.contains_key("default"));

    assert_eq!(manifest.options.len(), 5);
    assert_eq!(manifest.options[0].key, "username");
    assert_eq!(manifest.options[0].r#type, OptionType::Text);
    assert!(manifest.options[0].required);

    assert_eq!(manifest.options[2].key, "videoQuality");
    assert_eq!(manifest.options[2].r#type, OptionType::Select);
    assert_eq!(manifest.options[2].choices.as_ref().unwrap().len(), 3);
}

#[test]
fn test_unsupported_api_version() {
    let toml = DOC_31_EXAMPLE.replace("api = 1", "api = 2");
    let err = Manifest::parse(&toml).expect_err("api 2 must fail");
    assert_eq!(err.to_string(), "Made for a different version of the app");

    let toml0 = DOC_31_EXAMPLE.replace("api = 1", "api = 0");
    let err0 = Manifest::parse(&toml0).expect_err("api 0 must fail");
    assert_eq!(err0.to_string(), "Made for a different version of the app");
}

#[test]
fn test_validation_plugin_id() {
    // Too short (1 char)
    let toml = DOC_31_EXAMPLE.replace("id          = \"usdb\"", "id = \"u\"");
    let err = Manifest::parse(&toml).expect_err("id too short");
    assert!(err.to_string().contains("plugin.id"), "error must name plugin.id: {err}");

    // Uppercase
    let toml = DOC_31_EXAMPLE.replace("id          = \"usdb\"", "id = \"Usdb\"");
    let err = Manifest::parse(&toml).expect_err("id uppercase");
    assert!(err.to_string().contains("plugin.id"), "error must name plugin.id: {err}");

    // Starts with number
    let toml = DOC_31_EXAMPLE.replace("id          = \"usdb\"", "id = \"1usdb\"");
    let err = Manifest::parse(&toml).expect_err("id starting with digit");
    assert!(err.to_string().contains("plugin.id"), "error must name plugin.id: {err}");

    // More than 32 chars
    let long_id = "a".repeat(33);
    let toml = DOC_31_EXAMPLE.replace("id          = \"usdb\"", &format!("id = \"{long_id}\""));
    let err = Manifest::parse(&toml).expect_err("id too long");
    assert!(err.to_string().contains("plugin.id"), "error must name plugin.id: {err}");
}

#[test]
fn test_validation_plugin_name() {
    // Empty name
    let toml = DOC_31_EXAMPLE.replace("name        = \"USDB\"", "name = \"\"");
    let err = Manifest::parse(&toml).expect_err("empty name");
    assert!(err.to_string().contains("plugin.name"), "error must name plugin.name: {err}");

    // Too long (> 40 chars)
    let long_name = "N".repeat(41);
    let toml = DOC_31_EXAMPLE.replace("name        = \"USDB\"", &format!("name = \"{long_name}\""));
    let err = Manifest::parse(&toml).expect_err("name too long");
    assert!(err.to_string().contains("plugin.name"), "error must name plugin.name: {err}");
}

#[test]
fn test_validation_plugin_version() {
    let toml = DOC_31_EXAMPLE.replace("version     = \"1.0.0\"", "version = \"not-semver\"");
    let err = Manifest::parse(&toml).expect_err("invalid semver");
    assert!(err.to_string().contains("plugin.version"), "error must name plugin.version: {err}");
}

#[test]
fn test_validation_run_key() {
    let toml = DOC_31_EXAMPLE.replace("[run.macos]", "[run.invalid_os]");
    let err = Manifest::parse(&toml).expect_err("invalid run key");
    assert!(err.to_string().contains("run.invalid_os"), "error must name run key: {err}");
}

#[test]
fn test_validation_command_path_leaving_folder() {
    // Parent traversal
    let toml = DOC_31_EXAMPLE.replace("command = \"bin/usdb-macos\"", "command = \"../bin/usdb-macos\"");
    let err = Manifest::parse(&toml).expect_err("path with ..");
    assert!(err.to_string().contains("run.macos.command"), "error must name run command: {err}");

    // Absolute Unix path
    let toml_abs = DOC_31_EXAMPLE.replace("command = \"bin/usdb-macos\"", "command = \"/usr/bin/usdb-macos\"");
    let err_abs = Manifest::parse(&toml_abs).expect_err("absolute path");
    assert!(err_abs.to_string().contains("run.macos.command"), "error must name run command: {err_abs}");

    // Windows drive prefix
    let toml_win = DOC_31_EXAMPLE.replace("command = \"bin/usdb-macos\"", "command = \"C:/bin/usdb-macos\"");
    let err_win = Manifest::parse(&toml_win).expect_err("drive letter path");
    assert!(err_win.to_string().contains("run.macos.command"), "error must name run command: {err_win}");
}

#[test]
fn test_validation_unknown_option_type() {
    let toml = DOC_31_EXAMPLE.replace("type     = \"text\"", "type = \"slider\"");
    let err = Manifest::parse(&toml).expect_err("unknown option type");
    assert!(err.to_string().contains("options.username.type"), "error must name options.username.type: {err}");
}

#[test]
fn test_validation_option_default_wrong_type_or_outside_choices() {
    // Checkbox with string default
    let toml_bool = DOC_31_EXAMPLE.replace("default = false", "default = \"not-a-bool\"");
    let err_bool = Manifest::parse(&toml_bool).expect_err("checkbox default wrong type");
    assert!(err_bool.to_string().contains("options.duetsOnly.default"), "error must name default: {err_bool}");

    // Select with choice not in choices
    let toml_choice = DOC_31_EXAMPLE.replace("default = \"1080\"", "default = \"4k\"");
    let err_choice = Manifest::parse(&toml_choice).expect_err("select default outside choices");
    assert!(err_choice.to_string().contains("options.videoQuality.default"), "error must name default: {err_choice}");

    // Multiselect with choice not in choices
    let toml_multi = DOC_31_EXAMPLE.replace("default = [\"en\", \"de\"]", "default = [\"en\", \"es\"]");
    let err_multi = Manifest::parse(&toml_multi).expect_err("multiselect default outside choices");
    assert!(err_multi.to_string().contains("options.languages.default"), "error must name default: {err_multi}");
}

#[test]
fn test_validation_select_without_choices() {
    let toml = DOC_31_EXAMPLE.replace(
        "choices = [\n  { value = \"1080\", label = \"1080p\" },\n  { value = \"720\",  label = \"720p\" },\n  { value = \"none\", label = \"No video\" },\n]",
        "choices = []",
    );
    let err = Manifest::parse(&toml).expect_err("select without choices");
    assert!(err.to_string().contains("options.videoQuality.choices"), "error must name choices: {err}");
}

#[test]
fn test_validation_duplicate_option_keys() {
    let toml = format!(
        "{}\n[[options]]\nkey = \"username\"\ntype = \"text\"\nlabel = \"Username 2\"\n",
        DOC_31_EXAMPLE
    );
    let err = Manifest::parse(&toml).expect_err("duplicate option key");
    assert!(err.to_string().contains("options.username"), "error must name duplicate key: {err}");
}

#[test]
fn test_unknown_top_level_tables_and_fields_ignored() {
    let toml = format!(
        "{}\n[source]\ntype = \"usdb\"\nrate_limit = 10\n\n[plugin.extra]\nauthor = \"Test\"\n",
        DOC_31_EXAMPLE
    );
    let manifest = Manifest::parse(&toml).expect("unknown tables and fields should be ignored");
    assert_eq!(manifest.plugin.id, "usdb");
}

#[test]
fn test_run_for_selection() {
    let toml = r#"
api = 1
[plugin]
id = "test-run"
name = "Test Run"
version = "1.0.0"

[run.macos-aarch64]
command = "bin/mac-arm"

[run.macos]
command = "bin/mac-universal"

[run.default]
command = "python3"
args = ["main.py"]
"#;
    let manifest = Manifest::parse(toml).expect("valid manifest");

    // 1. Picks macos-aarch64 first
    let entry = manifest.run_for("macos", "aarch64").expect("match macos-aarch64");
    assert_eq!(entry.command, "bin/mac-arm");

    // 2. Picks macos when arch doesn't match
    let entry = manifest.run_for("macos", "x86_64").expect("match macos fallback");
    assert_eq!(entry.command, "bin/mac-universal");

    // 3. Picks default when OS doesn't match
    let entry = manifest.run_for("linux", "x86_64").expect("match default");
    assert_eq!(entry.command, "python3");

    // 4. Returns None when no match exists and no default
    let toml_no_default = r#"
api = 1
[plugin]
id = "test-run"
name = "Test Run"
version = "1.0.0"

[run.windows-x86_64]
command = "bin/win.exe"
"#;
    let manifest_no_default = Manifest::parse(toml_no_default).expect("valid manifest");
    assert!(manifest_no_default.run_for("macos", "aarch64").is_none());
}

#[test]
fn test_setup_for_selection_and_key_validation() {
    let toml = r#"
api = 1
[plugin]
id = "test-setup"
name = "Test Setup"
version = "1.0.0"

[run.macos]
command = "bin/run-mac"

[run.default]
command = "python3"

[setup.macos]
command = "bin/setup-mac"

[setup.default]
command = "uv"
args = ["sync", "--frozen"]
"#;
    let manifest = Manifest::parse(toml).expect("valid manifest with setup");
    let (run_key, _) = manifest.run_for_target("macos", "aarch64").expect("run target");
    let (setup_key, setup_entry) = manifest.setup_for_target("macos", "aarch64").expect("setup target");
    assert_eq!(setup_key, run_key, "setup must pick the same key run would on this computer");
    assert_eq!(setup_key, "macos");
    assert_eq!(setup_entry.command, "bin/setup-mac");

    // On linux, both pick default
    let (run_key_linux, _) = manifest.run_for_target("linux", "x86_64").expect("run target");
    let (setup_key_linux, setup_entry_linux) = manifest.setup_for_target("linux", "x86_64").expect("setup target");
    assert_eq!(setup_key_linux, run_key_linux);
    assert_eq!(setup_key_linux, "default");
    assert_eq!(setup_entry_linux.command, "uv");

    // Any other key in setup is a manifest error
    let toml_invalid_setup_key = r#"
api = 1
[plugin]
id = "test-setup-invalid"
name = "Test Setup"
version = "1.0.0"

[run.default]
command = "python3"

[setup.solaris]
command = "bin/setup-solaris"
"#;
    let err = Manifest::parse(toml_invalid_setup_key).expect_err("invalid setup key must fail");
    assert!(err.to_string().contains("setup.solaris"), "error must name invalid setup key: {err}");
}

#[test]
fn test_command_resolution() {
    let dir = tempdir().expect("temp dir");
    let bin_dir = dir.path().join("bin");
    fs::create_dir_all(&bin_dir).expect("create bin dir");

    let bin_file = bin_dir.join("test-bin");
    fs::write(&bin_file, b"binary").expect("write test-bin");

    let bin_exe = bin_dir.join("test-bin.exe");
    fs::write(&bin_exe, b"windows-binary").expect("write test-bin.exe");

    // 1. Path with / inside folder (Unix)
    let res = resolve_command("bin/test-bin", dir.path(), false).expect("resolved relative command");
    assert_eq!(res, bin_file);

    // 2. Path with / on Windows: adds .exe when missing
    let res_win = resolve_command("bin/test-bin", dir.path(), true).expect("resolved win .exe");
    assert_eq!(res_win, bin_exe);

    // 3. Path with / not found: gives "Needs <command>"
    let err = resolve_command("bin/nonexistent", dir.path(), false).expect_err("nonexistent command");
    assert_eq!(err, CommandResolutionError::NotFound("bin/nonexistent".to_string()));
    assert_eq!(err.to_string(), "Needs bin/nonexistent");

    // 4. Bare name looked up on PATH (e.g. sh, ls, or cargo which exists)
    let res_path = resolve_command("cargo", dir.path(), false);
    assert!(res_path.is_ok(), "cargo should be found on PATH");

    // 5. Bare name not found on PATH: gives "Needs <command>"
    let err_bare = resolve_command("definitely_not_a_binary_on_path_xyz123", dir.path(), false).expect_err("bare name not found");
    assert_eq!(err_bare, CommandResolutionError::NotFound("definitely_not_a_binary_on_path_xyz123".to_string()));
    assert_eq!(err_bare.to_string(), "Needs definitely_not_a_binary_on_path_xyz123");
}

#[test]
fn test_bad_icon_is_no_manifest_error() {
    let dir = tempdir().expect("temp dir");

    // 1. Missing icon: loads with no icon (None) and no manifest error
    let toml = format!(
        "{}\n[plugin]\nid = \"test-icon\"\nname = \"Test Icon\"\nversion = \"1.0.0\"\nicon = \"missing.png\"\n[run.default]\ncommand = \"cargo\"\n",
        "api = 1"
    );
    let mut manifest = Manifest::parse(&toml).expect("manifest parse succeeds");
    assert_eq!(manifest.plugin.icon.as_deref(), Some("missing.png"));
    let icon_path = manifest.validate_icon(dir.path());
    assert!(icon_path.is_none());
    assert!(manifest.plugin.icon.is_none(), "icon is cleared when missing");

    // 2. Icon over 1 MB (> 1,048,576 bytes)
    let large_icon = dir.path().join("large.png");
    let large_data = vec![0u8; 1_048_577];
    fs::write(&large_icon, &large_data).expect("write large file");
    let mut manifest_large = Manifest::parse(&toml.replace("missing.png", "large.png")).expect("parse");
    assert!(manifest_large.validate_icon(dir.path()).is_none());
    assert!(manifest_large.plugin.icon.is_none(), "icon is cleared when > 1MB");

    // 3. Icon not PNG or SVG (e.g. .jpg)
    let jpg_icon = dir.path().join("icon.jpg");
    fs::write(&jpg_icon, b"fake jpg").expect("write jpg");
    let mut manifest_jpg = Manifest::parse(&toml.replace("missing.png", "icon.jpg")).expect("parse");
    assert!(manifest_jpg.validate_icon(dir.path()).is_none());
    assert!(manifest_jpg.plugin.icon.is_none(), "icon is cleared when not png/svg");

    // 4. Valid PNG icon (square >= 256x256)
    let valid_png = dir.path().join("valid.png");
    let mut png_bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]; // 8 bytes magic
    png_bytes.extend_from_slice(&[0, 0, 0, 13]); // chunk len
    png_bytes.extend_from_slice(b"IHDR"); // chunk type
    png_bytes.extend_from_slice(&256u32.to_be_bytes()); // width 256
    png_bytes.extend_from_slice(&256u32.to_be_bytes()); // height 256
    png_bytes.extend_from_slice(&[8, 6, 0, 0, 0]); // bit depth, color type etc.
    fs::write(&valid_png, &png_bytes).expect("write valid png");
    let mut manifest_valid = Manifest::parse(&toml.replace("missing.png", "valid.png")).expect("parse");
    let validated = manifest_valid.validate_icon(dir.path());
    assert!(validated.is_some(), "valid png is kept");
    assert_eq!(manifest_valid.plugin.icon.as_deref(), Some("valid.png"));
}

#[tokio::test]
async fn test_codec_reading_writing_matching_and_skipping() {
    let matcher = RequestMatcher::new();

    // 1. Register a request ID and send
    let id = Id::Number(42);
    let rx = matcher.register(id.clone());
    assert_eq!(matcher.pending_count(), 1);

    // 2. Feed non-JSON line: should be logged and skipped (returns None)
    let non_json = "This is not JSON at all!\n";
    let handled = matcher.handle_line(non_json);
    assert_eq!(handled, None);
    assert_eq!(matcher.pending_count(), 1); // request still waiting

    // 3. Feed notification line: passed through
    let notif_line = r#"{"jsonrpc":"2.0","method":"log","params":{"level":"info","message":"hello"}}"#;
    let handled_notif = matcher.handle_line(notif_line).expect("notification handled");
    match handled_notif {
        HandledMessage::Notification(n) => {
            assert_eq!(n.method, "log");
            assert_eq!(n.params.unwrap()["message"], "hello");
        }
        _ => panic!("expected notification"),
    }
    assert_eq!(matcher.pending_count(), 1);

    // 4. Feed response matching request 42
    let resp_line = r#"{"jsonrpc":"2.0","id":42,"result":{"status":"ok"}}"#;
    let handled_resp = matcher.handle_line(resp_line).expect("response handled");
    assert_eq!(handled_resp, HandledMessage::Response(id));
    assert_eq!(matcher.pending_count(), 0);

    let result = rx.await.expect("receiver resolved").expect("ok result");
    assert_eq!(result["status"], "ok");
}

#[test]
fn test_embedded_echo_manifest() {
    let manifest = Manifest::parse(ECHO_MANIFEST_TOML).expect("embedded echo manifest parses");
    assert_eq!(manifest.api, 1);
    assert_eq!(manifest.plugin.id, "echo");
    assert_eq!(manifest.plugin.name, "Echo");
    assert_eq!(manifest.options.len(), 5);
}

fn echo_plugin_path() -> std::path::PathBuf {
    let find_binary = || -> Option<std::path::PathBuf> {
        // 1. CARGO_BIN_EXE
        if let Ok(path) = std::env::var("CARGO_BIN_EXE_encore-echo-plugin") {
            let p = std::path::PathBuf::from(path);
            if p.is_file() {
                return Some(p);
            }
        }

        let exe_name = if cfg!(windows) {
            "encore-echo-plugin.exe"
        } else {
            "encore-echo-plugin"
        };

        // 2. Next to current test executable or in parent of deps/
        if let Ok(mut path) = std::env::current_exe() {
            path.pop();
            let candidate = path.join(exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
            if path.file_name().and_then(|f| f.to_str()) == Some("deps") {
                path.pop();
                let candidate = path.join(exe_name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }

        // 3. Search target/debug walking up from CARGO_MANIFEST_DIR or current_dir
        let start_dir = std::env::var("CARGO_MANIFEST_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from(".")));

        let mut dir = start_dir;
        for _ in 0..6 {
            let candidate = dir.join("target").join("debug").join(exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
            if !dir.pop() {
                break;
            }
        }

        None
    };

    if let Some(path) = find_binary() {
        return path;
    }

    // Build encore-echo-plugin on demand if missing
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let start_dir = std::env::var("CARGO_MANIFEST_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from(".")));

    let mut workspace_manifest = None;
    let mut dir = start_dir;
    for _ in 0..6 {
        let manifest = dir.join("Cargo.toml");
        if manifest.is_file() && dir.join("plugins").join("echo").is_dir() {
            workspace_manifest = Some(manifest);
            break;
        }
        if !dir.pop() {
            break;
        }
    }

    let mut cmd = std::process::Command::new(cargo);
    cmd.args(["build", "-p", "encore-echo-plugin"]);
    if let Some(manifest) = workspace_manifest {
        cmd.arg("--manifest-path").arg(manifest);
    }
    let output = cmd.output();

    if let Some(path) = find_binary() {
        return path;
    }

    let stderr = output
        .map(|o| String::from_utf8_lossy(&o.stderr).to_string())
        .unwrap_or_else(|e| format!("failed to invoke cargo: {e}"));

    panic!("Could not find or build encore-echo-plugin binary. Cargo output:\n{stderr}");
}

fn echo_plugin_cmd() -> Command {
    Command::new(echo_plugin_path())
}

#[test]
fn test_encore_echo_plugin_execution() {
    // Test that encore-echo-plugin responds to initialize, echo, and exits 1 on crash
    let mut child = echo_plugin_cmd()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn encore-echo-plugin");

    let mut stdin = child.stdin.take().expect("child stdin");
    let stdout = child.stdout.take().expect("child stdout");
    let mut reader = std::io::BufReader::new(stdout);
    use std::io::BufRead;

    // 1. Send initialize
    let init_req = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"api":1,"options":{"password":"secret"}}}"#;
    writeln!(stdin, "{init_req}").expect("write initialize");

    let mut line = String::new();
    reader.read_line(&mut line).expect("read initialize response");
    let resp: serde_json::Value = serde_json::from_str(line.trim()).expect("parse init resp");
    assert_eq!(resp["id"], 1);
    assert_eq!(resp["result"]["api"], 1);

    // 2. Send echo
    let echo_req = r#"{"jsonrpc":"2.0","id":2,"method":"echo","params":{"msg":"hello"}}"#;
    writeln!(stdin, "{echo_req}").expect("write echo");

    line.clear();
    reader.read_line(&mut line).expect("read echo response");
    let resp: serde_json::Value = serde_json::from_str(line.trim()).expect("parse echo resp");
    assert_eq!(resp["id"], 2);
    assert_eq!(resp["result"]["msg"], "hello");

    // 3. Send options query
    let opts_req = r#"{"jsonrpc":"2.0","id":3,"method":"options"}"#;
    writeln!(stdin, "{opts_req}").expect("write options");

    line.clear();
    reader.read_line(&mut line).expect("read options response");
    let resp: serde_json::Value = serde_json::from_str(line.trim()).expect("parse options resp");
    assert_eq!(resp["id"], 3);
    assert_eq!(resp["result"]["password"], "secret");

    // 4. Send options/apply with wrong password -> error
    let apply_wrong = r#"{"jsonrpc":"2.0","id":4,"method":"options/apply","params":{"options":{"password":"wrong"}}}"#;
    writeln!(stdin, "{apply_wrong}").expect("write options/apply wrong");

    line.clear();
    reader.read_line(&mut line).expect("read options/apply error");
    let resp: serde_json::Value = serde_json::from_str(line.trim()).expect("parse apply resp");
    assert_eq!(resp["id"], 4);
    assert_eq!(resp["error"]["message"], "Wrong password");

    // 5. Send crash -> exits 1
    let crash_req = r#"{"jsonrpc":"2.0","id":5,"method":"crash"}"#;
    writeln!(stdin, "{crash_req}").expect("write crash");

    let status = child.wait().expect("wait for child exit");
    assert_eq!(status.code(), Some(1), "crash must exit with code 1");
}
