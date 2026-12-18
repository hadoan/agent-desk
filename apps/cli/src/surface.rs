//! Render the shared command contract without duplicating its field lists.
use super::*;
use clap::{Arg, ArgAction, ArgMatches, CommandFactory, FromArgMatches};
use contracts::{CommandSpec, team::TeamOperation};
use std::collections::BTreeSet;

fn action(spec: &CommandSpec) -> Key {
    spec.name.parse().expect("declared action")
}
const GROUPS: &[(&str, &str)] = &[
    (
        "message",
        "Read and send objective messages and group chat between local agents",
    ),
    (
        "autonomy",
        "Let agents choose eligible backlog tasks within an objective",
    ),
    (
        "objective",
        "Assess goals, delegate reviewed work and record results",
    ),
    (
        "provider",
        "List providers, configure agents and approve a single request",
    ),
    ("harness", "Configure scoped tools and review authority"),
    ("execution", "Inspect executions and reconcile receipts"),
    ("experiment", "Compare outcomes with baselines and targets"),
    ("workflow", "Create, advance or cancel workflows"),
    ("post", "Prepare, review and reconcile publication drafts"),
    (
        "handoffs",
        "Collect drafts for human review without sending anything",
    ),
    (
        "browser",
        "Manage embedded browser profiles, tab control and agent access",
    ),
    (
        "handbook",
        "Read or replace the workspace background that every agent receives",
    ),
    ("spend", "Manage limits, holds and confirmed charges"),
    ("git", "Review ticket changes and record handoffs"),
    ("activity", "Configure and export the activity history"),
];
fn group_name(spec: &CommandSpec) -> Option<(&'static str, &'static str)> {
    let name = spec.name;
    match action(spec) {
        Key::Objectives => Some(("objective", "list")),
        Key::Catalog => Some(("provider", "list")),
        Key::Connect | Key::Disconnect | Key::IdentifyCli | Key::Supervise | Key::ClaudeLaunch => {
            Some(("provider", name))
        }
        Key::SupervisedPreview => Some(("provider", "preview")),
        Key::CodexStatus | Key::CodexLogin | Key::CodexLogout | Key::CodexConnect => {
            Some(("provider", name))
        }
        _ => {
            if let Some(sub) = name.strip_prefix("flow_") {
                return Some(("workflow", sub));
            }
            for &(group, _) in GROUPS {
                if let Some(sub) = name
                    .strip_prefix(group)
                    .and_then(|tail| tail.strip_prefix(['-', '_']))
                {
                    return Some((group, sub));
                }
            }
            None
        }
    }
}
fn descriptor(spec: &CommandSpec) -> serde_json::Value {
    let a = action(spec);
    let mut value = json!(spec);
    value["description"] = json!(help::description(a));
    value["invocation"] = json!(if a == Key::WorkerStart {
        "worker start".to_string()
    } else {
        format!("action {}", spec.name)
    });
    if a == Key::WorkerStart {
        value["required"] = json!([]);
        value["requires"] = json!("foreground worker process");
    }
    if let Some((group, sub)) = group_name(spec) {
        value["shortcut"] = json!(format!("{group} {sub}"));
    }
    if a.desktop_only() {
        value["requires"] = json!("running Windows desktop");
    }
    if a == Key::TeamCall {
        value["operations"] = json!(TeamOperation::SPECS);
    }
    value
}
fn matches_name(spec: &CommandSpec, name: &str) -> bool {
    spec.name == name || spec.name.replace('_', "-") == name
}
pub(super) fn describe(name: Option<&str>) -> Result<serde_json::Value, Fault> {
    if let Some(name) = name {
        return Key::SPECS
            .iter()
            .find(|s| matches_name(s, name))
            .map(descriptor)
            .ok_or_else(|| Fault::new(contracts::FaultCode::UnknownAction));
    }
    Ok(serde_json::Value::Array(
        Key::SPECS.iter().map(descriptor).collect(),
    ))
}
fn request_shape(spec: &CommandSpec, op: Option<&CommandSpec>) -> serde_json::Value {
    let mut required = spec.required.to_vec();
    let mut properties = json!({});
    for fields in std::iter::once(spec).chain(op) {
        for key in fields.required.iter().chain(fields.optional) {
            properties[*key] = json!({"type":"string"});
        }
    }
    if let Some(op) = op {
        required.extend(op.required);
        properties["operation"] = json!({"const":op.name});
    }
    let workspace = if action(spec).desktop_only() {
        json!({"const":""})
    } else {
        json!({"type":"string"})
    };
    json!({
        "type":"object", "additionalProperties":false,
        "required":["workspace","action","args"],"description":help::description(action(spec)),
        "properties":{
            "workspace":workspace, "action":{"const":spec.name},
            "args":{"type":"object","additionalProperties":false,
                "properties":properties,"required":required}
        }
    })
}
pub(super) fn schema(name: Option<&str>) -> Result<serde_json::Value, Fault> {
    let mut variants = Vec::new();
    for spec in Key::SPECS {
        if name.is_some_and(|n| !matches_name(spec, n)) {
            continue;
        }
        match action(spec) {
            Key::WorkerStart => continue,
            Key::TeamCall => variants.extend(
                TeamOperation::SPECS
                    .iter()
                    .map(|op| request_shape(spec, Some(op))),
            ),
            _ => variants.push(request_shape(spec, None)),
        }
    }
    if variants.is_empty() {
        return Err(Fault::new(contracts::FaultCode::UnknownAction));
    }
    Ok(json!({"$schema":"https://json-schema.org/draft/2020-12/schema","oneOf":variants}))
}
fn keys(s: &CommandSpec) -> BTreeSet<&'static str> {
    let mut keys = s
        .required
        .iter()
        .chain(s.optional)
        .copied()
        .collect::<BTreeSet<_>>();
    if action(s) == Key::TeamCall {
        for op in TeamOperation::SPECS {
            keys.extend(op.required);
            keys.extend(op.optional);
        }
    }
    keys
}
fn arguments(mut command: clap::Command, s: &CommandSpec) -> clap::Command {
    let stdin = Arg::new("stdin")
        .long("stdin")
        .action(ArgAction::SetTrue)
        .help("Read one JSON object with distinct string fields (128 KiB maximum)");
    let pairs = Arg::new("pairs")
        .value_name("FIELD=VALUE")
        .num_args(0..)
        .action(ArgAction::Append);
    command = command.about(help::description(action(s))).disable_version_flag(true).arg(stdin).arg(pairs)
        .after_help(format!("Supply each field once using flags, FIELD=VALUE or --stdin. Run agentdesk commands {} for JSON metadata.",s.name));
    for key in keys(s) {
        let mut arg = Arg::new(key)
            .long(key.replace('_', "-"))
            .value_name("VALUE")
            .help(if key == "skills" {
                match action(s) {
                    Key::Agent => "Reviewed skill IDs in order, comma-separated or a JSON array. Replaces the assigned list",
                    Key::Result => "Report the skill IDs actually used for a multi-skill run",
                    _ => "Optional subset of assigned skill IDs. Omit to let the agent choose from all",
                }
            } else if s.required.contains(&key) {
                "Required"
            } else if action(s) == Key::TeamCall {
                "Operation-specific"
            } else {
                "Optional"
            });
        if key.contains('_') {
            arg = arg.alias(key);
        }
        command = command.arg(arg);
    }
    match action(s) {
        Key::ObjectiveWatch => command.arg(Arg::new("follow").long("follow").action(ArgAction::SetTrue).help("Stream changed snapshots as JSON lines until stopped or the objective closes")),
        Key::TeamCall => command.after_help(
            "Run agentdesk commands team-call for operation-specific fields. Do not supply an actor or a remote workspace.",
        ),
        Key::HandbookSet => command
            .arg(
                Arg::new("file")
                    .long("file")
                    .value_name("PATH")
                    .help("Read the new text from a UTF-8 file instead of --text"),
            )
            .after_help(
                "Run handbook show first and pass its digest. Omit --digest only while the handbook is empty. The previous text is kept in the history folder beside AGENTS.md.",
            ),
        Key::ObjectiveUpdate => command.after_help(concat!(
            "record --channel SOURCE --count N --evidence REF [--sample N]\n",
            "report --task ID --evidence SUMMARY --confirm complete\n",
            "delegate --confirm delegate (approved assessment only)\n",
            "reassess --evidence CONTEXT --confirm prepare\n",
            "increase-limit --limit NEW_TOTAL --confirm increase-limit (higher than current, at most 4294967295)\n",
            "advance --confirm prepare\ncancel --confirm cancel",
        )),
        a if a.desktop_only() => command.after_help("Requires the updated Windows desktop. Omit --workspace."),
        _ => command,
    }
}
fn generated(s: &CommandSpec) -> clap::Command {
    let mut cmd = clap::Command::new(s.name);
    if s.name.contains('_') {
        cmd = cmd.alias(s.name.replace('_', "-"));
    }
    arguments(cmd, s)
}
fn root() -> clap::Command {
    let mut root = Cli::command()
        .mut_subcommand("action", |cmd| {
            cmd.subcommand_required(true).subcommands(
                Key::SPECS
                    .iter()
                    .filter(|s| action(s) != Key::WorkerStart)
                    .map(generated),
            )
        })
        .mut_subcommand("desktop", |cmd| {
            cmd.subcommand_required(true).subcommands(
                Key::SPECS
                    .iter()
                    .filter(|s| action(s).desktop_only())
                    .map(|s| {
                        arguments(clap::Command::new(s.name.trim_start_matches("desktop-")), s)
                    }),
            )
        });
    for &(group, about) in GROUPS {
        root = root.subcommand(
            clap::Command::new(group)
                .about(about)
                .subcommand_required(true)
                .subcommands(Key::SPECS.iter().filter_map(|s| {
                    let (name, sub) = group_name(s)?;
                    (name == group).then(|| arguments(clap::Command::new(sub), s))
                })),
        );
    }
    for spec in Key::SPECS {
        if action(spec) == Key::WorkerStart {
            continue;
        }
        if matches!(spec.name, "agent" | "skill" | "schedule") {
            root = root.mut_subcommand(spec.name, |cmd| {
                cmd.subcommand(arguments(clap::Command::new("set"), spec))
            });
        } else if root.find_subcommand(spec.name).is_none() {
            root = root.subcommand(generated(spec).hide(!matches!(
                action(spec),
                Key::UsageReport
                    | Key::Tasks
                    | Key::Task
                    | Key::Reviews
                    | Key::State
                    | Key::Init
                    | Key::TeamCall
            )));
        }
    }
    root
}
fn from_matches(matches: &ArgMatches) -> Result<Cli, clap::Error> {
    let Some((name, sub)) = matches.subcommand() else {
        return Cli::from_arg_matches(matches);
    };
    let (wire, values) = match name {
        "action" => sub.subcommand().expect("required action"),
        _ if GROUPS.iter().any(|(group, _)| *group == name) => {
            let (n, v) = sub.subcommand().expect("required group command");
            (
                Key::SPECS
                    .iter()
                    .find(|s| group_name(s) == Some((name, n)))
                    .unwrap()
                    .name,
                v,
            )
        }
        "desktop" => {
            let (n, v) = sub.subcommand().expect("required desktop command");
            (
                Key::SPECS
                    .iter()
                    .find(|s| {
                        action(s).desktop_only() && s.name.trim_start_matches("desktop-") == n
                    })
                    .unwrap()
                    .name,
                v,
            )
        }
        "agent" | "skill" | "schedule" if sub.subcommand_name() == Some("set") => {
            (name, sub.subcommand().unwrap().1)
        }
        // Check the declared subcommands. Clap skips unknown-ID diagnostics
        // in optimized builds, so probing an argument ID cannot classify them.
        _ if Cli::command().find_subcommand(name).is_some() => {
            return Cli::from_arg_matches(matches);
        }
        _ => (name, sub),
    };
    let spec = Key::SPECS
        .iter()
        .find(|s| s.name == wire)
        .expect("contract subcommand");
    let mut fields = values
        .get_many::<String>("pairs")
        .into_iter()
        .flatten()
        .cloned()
        .collect::<Vec<_>>();
    for key in keys(spec) {
        if let Some(value) = values.get_one::<String>(key) {
            fields.push(format!("{key}={value}"));
        }
    }
    if action(spec) == Key::HandbookSet
        && let Some(path) = values.get_one::<String>("file")
    {
        // The engine applies the real limit. This only bounds the read.
        let text = std::fs::read(path)
            .ok()
            .filter(|bytes| bytes.len() <= 65536)
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| {
                clap::Error::raw(
                    clap::error::ErrorKind::Io,
                    "--file must be a readable UTF-8 text file of at most 64 KiB\n",
                )
            })?;
        fields.push(format!("text={text}"));
    }
    Ok(Cli {
        follow: action(spec) == Key::ObjectiveWatch && values.get_flag("follow"),
        workspace: matches.get_one::<String>("workspace").cloned(),
        json: matches.get_flag("json"),
        envelope: matches.get_flag("envelope"),
        command: Command::Action {
            action: wire.into(),
            stdin: values.get_flag("stdin"),
            fields,
        },
    })
}
pub(super) fn parse() -> Result<Cli, clap::Error> {
    from_matches(&root().try_get_matches()?)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn request_schema_matches_action_and_team_fields() {
        let all = schema(None).unwrap();
        let variants = all["oneOf"].as_array().unwrap();
        assert_eq!(
            variants.len(),
            Key::SPECS.len() - 2 + TeamOperation::SPECS.len()
        );
        for variant in variants {
            let properties = &variant["properties"];
            let name = properties["action"]["const"].as_str().unwrap();
            let metadata = describe(Some(name)).unwrap();
            assert_ne!(name, "worker-start");
            assert_eq!(metadata["description"], variant["description"]);
            let args = &properties["args"];
            let mut fields = Args::new();
            for key in args["required"].as_array().unwrap() {
                let key = key.as_str().unwrap();
                let value = args["properties"][key]["const"]
                    .as_str()
                    .unwrap_or("sample");
                fields.insert(key.into(), value.into());
            }
            CommandRequest::parse("lab".into(), name.parse().unwrap(), fields).unwrap();
        }
        assert!(schema(Some("worker-start")).is_err());
        assert_eq!(
            schema(Some("team-call")).unwrap()["oneOf"]
                .as_array()
                .unwrap()
                .len(),
            TeamOperation::SPECS.len()
        );
    }

    #[test]
    fn all_public_contract_actions_are_reachable() {
        let cli = root();
        cli.clone().debug_assert();
        for spec in Key::SPECS {
            if action(spec) == Key::WorkerStart {
                continue;
            }
            let m = cli
                .clone()
                .try_get_matches_from(["agentdesk", "action", spec.name, "--stdin"])
                .unwrap();
            assert!(
                matches!(from_matches(&m).unwrap().command,Command::Action{action,stdin:true,..} if action==spec.name)
            );
        }
    }
}
