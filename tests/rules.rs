//! Exercise the locked policy using only disposable projects and synthetic canaries.

use {
    serde_json::Value,
    std::{
        fs,
        io::Write,
        path::Path,
        process::{Command, Stdio},
    },
    tempfile::{TempDir, tempdir},
};

fn command(root: &Path, args: &[&str], input: &str, success: bool) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ryvz"))
        .current_dir(root)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert_eq!(result.status.success(), success, "{args:?}: {result:?}");
    if !success {
        assert!(result.stdout.is_empty(), "{args:?}");
    }
    let text = if success {
        result.stdout
    } else {
        result.stderr
    };
    String::from_utf8(text).unwrap()
}

fn run(root: &Path, args: &[&str]) -> String {
    command(root, args, "", true)
}
fn error(root: &Path, args: &[&str]) -> String {
    command(root, args, "", false)
}

fn project() -> TempDir {
    let dir = tempdir().unwrap();
    run(dir.path(), &["init", "--minimal", "--roles", "engineering"]);
    dir
}

const POLICY: &str = r#"
[rules]
version = 1
default = "deny"

[[rules.entries]]
id = "all-read"
effect = "allow"
targets = ["**"]
actions = ["fs.read"]

[[rules.entries]]
id = "patch"
effect = "allow"
actions = ["fs.write"]
targets = ["src/chart/**"]
roles = ["engineering"]
tasks = ["code"]

[[rules.entries]]
id = "generated"
effect = "deny"
actions = ["fs.write", "fs.delete"]
targets = ["src/chart/generated/**"]

[[rules.entries]]
id = "fixture"
effect = "ask"
actions = ["tool.call"]
targets = ["fixtures.request-update"]
tasks = ["code"]

[[rules.entries]]
id = "allow-tool"
effect = "allow"
actions = ["tool.call"]
targets = ["fixtures.request-update"]
"#;

fn manifest(root: &Path) -> String {
    fs::read_to_string(root.join("ryvz.toml")).unwrap()
}

#[test]
fn schema_three_is_explicit_locked_and_order_independent() {
    let dir = project();
    let root = dir.path();
    let raw = manifest(root);
    let agent = raw.replace(
        "[roles.engineering]",
        "[roles.engineering]\nagent = \"team\"",
    );
    let file = root.join("ryvz.toml");
    for invalid in [agent.clone(), format!("{raw}{POLICY}")] {
        fs::write(&file, invalid).unwrap();
        assert!(error(root, &["lock"]).contains("schema 3"));
    }
    let updated = agent.replace("schema = 2", "schema = 3");
    let policy = format!("{updated}{POLICY}");
    fs::write(&file, &policy).unwrap();
    assert!(error(root, &["rules", "check"]).contains("disagree"));
    run(root, &["lock"]);
    let locked = run(root, &["rules", "check"]);
    let check = |action, target, task| -> Value {
        serde_json::from_str(&run(
            root,
            &[
                "rules",
                "explain",
                action,
                target,
                "--role",
                "engineering",
                "--task",
                task,
            ],
        ))
        .unwrap()
    };
    for name in [
        ".env",
        ".ENv.example",
        "x/.Env.pRoD",
        "x/prod.env",
        "x/prod.env.md",
        "node/.envrc",
        "x/.env/sub",
    ] {
        let expected = check("fs.read", name, "code");
        assert_eq!(expected["effect"], "deny");
        assert_eq!(expected["rule"], "builtin.dotenv");
    }
    for name in [
        ".Git/config",
        "x/.aws/id",
        "x/.ssh/id",
        "a/.git-credentials",
        "a/b/PASS.P12",
        "x/secrets/key",
        "x/.ryvz/state",
        "x/.openctx/data",
        "x/id_ed25519",
        "x/control.sock",
    ] {
        assert_eq!(check("fs.read", name, "code")["effect"], "deny", "{name}");
    }
    assert_eq!(
        check("fs.read", "config/env.example.toml", "code")["effect"],
        "allow"
    );
    assert_eq!(
        check("fs.write", "src/chart/accept.mjs", "code")["effect"],
        "allow"
    );
    assert_eq!(
        check("fs.write", "src/chart/accept.mjs", "qa")["effect"],
        "deny"
    );
    assert_eq!(
        check("fs.write", "src/chart/generated/f", "code")["rule"],
        "generated"
    );
    assert_eq!(
        check("tool.call", "fixtures.request-update", "code")["effect"],
        "ask"
    );
    assert_eq!(check("exec.run", "unregistered", "code")["effect"], "deny");
    let mut entries = POLICY.split("[[rules.entries]]").collect::<Vec<_>>();
    entries[1..].reverse();
    let reordered = entries.join("[[rules.entries]]");
    fs::write(&file, format!("{updated}{reordered}")).unwrap();
    assert_eq!(run(root, &["rules", "check"]), locked);
    for invalid in [
        policy.replace("agent = \"team\"", "agent = \"/usr/bin/program\""),
        policy.replace("default = \"deny\"", "default = \"allow\""),
        policy.replace("all-read", "generated"),
        policy.replace("fs.write", "fs.send"),
        policy.replace("tasks = [\"code\"]", "tasks = []"),
        policy.replace("src/chart/**", "src/../file"),
        policy.replace("src/chart/**", "/tmp/**"),
        policy.replace("src/chart/**", "src%2fother"),
        policy.replace("fixtures.request-update", "run command"),
        policy.replace("tasks =", "unrecognized ="),
    ] {
        fs::write(&file, invalid).unwrap();
        error(root, &["lock"]);
    }
}

