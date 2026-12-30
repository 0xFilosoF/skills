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
    if !input.is_empty() {
        child.stdin.take().unwrap().write_all(input).unwrap();
    }
    child.wait_with_output().unwrap()
}

fn call(root: &Path, args: &[&str], input: Value) -> Value {
    let data = if input.is_null() {
        String::new()
    } else {
        input.to_string()
    };
    let output = invoke(root, args, data.as_bytes());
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
    let readers = (0..8)
        .map(|id| (id, read(root, "code")))
        .collect::<Vec<_>>();
    let writes = thread::scope(|scope| {
        let writers: Vec<_> = readers
            .into_iter()
            .map(|(id, packet)| {
                scope.spawn({
                    let sync = &barrier;
                    move || {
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
        format!("{PLAN}\nartifacts = {{a = 'out', b = 'OUT/file'}}"),
        format!("{PLAN}\nartifacts = {{a = 'OUT', b = 'out'}}"),
        format!("{PLAN}\nartifacts = {{a = '../out'}}"),
        format!("{PLAN}\nartifacts = {{a = '.ryvz/flows/state.json'}}"),
        format!("{PLAN}\nartifacts = {{a = '.git/config'}}"),
    ] {
        fs::write(root.join("plan.toml"), invalid).unwrap();
        fail(root, START);
        assert!(!root.join(".ryvz").exists());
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

#[test]
fn json_roundtrips_exactly_and_an_oversized_envelope_never_breaks_the_flow() {
    let dir = project();
    let root = dir.path();
    call(root, START, Value::Null);
    let set = ["flow", "set", "demo", "quota", "--revision", "1"];
    let inner = format!("{}1{}", "[".repeat(125), "]".repeat(125));
    let failure = invoke(root, &set, inner.as_bytes());
    assert!(!failure.status.success(), "{failure:?}");
    assert_eq!(call(root, STATUS, Value::Null)["inputs"]["quota"], 1);

    let input = br#"{"rate":7.051328073381819e-10,"large":12345678901234567890123}"#;
    assert!(invoke(root, &set, input).status.success());
    let old = read(root, "code");
    let submit = [
        "flow",
        "submit",
        "demo",
        "code",
        "--receipt",
        old["receipt"].as_str().unwrap(),
    ];
    assert!(
        !invoke(root, &submit, format!(r#"{{"value":{inner}}}"#).as_bytes())
            .status
            .success()
    );
    assert_eq!(read(root, "code"), old);
    let published = invoke(root, &submit, br#"{"value":7.051328073381819e-10}"#);
    assert!(published.status.success());
    post(root, "copy", json!({"value":true}));
    post(root, "review", json!({"value":true}));
    let approved = call(root, CHECK, Value::Null);
    assert!(!invoke(root, &submit, br#"{"value":12}"#).status.success());
    let current = call(root, &["flow", "get", "demo", "quota"], Value::Null);
    assert_eq!(current["revision"], 2);
    assert_eq!(
        current["value"]["rate"].to_string(),
        "7.051328073381819e-10"
    );
    assert_eq!(
        current["value"]["large"].to_string(),
        "12345678901234567890123"
    );
    let code = call(root, &["flow", "get", "demo", "code"], Value::Null);
    assert_eq!(code["value"].to_string(), "7.051328073381819e-10");
    assert_eq!(call(root, CHECK, Value::Null), approved);
    let verify = [
        "flow",
        "verify",
        "--expect",
        approved["snapshot"].as_str().unwrap(),
    ];
    assert!(
        !invoke(root, &verify, approved.to_string().as_bytes())
            .status
            .success()
    );
}

#[test]
fn changed_rules_do_not_expose_a_returned_candidate_or_outdated_feedback() {
    let dir = project();
    let root = dir.path();
    call(root, START, Value::Null);
    post(root, "code", json!({"value":"former contract"}));
    post(root, "copy", json!({"value":"copy"}));
    post(root, "review", json!({"return":{"code":"old guidance"}}));
    assert_eq!(read(root, "code")["previous"], "former contract");
    call(
        root,
        &["flow", "set", "demo", "quota", "--revision", "1"],
        json!(70),
    );
    let packet = read(root, "code");
    assert!(packet.get("feedback").is_none() && packet.get("previous").is_none());
    assert_eq!(packet["inputs"]["quota"]["value"], 70);
    fs::create_dir(root.join(".ryvz-applying")).unwrap();
    fail(root, STATUS);
    fs::remove_dir(root.join(".ryvz-applying")).unwrap();
    assert_eq!(read(root, "code"), packet);
}

#[test]
fn ambiguous_decisions_cannot_pass_review_or_replace_current_inputs() {
    let dir = project();
    let root = dir.path();
    for invalid in [
        "120.00",
        "9007199254740993.0",
        "inf",
        "nan",
        "[{x = -inf}]",
        "2027-01-01",
    ] {
        fs::write(
            root.join("plan.toml"),
            PLAN.replace("quota = 50", &format!("quota = {invalid}")),
        )
        .unwrap();
        fail(root, START);
    }
    fs::write(
        root.join("plan.toml"),
        format!("{PLAN}\naccept = {{ price = 9007199254740993.0 }}"),
    )
    .unwrap();
    fail(root, START);
    let valid = format!("{PLAN}\naccept = {{ approved = true, cents = 12000, price = '120.00' }}");
    fs::write(root.join("plan.toml"), valid).unwrap();
    call(root, START, Value::Null);
    let set = ["flow", "set", "demo", "quota", "--revision", "1"];
    for invalid in [
        r#"{"a":[{"id":42,"\u0069d":13}]}"#,
        r#"{"$serde_json::private::Number":"13"}"#,
    ] {
        assert!(!invoke(root, &set, invalid.as_bytes()).status.success());
    }
    assert_eq!(call(root, STATUS, Value::Null)["inputs"]["quota"], 1);
    post(root, "code", json!({"value":true}));
    post(root, "copy", json!({"value":true}));
    let ticket = read(root, "review");
    let submit = [
        "flow",
        "submit",
        "demo",
        "review",
        "--receipt",
        ticket["receipt"].as_str().unwrap(),
    ];
    for invalid in [
        r#"{"value":{"approved":false,"approved":true,"cents":12000,"price":"120.00"}}"#,
        r#"{"value":{"approved":false,"\u0061pproved":true,"cents":12000,"price":"120.00"}}"#,
        r#"{"value":{"approved":true,"cents":12000,"price":120.00}}"#,
        r#"{"return":{"code":"initial reason","code":"changed reason"}}"#,
        r#"{"value":{"approved":true,"cents":12001,"price":"120.00"}}"#,
    ] {
        let rejected = invoke(root, &submit, invalid.as_bytes());
        assert!(
            !rejected.status.success() && rejected.stdout.is_empty(),
            "{rejected:?}"
        );
        fail(root, CHECK);
        assert_eq!(ticket, read(root, "review"));
    }
    post(
        root,
        "review",
        json!({"value":{"approved":true,"cents":12000,"price":"120.00"}}),
    );
    call(root, CHECK, Value::Null);
}

const CHECKED: &str = include_str!("../examples/flow/checked/faq.toml");

#[test]
fn validate_resolves_the_same_locked_graph_without_creating_state() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let init = invoke(
        root,
        &[
            "init",
            "--minimal",
            "--roles",
            "product,marketing,engineering",
        ],
        b"",
    );
    assert!(init.status.success(), "{init:?}");
    let validate = ["flow", "validate", "--plan", "plan.toml"];
    fs::write(root.join("plan.toml"), CHECKED).unwrap();
    fail(root, &validate);
    fs::create_dir(root.join("qa")).unwrap();
    fs::write(root.join("qa/refunds.mjs"), "test").unwrap();
    let result = call(root, &validate, Value::Null);
    assert_eq!(
        result["graph"]["review"]["skills"],
        json!(["code-review", "grilling"])
    );
    assert_eq!(
        result["graph"]["refunds"]["cases"]["staff-window"],
        "policy"
    );
    assert_eq!(result["owners"]["help/refunds.md"], "faq");
    assert_eq!(result["uncovered"], json!([]));
    assert!(!result.to_string().contains("Lyric Theatre"));
    let legacy = include_str!("../examples/flow/faq.toml");
    fs::write(root.join("plan.toml"), legacy).unwrap();
    let result = call(root, &validate, Value::Null);
    assert_eq!(
        result["uncovered"],
        json!(["box-office.txt", "help/refunds.md"])
    );
    for invalid in [
        CHECKED.replace("version = 2", "version = 1"),
        CHECKED.replace("max_repairs = 2", "max_repairs = 11"),
        CHECKED.replace("final = \"review\"", ""),
        CHECKED.replace("approved = true", "approved = false"),
        CHECKED.replace(
            "approved = true",
            "approved = false, checks = 2, tagged = true",
        ),
        CHECKED.replace("approved = true", "approved = 'false'"),
        CHECKED.replace("approved = true", "checks = 2"),
        CHECKED.replace("accept = { approved = true }", ""),
        CHECKED.replace("watch = [\"qa/refunds.mjs\"]", "watch = []"),
        CHECKED.replace("[checks.refunds]", "[checks.faq]"),
        CHECKED.replace("help/refunds.md", "qa/refunds.mjs"),
        CHECKED.replace("days = 14", "refunds = 14"),
        CHECKED.replace("customer-window", "staff-window"),
        CHECKED.replace("customer-window = \"faq\"", "customer-window = \"days\""),
        CHECKED.replace(", staff-window = \"policy\"", ""),
        CHECKED.replace("\"days\", \"faq\", \"policy\"]", "\"days\", \"faq\"]"),
        CHECKED.replace(", \"refunds\"]", "]"),
        CHECKED.replace(", \"policy\", \"refunds\"]", ", \"refunds\"]"),
        CHECKED.replace("[\"brief\", \"days\"]", "[\"refunds\"]"),
        CHECKED.replace("role = \"product\"", "role = \"engineering\""),
        format!("{CHECKED}\nartifacts = {{text='accepted.md'}}"),
        format!("{CHECKED}\n[tasks.extra]\nrole='marketing'\ninstruction='orphan'"),
        format!(
            "{CHECKED}\n{}",
            (0..61)
                .map(|id| format!("[tasks.t{id}]\nrole='marketing'\ninstruction='extra'\n"))
                .collect::<String>()
        ),
    ] {
        assert_ne!(CHECKED, invalid);
        fs::write(root.join("plan.toml"), invalid).unwrap();
        fail(root, &validate);
        fail(root, START);
        assert!(!root.join(".ryvz").exists());
    }
}
