mod help;
mod surface;
use clap::{Parser, Subcommand};
use contracts::responses::{Reply, Tick};
use contracts::{Action as Key, CommandRequest, Fault};
use engine::{Args, Local};
use serde::Serialize;
use serde_json::json;

#[derive(Parser)]
#[command(
    version,
    name = "agentdesk",
    about = concat!("Agent Desk by Corely\n", env!("CARGO_PKG_DESCRIPTION")),
    after_help = concat!(
        "All successful responses are JSON. Start with agentdesk guide or agentdesk commands.\n",
        "Automation: agentdesk --json --envelope request < request.json\n\n",
        "Website  ", env!("CARGO_PKG_HOMEPAGE"), "\n",
        "GitHub   ", env!("CARGO_PKG_REPOSITORY"), "\n",
        "License  Apache-2.0 (proposed)"
    )
)]
struct Cli {
    #[arg(skip)]
    follow: bool,
    #[arg(
        long,
        global = true,
        help = "Workspace slug. For request this must match the JSON workspace"
    )]
    workspace: Option<String>,
    #[arg(long, global = true, help = "Compact JSON (default is pretty JSON)")]
    json: bool,
    #[arg(
        long,
        global = true,
        help = "Include version, output name and correlation ID on success"
    )]
    envelope: bool,
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Run an owner-authorized Codex CLI assignment independently of the desktop
    #[command(subcommand)]
    Coding(Coding),
    /// Read the bundled CLI and agent guide as a JSON string
    Guide,
    /// Print JSON Schema for request input, optionally for one action
    Schema { name: Option<String> },
    /// Read one JSON request from stdin with workspace, action and args (128 KiB maximum)
    Request,
    /// Check local storage and native recovery
    Doctor,
    /// List local workspace slugs
    Workspaces,
    /// Read a workspace briefing
    Brief,
    /// Pause dispatch in this workspace
    PauseAll,
    /// Resume dispatch after reviewing paused work
    Resume,
    /// Pause dispatch and cancel active work
    Emergency,
    /// Back up the selected workspace
    Backup,
    /// Read recent workspace activity
    Logs,
    /// Create an offline demo workspace
    #[command(subcommand)]
    Demo(Demo),
    /// List or configure agents and human participants
    #[command(subcommand)]
    Agent(List),
    /// List or import workspace skills
    #[command(subcommand)]
    Skill(List),
    /// Read messages and pending reviews
    #[command(subcommand)]
    Inbox(List),
    /// Preview or configure schedules
    #[command(subcommand)]
    Schedule(Schedule),
    /// Preview, start or cancel a run
    #[command(subcommand)]
    Run(Run),
    /// Manage a foreground worker or process one tick
    #[command(subcommand)]
    Worker(Worker),
    /// List all action names and accepted fields as JSON, or describe one action
    #[command(alias = "actions")]
    Commands { name: Option<String> },
    /// Check whether the CLI and the active workspace host support the same contract
    Host,
    /// Control a running Windows desktop in the same data directory
    Desktop,
    /// Run a contract action. Use action NAME --help for its fields
    Action {
        #[arg(skip)]
        action: String,
        #[arg(skip)]
        stdin: bool,
        #[arg(skip)]
        fields: Vec<String>,
    },
}
#[derive(Subcommand)]
enum Coding {
    /// Inspect repository instruction paths and hashes without contacting Codex
    Instructions {
        #[arg(long)]
        checkout: std::path::PathBuf,
    },
    /// Detach one local implementation and optionally its dependent QA task
    Start {
        /// A prepared Manual run, bound to an active agent and claimed task
        #[arg(long)]
        run: String,
        /// ID of an open task owned by a different agent and dependent on this task
        #[arg(long)]
        then: Option<String>,
        /// Absolute path of the trusted worktree on the task branch
        #[arg(long)]
        checkout: std::path::PathBuf,
        /// Optional local owner instructions, up to 8192 UTF-8 bytes
        #[arg(long, default_value = "")]
        brief: String,
        /// Absolute path of an owner-reviewed local PowerShell validation driver outside the checkout
        #[arg(long, requires = "check_sha256")]
        check_script: Option<std::path::PathBuf>,
        /// SHA-256 of exactly the approved script bytes
        #[arg(long, requires = "check_script")]
        check_sha256: Option<String>,
        /// Extra implementation runs for failed checks (0 disables repairs, maximum 10)
        #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u8).range(0..=10))]
        max_repairs: u8,
        /// Read one owner-approved Git publication plan from stdin for a read-only agent review
        #[arg(long, conflicts_with_all = ["then", "check_script"])]
        publish: bool,
        /// local-codex, local-codex-checks, or the exact git-* scope in docs/cli.md
        #[arg(long)]
        confirm: String,
    },
    /// Show the current or most recent independent worker for this workspace
    Status,
    #[command(hide = true)]
    Serve,
}
#[derive(Subcommand)]
enum List {
    List,
}
#[derive(Subcommand)]
enum Demo {
    Init {
        #[arg(long, default_value = "solo")]
        template: String,
    },
}
#[derive(Subcommand)]
enum Schedule {
    Preview {
        #[arg(long)]
        date: String,
    },
}
#[derive(Subcommand)]
enum Worker {
    /// Run in the foreground until stopped
    Start,
    /// Check the headless worker
    Status,
    /// Stop the headless worker
    Stop,
    /// Dispatch one tick, then exit
    Once,
}
#[derive(Subcommand)]
enum Run {
    /// Inspect input and obtain a plan before starting
    Preview {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        task: String,
        /// Narrow the available methods to these assigned IDs (comma-separated)
        #[arg(long)]
        skills: Option<String>,
    },
    /// Queue a run with a stable key. Preserve the same fields for replay
    Start {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        task: String,
        #[arg(long)]
        runtime: String,
        #[arg(long)]
        key: String,
        /// Refuse to start if the preview context has changed
        #[arg(long)]
        plan: Option<String>,
        /// Repeat the skills from preview. Omit to let the agent choose from all
        #[arg(long)]
        skills: Option<String>,
    },
    /// Cancel an existing run
    Cancel {
        #[arg(long)]
        id: String,
    },
}
#[derive(Serialize)]
#[serde(untagged)]
enum Output {
    Coding(serde_json::Value),
    Command(Reply),
    Commands(serde_json::Value),
    Schema(serde_json::Value),
    Guide(&'static str),
    Host(serde_json::Value),
    Agents(Vec<contracts::Agent>),
    Skills(Vec<contracts::Skill>),
    Logs(Vec<contracts::responses::ActivityRow>),
    Inbox {
        messages: Vec<contracts::Message>,
        reviews: Vec<contracts::Run>,
    },
    Tick(Tick),
    Worker(WorkerExit),
}
#[derive(Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum WorkerExit {
    Stopped,
}