const PLAN: &str = r#"version = 1
goal = "Read the approved instruction."
[tasks.code]
instruction = "Prepare a text change."
role = "engineering"
skills = ["grilling"]
"#;

#[test]
fn builtins_stop_protected_inputs_before_access_and_redact_rejected_outputs() {
    let dir = project();
    let root = dir.path();
    let canary = "ryvz-secret-canary-1234567890abcdef";
    let args = ["flow", "start", "demo", "--plan", "plan.toml"];
    let file = root.join("plan.toml");
    for field in ["docs", "watch", "paths"] {
        fs::write(&file, format!("{PLAN}{field} = ['.ENV.md']")).unwrap();
        let hidden = error(root, &args);
        assert!(hidden.contains("builtin.dotenv"), "{hidden}");
        fs::write(root.join(".ENV.md"), canary).unwrap();
        assert_eq!(error(root, &args), hidden);
        fs::remove_file(root.join(".ENV.md")).unwrap();
    }
    assert!(
        error(
            root,
            &[
                "prompt",
                "--task",
                "inspect",
                "--doc",
                "nested/.env.example.md"
            ]
        )
        .contains("builtin.dotenv")
    );
    assert!(error(root, &["flow", "validate", "--plan", ".env.toml"]).contains("builtin.dotenv"));
    assert!(error(root, &["read", "ryvz", "notes/.Env.md"]).contains("builtin.dotenv"));
    fs::write(
        &file,
        format!("{PLAN}artifacts = {{text='path/production.env'}}"),
    )
    .unwrap();
    assert!(error(root, &args).contains("builtin.dotenv"));
    assert!(!root.join(".ryvz").exists());
    #[cfg(unix)]
    {
        fs::write(root.join(".env"), canary).unwrap();
        fs::hard_link(root.join(".env"), root.join("alias.md")).unwrap();
        std::os::unix::fs::symlink(".env", root.join("alias2.md")).unwrap();
        for path in ["alias.md", "alias2.md"] {
            fs::write(&file, format!("{PLAN}docs = ['{path}']")).unwrap();
            assert!(error(root, &args).contains("link refused"));
        }
    }
    fs::write(&file, PLAN).unwrap();
    run(root, &args);
    let ticket: Value =
        serde_json::from_str(&run(root, &["flow", "read", "demo", "code"])).unwrap();
    let receipt = ticket["receipt"].as_str().unwrap();
    let args = ["flow", "submit", "demo", "code", "--receipt", receipt];
    let input = format!(r#"{{"value":"{canary}"}}"#);
    for value in [input.clone(), input.replace("ryvz", r"\u0072yvz")] {
        let message = command(root, &args, &value, false);
        assert!(message.contains("sensitive_output") && !message.contains(canary));
    }
    command(root, &args, r#"{"value":"ok"}"#, true);
    command(root, &args, &input, false);
    assert!(
        !fs::read_to_string(root.join(".ryvz/flows/flow-demo/state.json"))
            .unwrap()
            .contains(canary)
    );
}

#[test]
fn rules_apply_to_manual_material_and_reopen_accepted_work() {
    let dir = project();
    let root = dir.path();
    let app = manifest(root).replace("schema = 2", "schema = 3");
    let config = format!("{app}{POLICY}");
    fs::write(root.join("ryvz.toml"), &config).unwrap();
    run(root, &["lock"]);
    fs::write(root.join("note.md"), "approved").unwrap();
    fs::write(
        root.join("plan.toml"),
        format!("{PLAN}docs = ['note.md']\nartifacts = {{ text='src/chart/main.js' }}"),
    )
    .unwrap();
    run(root, &["flow", "start", "demo", "--plan", "plan.toml"]);
    let packet: Value =
        serde_json::from_str(&run(root, &["flow", "read", "demo", "code"])).unwrap();
    command(
        root,
        &[
            "flow",
            "submit",
            "demo",
            "code",
            "--receipt",
            packet["receipt"].as_str().unwrap(),
        ],
        r#"{"value":{"text":"ok"}}"#,
        true,
    );
    run(root, &["flow", "check", "demo"]);
    fs::write(
        root.join("ryvz.toml"),
        config.replace("allow-tool", "optional-tool"),
    )
    .unwrap();
    run(root, &["lock"]);
    assert!(error(root, &["flow", "check", "demo"]).contains("incomplete"));
    fs::write(
        root.join("ryvz.toml"),
        config.replace("effect = \"allow\"", "effect = \"ask\""),
    )
    .unwrap();
    run(root, &["lock"]);
    assert!(error(root, &["flow", "read", "demo", "code"]).contains("approval_required"));
    assert!(
        error(root, &["prompt", "--task", "inspect", "--doc", "note.md"])
            .contains("approval_required")
    );
}
