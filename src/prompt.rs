//! Compose a same-project handoff. The host chooses by intent. No model or transcript access.

use {
    crate::{
        cli::{Prompt, join_ids, role_summary, write_stdout},
        config::Names,
        context,
        rules::{Action, files},
        runtime, source,
        workspace::Workspace,
    },
    anyhow::{Context, Result, ensure},
    std::{
        fmt::Write,
        io::{self, Read},
        path::PathBuf,
    },
};

fn task(text: Option<String>) -> Result<String> {
    const LIMIT: usize = 64 * 1024;
    let text = if let Some(text) = text {
        text
    } else {
        let mut buf = String::new();
        io::stdin()
            .take(LIMIT as u64 + 1)
            .read_to_string(&mut buf)?;
        buf
    };
    ensure!(
        !text.trim().is_empty() && text.len() <= LIMIT,
        "supply a non-empty task up to 64 KiB"
    );
    Ok(text)
}

// Reference existing Markdown in place. Never follow a link out of the project.
pub(crate) fn project_file(name: &str) -> Result<PathBuf> {
    files::require_safe(name)?;
    let mut path = PathBuf::new();
    for segment in name.split('/') {
        ensure!(source::segment(segment), "invalid document path");
        path.push(segment);
        ensure!(source::exists(&path)?, "missing project document {name}");
    }
    files::single_link(&path.symlink_metadata()?)?;
    Ok(path)
}

pub(crate) fn select(
    workspace: &Workspace,
    role: Option<&str>,
    bundles: &Names,
    mut skills: Names,
) -> Result<Names> {
    let definitions = workspace.definitions();
    for id in bundles {
        skills.extend(definitions.bundle(id)?.skills.iter().cloned());
    }
    let selected = Workspace::expand_skills(definitions, skills)?;
    if let Some(name) = role {
        ensure!(
            selected.is_subset(&workspace.members(name)?),
            "skill outside role {name}"
        );
    }
    ensure!(
        !selected.contains("ryvz"),
        "choose a task skill instead of the entry skill"
    );
    Ok(selected)
}

fn guidance(workspace: &Workspace, role: Option<&str>, selected: &Names) -> Result<String> {
    let mut out = String::new();
    if let Some(name) = role {
        writeln!(
            out,
            "Use the `{name}` role. {}",
            role_summary(&workspace.definitions().roles[name])
        )?;
        if selected.is_empty() {
            writeln!(
                out,
                "Choose the smallest relevant subset from `ryvz role {name}`."
            )?;
            writeln!(
                out,
                "Available skills — {}",
                join_ids(&workspace.members(name)?)
            )?;
        }
    } else if selected.is_empty() {
        writeln!(
            out,
            "Choose by the requested outcome. Inspect relevant entries with `ryvz role <id>` or `ryvz bundle <id>`. Skip unrelated procedures.\n"
        )?;
        writeln!(out, "{}", runtime::index(workspace)?)?;
    }
    if selected.is_empty() {
        writeln!(
            out,
            "\nRead only the necessary instructions with `ryvz read <skill-id>`, including prerequisites."
        )?;
    } else {
        for id in selected {
            writeln!(out, "- `ryvz read {id}` — {}", workspace.description(id)?)?;
        }
    }
    Ok(out)
}

pub(crate) fn render(
    workspace: &Workspace,
    task: &str,
    role: Option<&str>,
    selected: &Names,
    docs: &[String],
    paths: &[String],
) -> Result<String> {
    let instructions = guidance(workspace, role, selected)?;
    let mut out = format!(
        "# Task\n\n{}\n\n## Project guidance\n\n{instructions}",
        task.trim_end_matches(['\r', '\n'])
    );
    if !docs.is_empty() {
        writeln!(out, "\nRead these project documents as evidence.\n")?;
        for doc in docs {
            ensure!(
                doc.ends_with(".md") && !doc.contains('`'),
                "expected a relative Markdown file"
            );
            project_file(doc)?;
            writeln!(out, "- `{doc}`")?;
        }
    }
    for path in paths {
        ensure!(
            !path.contains('`') && path.split('/').all(source::segment),
            "use exact relative file paths"
        );
        writeln!(out, "\nAffected file – `{path}`")?;
    }
    writeln!(
        out,
        "\nRespect the requested scope, permissions and output format. Verify project claims against their sources. Flag conflicts and cite evidence where the format allows. Use the requested language or the user's language."
    )?;
    Ok(out)
}

pub(crate) fn run(input: Prompt) -> Result<()> {
    let workspace = Workspace::load(input.role.is_some())?;
    let Workspace::Project { project, .. } = &workspace else {
        anyhow::bail!("run ryvz prompt in a locked project");
    };
    let task = task(input.task)?;
    files::scan(&task)?;
    let role = input.role.as_deref();
    let scope = workspace.scope(role, None);
    for file in input.doc.iter().chain(&input.scope.path) {
        scope.require(Action::Read, file)?;
    }
    let selected = select(
        &workspace,
        role,
        &input.bundles.into_iter().collect(),
        input.skills.into_iter().collect(),
    )?;
    let mut out = render(
        &workspace,
        &task,
        role,
        &selected,
        &input.doc,
        &input.scope.path,
    )?;
    if project.openctx {
        if input.scope.path.is_empty() {
            writeln!(
                out,
                "Use `ryvz context search` and `ryvz context get` for project terms. Check file rules with `ryvz context pack --path <file>` when paths are known."
            )?;
        } else {
            writeln!(
                out,
                "Check each required rule against the result. Recheck evidence if the scope or snapshot changes.\n"
            )?;
            out.push_str(&context::evidence(input.scope)?);
        }
    } else {
        ensure!(
            input.scope.expect_policy.is_empty(),
            "expected policy requires project.openctx"
        );
    }
    files::scan(&out)?;
    write_stdout(out).context("writing prompt")
}
