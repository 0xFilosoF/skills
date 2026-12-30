//! Project policy is a ceiling on host-selected work. A driver cannot add permissions.

pub(crate) mod files;
pub(crate) mod pattern;

use {
    crate::{
        cli::{RulesCommand, write_line},
        config::{Names, valid},
        hash,
        workspace::Workspace,
    },
    anyhow::{Context, Result, bail, ensure},
    serde::{Deserialize, Serialize},
    serde_json::json,
    std::collections::BTreeSet,
};

pub(crate) const BUILTIN: u32 = 1;

#[derive(
    Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize, clap::ValueEnum,
)]
pub(crate) enum Action {
    #[serde(rename = "fs.read")]
    #[value(name = "fs.read")]
    Read,
    #[serde(rename = "fs.write")]
    #[value(name = "fs.write")]
    Write,
    #[serde(rename = "fs.delete")]
    #[value(name = "fs.delete")]
    Delete,
    #[serde(rename = "exec.run")]
    #[value(name = "exec.run")]
    Run,
    #[serde(rename = "tool.call")]
    #[value(name = "tool.call")]
    Call,
}

impl Action {
    fn file(self) -> bool {
        matches!(self, Self::Read | Self::Write | Self::Delete)
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Effect {
    Allow,
    Ask,
    Deny,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: String,
    effect: Effect,
    actions: BTreeSet<Action>,
    targets: Names,
    #[serde(skip_serializing_if = "Option::is_none")]
    roles: Option<Names>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tasks: Option<Names>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rules {
    version: u32,
    default: Effect,
    entries: Vec<Entry>,
}

fn operation(id: &str) -> bool {
    id.len() <= 128 && id.split('.').all(valid)
}

impl Rules {
    pub fn parse(raw: toml::Value) -> Result<Self> {
        let mut rules: Self = raw
            .try_into()
            .map_err(|_: toml::de::Error| anyhow::anyhow!("invalid rules schema or action"))?;
        ensure!(
            rules.version == 1 && rules.default == Effect::Deny,
            "expected rules version 1 with default deny"
        );
        let mut seen = Names::new();
        for entry in &rules.entries {
            ensure!(
                valid(&entry.id) && seen.insert(entry.id.clone()),
                "invalid or repeated rule ID"
            );
            ensure!(
                !entry.actions.is_empty() && !entry.targets.is_empty(),
                "empty rule actions or targets"
            );
            for selector in [&entry.roles, &entry.tasks].into_iter().flatten() {
                ensure!(
                    !selector.is_empty() && selector.iter().all(|id| valid(id)),
                    "invalid rule selectors"
                );
            }
            for target in &entry.targets {
                for action in &entry.actions {
                    ensure!(
                        if action.file() {
                            pattern::valid(target, true)
                        } else {
                            operation(target)
                        },
                        "invalid rule target"
                    );
                }
            }
        }
        // Stable fingerprints and explanations regardless of entry order.
        rules.entries.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(rules)
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Scope<'a> {
    pub rules: Option<&'a Rules>,
    pub role: Option<&'a str>,
    pub task: Option<&'a str>,
}

#[derive(Debug, Serialize)]
struct Decision<'a> {
    effect: Effect,
    rule: &'a str,
}

impl<'a> Scope<'a> {
    fn decide(&self, action: Action, target: &str, declared: bool) -> Result<Decision<'a>> {
        if action.file() {
            if let Some(rule) = files::protected(target, action) {
                return Ok(Decision {
                    effect: Effect::Deny,
                    rule,
                });
            }
            ensure!(pattern::valid(target, false), "invalid relative path");
        } else {
            ensure!(operation(target), "invalid operation ID");
        }
        let Some(rules) = self.rules else {
            return Ok(
                if declared && matches!(action, Action::Read | Action::Write) {
                    Decision {
                        effect: Effect::Allow,
                        rule: "builtin.declared",
                    }
                } else {
                    Decision {
                        effect: Effect::Deny,
                        rule: "builtin.default",
                    }
                },
            );
        };
        let mut result = None;
        for entry in &rules.entries {
            if !entry.actions.contains(&action)
                || entry
                    .roles
                    .as_ref()
                    .is_some_and(|ids| !self.role.is_some_and(|role| ids.contains(role)))
                || entry
                    .tasks
                    .as_ref()
                    .is_some_and(|ids| !self.task.is_some_and(|task| ids.contains(task)))
                || !entry.targets.iter().any(|pattern| {
                    if action.file() {
                        pattern::matches(pattern, target)
                    } else {
                        pattern == target
                    }
                })
            {
                continue;
            }
            if result
                .as_ref()
                .is_none_or(|d: &Decision<'_>| d.effect < entry.effect)
            {
                result = Some(Decision {
                    effect: entry.effect,
                    rule: &entry.id,
                });
            }
        }
        Ok(result.unwrap_or(Decision {
            effect: Effect::Deny,
            rule: "project.default",
        }))
    }

    pub fn require(&self, action: Action, target: &str) -> Result<()> {
        let decision = self.decide(action, target, true)?;
        match decision.effect {
            Effect::Allow => Ok(()),
            Effect::Ask => bail!("approval_required ({})", decision.rule),
            Effect::Deny => bail!("policy_denied ({})", decision.rule),
        }
    }
}

pub(crate) fn fingerprint(rules: Option<&Rules>, schema: u32) -> Result<String> {
    Ok(hash::hash_bytes(&serde_json::to_vec(&(
        BUILTIN, schema, rules,
    ))?))
}

pub(crate) fn run(command: RulesCommand) -> Result<()> {
    if let RulesCommand::Verify {
        config,
        agent,
        mode,
    } = &command
    {
        let profile = crate::agents::verify(config, agent, *mode)?;
        return Ok(write_line(serde_json::to_string(&profile)?)?);
    }
    let workspace = Workspace::load(false)?;
    workspace.lock()?;
    let Workspace::Project { schema, rules, .. } = &workspace else {
        bail!("rules require a locked project");
    };
    let digest = fingerprint(rules.as_deref(), *schema)?;
    let result = match command {
        RulesCommand::Verify { .. } => unreachable!(),
        RulesCommand::Check => json!({
            "schema":schema, "builtin":BUILTIN, "policy_digest":digest,
            "entries":rules.as_ref().map_or(0, |rules| rules.entries.len()),
        }),
        RulesCommand::Explain {
            action,
            target,
            role,
            task,
        } => {
            if let Some(id) = &role {
                workspace
                    .definitions()
                    .roles
                    .get(id)
                    .context("unknown project role")?;
            }
            let decision = workspace
                .scope(role.as_deref(), task.as_deref())
                .decide(action, &target, false)?;
            json!({"effect":decision.effect, "rule":decision.rule, "action":action, "policy_digest":digest})
        }
    };
    write_line(serde_json::to_string(&result)?)?;
    Ok(())
}