fn read_json<T: serde::de::DeserializeOwned>() -> Result<T, Fault> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::io::stdin()
        .take(131073)
        .read_to_end(&mut bytes)
        .map_err(|_| "stdin unavailable")?;
    if bytes.len() > 131072 {
        return Err("request too large".into());
    }
    // Serde also accepts positional arrays for structs. The CLI wire
    // format requires a named object, just like the generated schema.
    if !bytes.trim_ascii_start().starts_with(b"{") {
        return Err(Fault::new(contracts::FaultCode::InvalidBody));
    }
    serde_json::from_slice(&bytes).map_err(|_| Fault::new(contracts::FaultCode::InvalidBody))
}

async fn execute(c: Cli) -> Result<Output, Fault> {
    use Command::*;
    let mut w = c.workspace.clone().unwrap_or_default();
    let mut fields = Args::new();
    let mut projection = "";
    let a = match c.command {
        Coding(op) => {
            let result = match op {
                self::Coding::Instructions { checkout } => {
                    engine::coding::instruction_manifest(&checkout)?
                }
                self::Coding::Start {
                    run,
                    then,
                    checkout,
                    brief,
                    check_script,
                    check_sha256,
                    publish,
                    max_repairs,
                    confirm,
                } => {
                    engine::coding::Job {
                        workspace: w,
                        run,
                        then,
                        checkout,
                        brief,
                        check: check_script.zip(check_sha256),
                        publication: if publish { Some(read_json()?) } else { None },
                        max_repairs,
                        confirm,
                    }
                    .start()
                    .await?
                }
                self::Coding::Status => engine::coding::status(&w)?,
                self::Coding::Serve => read_json::<engine::coding::Job>()?.serve().await?,
            };
            return Ok(Output::Coding(result));
        }
        Commands { name } => return surface::describe(name.as_deref()).map(Output::Commands),
        Schema { name } => return surface::schema(name.as_deref()).map(Output::Schema),
        Guide => return Ok(Output::Guide(include_str!("../../../docs/cli.md"))),
        Request => {
            let raw: contracts::Request = read_json()?;
            if c.workspace.is_some() && w != raw.workspace {
                return Err(Fault::new(contracts::FaultCode::InvalidFields));
            }
            w = raw.workspace;
            fields = raw.args;
            raw.action.parse()?
        }
        Desktop => return Err("unsupported CLI action".into()),
        Host => {
            #[cfg(windows)]
            return Ok(Output::Host(Local::client().await?.host_status().await?));
            #[cfg(not(windows))]
            return Ok(Output::Host(json!({"mode":"embedded","compatible":true})));
        }
        Doctor => Key::Doctor,
        Workspaces => Key::Workspaces,
        Brief => Key::Brief,
        PauseAll => Key::PauseAll,
        Resume => Key::Resume,
        Emergency => Key::Emergency,
        Backup => Key::Backup,
        Demo(self::Demo::Init { template }) => {
            fields.insert("template".into(), template);
            Key::Init
        }
        Schedule(self::Schedule::Preview { date }) => {
            fields.insert("date".into(), date);
            Key::SchedulePreview
        }
        Agent(_) => {
            projection = "agents";
            Key::State
        }
        Skill(_) => {
            projection = "skills";
            Key::State
        }
        Logs => {
            projection = "events";
            Key::State
        }
        Inbox(_) => {
            projection = "inbox";
            Key::State
        }
        Run(self::Run::Preview {
            agent,
            task,
            skills,
        }) => {
            fields.extend([("agent".into(), agent), ("task".into(), task)]);
            if let Some(skills) = skills {
                fields.insert("skills".into(), skills);
            }
            Key::Preview
        }
        Run(self::Run::Start {
            agent,
            task,
            runtime,
            key,
            plan,
            skills,
        }) => {
            fields.extend([
                ("agent".into(), agent),
                ("task".into(), task),
                ("runtime".into(), runtime),
                ("key".into(), key),
            ]);
            if let Some(plan) = plan {
                fields.insert("plan".into(), plan);
            }
            if let Some(skills) = skills {
                fields.insert("skills".into(), skills);
            }
            Key::Start
        }
        Run(self::Run::Cancel { id }) => {
            fields.insert("id".into(), id);
            Key::Cancel
        }
        Worker(self::Worker::Once) => {
            return serde_json::from_value(Local::client().await?.tick(&w).await?)
                .map(Output::Tick)
                .map_err(|_| Fault::new(contracts::FaultCode::InvalidResponse));
        }
        Worker(self::Worker::Start) => {
            return serde_json::from_value(Local::open().await?.worker(&w).await?)
                .map(Output::Worker)
                .map_err(|_| Fault::new(contracts::FaultCode::InvalidResponse));
        }
        Worker(self::Worker::Stop) => Key::WorkerStop,
        Worker(self::Worker::Status) => Key::WorkerStatus,
        Action {
            action,
            stdin,
            fields: input,
        } => {
            let action: Key = action.parse()?;
            if stdin {
                fields = read_json::<contracts::CommandFields>()?.0;
            }
            for item in input {
                let (k, v) = item.split_once('=').ok_or("expected FIELD=VALUE")?;
                if fields.insert(k.into(), v.into()).is_some() {
                    return Err("duplicate field".into());
                }
            }
            action
        }
    };
    if a == Key::WorkerStart || a.live_view() || (a.desktop_only() && !w.is_empty()) {
        return Err("unsupported CLI action".into());
    }
    let request = CommandRequest::parse(w, a, fields)?;
    let d = Local::client().await?;
    #[cfg(windows)]
    if a.desktop_only() {
        return d.desktop(request).await.map(Output::Command);
    }
    if c.follow && a == Key::ObjectiveWatch {
        let mut previous = String::new();
        loop {
            let reply = Box::pin(d.submit(request.clone())).await?;
            let Reply::ObjectiveWatch(ref goal) = reply else {
                return Err(Fault::new(contracts::FaultCode::InvalidResponse));
            };
            if goal.status != "active" {
                return Ok(Output::Command(reply));
            }
            let current = json!(reply).to_string();
            if previous != current {
                previous = current;
                if c.envelope {
                    println!(
                        "{}",
                        json!(contracts::responses::Success::new(a.name(), reply))
                    );
                } else {
                    println!("{previous}")
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    }
    let v = Box::pin(d.submit(request)).await?;
    Ok(match (projection, v) {
        ("", reply) => Output::Command(reply),
        ("agents", Reply::State(s)) => Output::Agents(s.agents),
        ("skills", Reply::State(s)) => Output::Skills(s.skills),
        ("events", Reply::State(s)) => Output::Logs(s.events),
        ("inbox", Reply::State(s)) => Output::Inbox {
            messages: s.messages,
            reviews: s
                .runs
                .into_iter()
                .filter(|x| x.decision == "pending")
                .collect(),
        },
        _ => return Err(Fault::new(contracts::FaultCode::InvalidResponse)),
    })
}
#[tokio::main]
async fn main() {
    let cli = match surface::parse() {
        Ok(cli) => cli,
        Err(e) if !e.use_stderr() => e.exit(),
        Err(_) => {
            eprintln!("{}", json!(Fault::new(contracts::FaultCode::InvalidFields)));
            std::process::exit(2)
        }
    };
    let compact = cli.json || cli.follow;
    let envelope = cli.envelope;
    match Box::pin(execute(cli)).await {
        Ok(v) => {
            let v = if envelope {
                let name = match &v {
                    Output::Commands(_) => "commands",
                    Output::Coding(_) => "coding",
                    Output::Schema(_) => "schema",
                    Output::Guide(_) => "guide",
                    Output::Host(_) => "host",
                    Output::Command(reply) => reply.action().name(),
                    Output::Agents(_) => "agent-list",
                    Output::Skills(_) => "skill-list",
                    Output::Logs(_) => "logs",
                    Output::Inbox { .. } => "inbox-list",
                    Output::Tick(_) => "worker-once",
                    Output::Worker(_) => "worker-start",
                };
                json!(contracts::responses::Success::new(name, v))
            } else {
                json!(v)
            };
            if compact {
                println!("{v}")
            } else {
                println!("{v:#}")
            }
        }
        Err(fault) => {
            eprintln!("{}", json!(fault));
            std::process::exit(1)
        }
    }
}
