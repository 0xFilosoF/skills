//! Multi-process tests using the installed CLI contract and a private project per test.

use {
    serde_json::{Value, json},
    std::{
        fs,
        io::Write,
        path::Path,
        process::{Command, Output, Stdio},
        sync::Barrier,
        thread,
    },
    tempfile::{TempDir, tempdir},
};

const PLAN: &str = r#"
version = 1
goal = "Ship the Team quota"
[inputs]
quota = 50
[tasks.code]
instruction = "Implement it"
role = "engineering"
skills = ["grill-me"]
docs = ["terms.md"]
watch = ["service.js"]
needs = ["quota"]
[tasks.copy]
instruction = "Describe it"
role = "marketing"
skills = ["writing-clearly-and-concisely"]
[tasks.review]
instruction = "Check it"
role = "engineering"
bundles = ["review"]
needs = ["code", "copy"]
"#;

fn invoke(root: &Path, args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ryvz"))
        .current_dir(root)
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("RYVZ_FLOW", "demo")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn call(root: &Path, args: &[&str], input: Value) -> Value {
    let output = invoke(root, args, input.to_string().as_bytes());
    assert!(output.status.success(), "{args:?} {output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

fn fail(root: &Path, args: &[&str]) {
    let out = invoke(root, args, &[]);
    assert!(
        !out.status.success() && out.stdout.is_empty(),
        "{args:?} {out:?}"
    );
}

fn project() -> TempDir {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let output = invoke(
        root,
        &[
            "init",
            "--roles",
            "engineering,marketing",
            "--bundles",
            "publishing",
        ],
        &[],
    );
    assert!(output.status.success(), "{output:?}");
    fs::write(root.join("terms.md"), "Private approved rules").unwrap();
    fs::write(root.join("service.js"), "v1").unwrap();
    fs::write(root.join("plan.toml"), PLAN).unwrap();
    dir
}

const START: &[&str] = &["flow", "start", "demo", "--plan", "plan.toml"];
const STATUS: &[&str] = &["flow", "status", "demo"];
const CHECK: &[&str] = &["flow", "check", "demo"];

fn read(root: &Path, key: &str) -> Value {
    call(root, &["flow", "read", "demo", key], Value::Null)
}

fn post(root: &Path, task: &str, reply: Value) -> Value {
    let packet = read(root, task);
    call(
        root,
        &[
            "flow",
            "submit",
            "demo",
            task,
            "--receipt",
            packet["receipt"].as_str().unwrap(),
        ],
        reply,
    )
}

#[test]
fn simultaneous_writers_cannot_clobber_the_winner_or_leak_a_draft() {
    let dir = project();
    let root = dir.path();
    let status = call(root, START, Value::Null);
    assert_eq!(status["ready"], json!(["code", "copy"]));
    assert!(!status.to_string().contains("Private"));
    let barrier = Barrier::new(8);
    let writes = thread::scope(|scope| {
        let writers: Vec<_> = (0..8)
            .map(|id| {
                scope.spawn({
                    let sync = &barrier;
                    move || {
                        let packet = read(root, "code");
                        sync.wait();
                        let args = [
                            "flow",
                            "submit",
                            "demo",
                            "code",
                            "--receipt",
                            packet["receipt"].as_str().unwrap(),
                        ];
                        let out = invoke(root, &args, json!({"value":id}).to_string().as_bytes());
                        let result: Value = serde_json::from_slice(&out.stdout).unwrap();
                        assert_eq!(out.status.success(), result["status"] == "published");
                        (id, result)
                    }
                })
            })
            .collect();
        writers
            .into_iter()
            .map(|w| w.join().unwrap())
            .collect::<Vec<_>>()
    });
    let won: Vec<_> = writes
        .iter()
        .filter(|(_, r)| r["status"] == "published")
        .collect();
    assert_eq!(won.len(), 1);
    assert_eq!(
        writes
            .iter()
            .filter(|(_, r)| r["status"] == "stale")
            .count(),
        7
    );
    let current = call(root, &["flow", "get", "demo", "code"], Value::Null);
    let draft = call(
        root,
        &["flow", "get", "demo", "code", "--draft"],
        Value::Null,
    );
    assert_eq!(current["value"], won[0].0);
    assert_ne!(draft["reply"]["value"], current["value"]);
    post(root, "copy", json!({"value":"ready"}));
    assert_eq!(read(root, "review")["inputs"]["code"], current);
}

#[test]
fn revisions_are_scoped_and_approval_is_bound_to_the_reviewed_snapshot() {
    let dir = project();
    let root = dir.path();
    call(root, START, Value::Null);
    fail(root, START);
    fail(root, CHECK);
    fail(root, &["flow", "read", "demo", "review"]);
    let old = read(root, "code");
    assert!(old["skills"]["grilling"]["text"].is_string());
    assert_eq!(old["skills"].as_object().unwrap().len(), 2);
    assert_eq!(old["documents"]["terms.md"], "Private approved rules");
    let copy = read(root, "copy");
    assert_eq!(copy["inputs"], json!({}));
    assert!(!copy.to_string().contains("Private"));
    let args = ["flow", "set", "demo", "quota", "--revision", "1"];
    assert_eq!(call(root, &args, json!(50))["revision"], 1);
    assert_eq!(call(root, &args, json!(70))["revision"], 2);
    assert!(!invoke(root, &args, b"99").status.success());
    // Reverting the amount still creates a new revision.
    call(
        root,
        &["flow", "set", "demo", "quota", "--revision", "2"],
        json!(50),
    );
    let token = old["receipt"].as_str().unwrap();
    let old_reply = invoke(
        root,
        &["flow", "submit", "demo", "code", "--receipt", token],
        br#"{"value":"old"}"#,
    );
    assert!(!old_reply.status.success());
    let wrong = invoke(
        root,
        &["flow", "submit", "demo", "copy", "--receipt", token],
        br#"{"value":"wrong"}"#,
    );
    assert!(!wrong.status.success() && wrong.stdout.is_empty());
    assert_eq!(copy["receipt"], read(root, "copy")["receipt"]);
    let code = post(root, "code", json!({"value":"candidate"}));
    let kept = post(root, "copy", json!({"value":"announcement"}));
    let review = read(root, "review");
    assert_eq!(review["bundles"], json!(["review"]));
    assert!(review["skills"]["code-review"]["text"].is_string());
    let bad = invoke(
        root,
        &[
            "flow",
            "submit",
            "demo",
            "review",
            "--receipt",
            review["receipt"].as_str().unwrap(),
        ],
        br#"{"return":{"code":"repair","quota":"change it"}}"#,
    );
    assert!(!bad.status.success());
    assert_eq!(review["receipt"], read(root, "review")["receipt"]);
    let rejected = post(root, "review", json!({"return":{"code":"missed cutoff"}}));
    assert_eq!(rejected["owners"], json!(["code"]));
    fail(root, &["flow", "get", "demo", "code"]);
    let repair = read(root, "code");
    assert_eq!(repair["previous"], "candidate");
    assert_eq!(repair["feedback"]["message"], "missed cutoff");
    let fixed = post(root, "code", json!({"value":"fixed"}));
    assert_ne!(code["revision"], fixed["revision"]);
    post(root, "review", json!({"value":"pass"}));
    let snapshot = call(root, CHECK, Value::Null);
    let expected = snapshot["snapshot"].as_str().unwrap();
    let get = ["flow", "get", "demo", "code", "--expect", expected];
    assert_eq!(call(root, &get, Value::Null)["value"], "fixed");
    for (path, reason) in [
        ("terms.md", "doc:terms.md"),
        ("service.js", "file:service.js"),
    ] {
        fs::write(root.join(path), "v2").unwrap();
        fail(root, CHECK);
        fail(root, &get);
        fail(root, &["flow", "get", "demo", "review"]);
        let status = call(root, STATUS, Value::Null);
        assert_eq!(status["ready"], json!(["code"]));
        assert_eq!(status["done"]["copy"], kept["revision"]);
        assert_eq!(status["waiting"]["review"], json!(["code"]));
        assert_eq!(status["reopened"]["code"], json!([reason]));
        post(root, "code", json!({"value":"fixed"}));
        post(root, "review", json!({"value":"pass"}));
        call(root, CHECK, Value::Null);
        fail(root, &["flow", "check", "demo", "--expect", expected]);
        fail(root, &get);
    }
    fs::write(root.join(".agents/skills/grilling/SKILL.md"), "edited").unwrap();
    fail(root, CHECK);
    fail(root, &["flow", "get", "demo", "code"]);
}

#[test]
fn reject_invalid_plans_and_keep_state_private_and_bound_to_one_checkout() {
    let dir = project();
    let root = dir.path();
    for invalid in [
        PLAN.replace("goal =", "command = 'tool'\ngoal ="),
        PLAN.replace("[\"quota\"]", "[\"review\"]"),
        PLAN.replace("[\"quota\"]", "[\"unknown\"]"),
        PLAN.replace("grill-me", "user:local"),
        PLAN.replace("terms.md", "../terms.md"),
        PLAN.replace("bundles = [\"review\"]", "bundles = [\"publishing\"]"),
        PLAN.replace("watch =", "expect_policy = [\"must-match\"]\nwatch ="),
    ] {
        fs::write(root.join("plan.toml"), invalid).unwrap();
        fail(root, START);
        assert!(!root.join(".ryvz/flows/flow-demo/state.json").exists());
    }
    fs::write(root.join("plan.toml"), PLAN).unwrap();
    call(root, START, Value::Null);
    let peer = project();
    call(peer.path(), START, Value::Null);
    let read_from_peer = call(
        peer.path(),
        &[
            "flow",
            "--root",
            root.to_str().unwrap(),
            "read",
            "demo",
            "code",
        ],
        Value::Null,
    );
    assert_eq!(read_from_peer["receipt"], read(root, "code")["receipt"]);
    assert_ne!(
        read_from_peer["receipt"],
        read(peer.path(), "code")["receipt"]
    );
    let state = ".ryvz/flows/flow-demo/state.json";
    fs::copy(root.join(state), peer.path().join(state)).unwrap();
    fail(peer.path(), STATUS);
    let hook = call(
        root,
        &["hook", "codex"],
        json!({"hook_event_name":"UserPromptSubmit","prompt":"secret input"}),
    );
    assert!(hook.to_string().contains("flow status demo"));
    assert!(!hook.to_string().contains("Private") && !hook.to_string().contains("secret input"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, symlink};
        assert_eq!(
            fs::metadata(root.join(state)).unwrap().permissions().mode() & 0o077,
            0
        );
        fs::rename(root.join(state), root.join("other")).unwrap();
        symlink(root.join("other"), root.join(state)).unwrap();
        fail(root, STATUS);
    }
}
