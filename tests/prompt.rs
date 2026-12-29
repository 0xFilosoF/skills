//! Exercise the handoff the next agent will actually receive, without a model or network.
use {
    std::{fs, path::Path, process::Command},
    tempfile::tempdir,
};

fn ryvz(root: &Path, args: &[&str], success: bool) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_ryvz"))
        .current_dir(root)
        .env("XDG_CONFIG_HOME", root.parent().unwrap().join("config"))
        .env("PATH", root.join("no-tools"))
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.success(), success, "{args:?}: {output:?}");
    if !success {
        assert!(output.stdout.is_empty(), "partial prompt for {args:?}");
    }
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn a_direct_skill_is_discoverable_without_a_role_or_openctx() -> std::io::Result<()> {
    let lab = tempdir()?;
    let root = lab.path().join("project");
    fs::create_dir(&root)?;
    ryvz(&root, &["init", "--minimal", "--skills", "pricing"], true);
    let doc = root.join("Pricing brief.md");
    fs::write(&doc, "Private pricing notes")?;
    let lock = fs::read(root.join("ryvz.lock"))?;
    let index = ryvz(&root, &["index"], true);
    assert!(index.contains("pricing") && !index.contains("interview-script"));
    let task = "    Проверь, как изменятся лимиты.";
    let prompt = ryvz(
        &root,
        &["prompt", "--doc", "Pricing brief.md", "--task", task],
        true,
    );
    assert!(prompt.contains(task) && prompt.contains("pricing"));
    assert!(prompt.contains("Pricing brief.md") && !prompt.contains("Private pricing notes"));
    assert!(!prompt.contains("openctx"));
    ryvz(&root, &["prompt", "--task", "  "], false);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&doc, root.join("alias.md"))?;
        ryvz(
            &root,
            &["prompt", "--task", task, "--doc", "alias.md"],
            false,
        );
    }
    for flags in [
        ["--doc", "../other.md"],
        ["--doc", "missing.md"],
        ["--path", "../private.md"],
        ["--skills", "code-review"],
        ["--role", "product"],
    ] {
        ryvz(
            &root,
            &["prompt", "--task", task, flags[0], flags[1]],
            false,
        );
    }
    ryvz(
        &root,
        &[
            "prompt",
            "--task",
            task,
            "--path",
            "a.rs",
            "--expect-policy",
            "a",
        ],
        false,
    );
    assert_eq!(fs::read(root.join("ryvz.lock"))?, lock);
    assert_eq!(fs::read_to_string(doc)?, "Private pricing notes");
    assert_eq!(fs::read_dir(root.join(".agents/skills"))?.count(), 1);
    // Simulate a teammate using another build of the same version.
    let lock = String::from_utf8(lock).unwrap();
    let doc = lock.parse::<toml::Table>().unwrap();
    let checksum = doc["items"]["pricing"]["source_checksum"].as_str().unwrap();
    let stale = lock.replace(checksum, &format!("sha256:{}", "0".repeat(64)));
    fs::write(root.join("ryvz.lock"), &stale)?;
    ryvz(
        &root,
        &["prompt", "--task", task, "--skills", "pricing"],
        false,
    );
    assert!(ryvz(&root, &["preview"], true).contains("Update pricing (on demand)"));
    assert_eq!(fs::read_to_string(root.join("ryvz.lock"))?, stale);
    ryvz(&root, &["lock"], true);
    assert_eq!(fs::read_to_string(root.join("ryvz.lock"))?, lock);
    Ok(())
}

#[test]
fn focused_handoff_respects_role_dependencies_privacy_and_drift() -> std::io::Result<()> {
    let lab = tempdir()?;
    let root = lab.path().join("project");
    fs::create_dir(&root)?;
    ryvz(
        &root,
        &["init", "--roles", "engineering", "--bundles", "publishing"],
        true,
    );
    ryvz(
        &root,
        &[
            "role",
            "add",
            "private",
            "--description",
            "Private notes",
            "--skills",
            "grill-me",
        ],
        true,
    );
    let task = ["prompt", "--task", "Challenge our pricing decision"];
    let auto = ryvz(&root, &task, true);
    assert!(auto.contains("engineering") && auto.contains("publishing"));
    assert!(!auto.contains("Private notes"));
    let focused = |role, skill, ok| {
        ryvz(
            &root,
            &[task[0], task[1], task[2], "--role", role, "--skills", skill],
            ok,
        )
    };
    let prompt = focused("engineering", "grill-me", true);
    assert_eq!(prompt.matches("ryvz read grilling").count(), 1);
    assert!(prompt.contains("ryvz read grill-me") && !prompt.contains("code-review"));
    assert!(focused("private", "grill-me", true).contains("Private notes"));
    focused("engineering", "copywriting", false);
    let bundle = ryvz(
        &root,
        &[
            "prompt",
            "--task",
            task[2],
            "--role",
            "engineering",
            "--bundles",
            "review",
            "--skills",
            "grill-me",
        ],
        true,
    );
    for id in ["code-review", "grill-me", "grilling"] {
        assert_eq!(bundle.matches(&format!("ryvz read {id}`")).count(), 1);
    }
    ryvz(
        &root,
        &[
            "prompt",
            "--task",
            task[2],
            "--role",
            "engineering",
            "--bundles",
            "publishing",
        ],
        false,
    );
    ryvz(
        &root,
        &["prompt", "--task", task[2], "--bundles", "missing"],
        false,
    );
    fs::write(root.join(".agents/skills/grilling/SKILL.md"), "edited")?;
    focused("engineering", "grill-me", false);
    Ok(())
}
