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
        "All successful responses are JSON.\n\n",
        "Website  ", env!("CARGO_PKG_HOMEPAGE"), "\n",
        "GitHub   ", env!("CARGO_PKG_REPOSITORY"), "\n",
        "License  Apache-2.0 (proposed)"
    )
)]
struct Cli {
    #[arg(long, global = true)]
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
    Doctor,
    Workspaces,
    Brief,
    PauseAll,
    Resume,
    Emergency,
    Backup,
    Logs,
    #[command(subcommand)]
    Demo(Demo),
    #[command(subcommand)]
    Agent(List),
    #[command(subcommand)]
    Skill(List),
    #[command(subcommand)]
    Inbox(List),
    #[command(subcommand)]
    Schedule(Schedule),
    #[command(subcommand)]
    Run(Run),
    #[command(subcommand)]
    Worker(Worker),
    /// Invoke a documented local business action with string fields, optionally read JSON from stdin
    Action {
        action: String,
        #[arg(long)]
        stdin: bool,
        #[arg(value_name = "FIELD=VALUE")]
        fields: Vec<String>,
    },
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
    Start,
    Status,
    Stop,
    Once,
}
#[derive(Subcommand)]
enum Run {
    Preview {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        task: String,
    },
    Start {
        #[arg(long)]
        agent: String,
        #[arg(long)]
        task: String,
        #[arg(long)]
        runtime: String,
        #[arg(long)]
        key: String,
    },
    Cancel {
        #[arg(long)]
        id: String,
    },
}
#[derive(Serialize)]
#[serde(untagged)]
enum Output {
    Command(Reply),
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

async fn execute(c: Cli) -> Result<Output, Fault> {
    use Command::*;
    let d = if matches!(c.command, Worker(self::Worker::Start)) {
        Local::open().await?
    } else {
        Local::client().await?
    };
    let w = c.workspace.unwrap_or_default();
    let mut fields = Args::new();
    let mut projection = "";
    let a = match c.command {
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
        Run(self::Run::Preview { agent, task }) => {
            fields.extend([("agent".into(), agent), ("task".into(), task)]);
            Key::Preview
        }
        Run(self::Run::Start {
            agent,
            task,
            runtime,
            key,
        }) => {
            fields.extend([
                ("agent".into(), agent),
                ("task".into(), task),
                ("runtime".into(), runtime),
                ("key".into(), key),
            ]);
            Key::Start
        }
        Run(self::Run::Cancel { id }) => {
            fields.insert("id".into(), id);
            Key::Cancel
        }
        Worker(self::Worker::Once) => {
            return serde_json::from_value(d.tick(&w).await?)
                .map(Output::Tick)
                .map_err(|_| Fault::new(contracts::FaultCode::InvalidResponse));
        }
        Worker(self::Worker::Start) => {
            return serde_json::from_value(d.worker(&w).await?)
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
            let action = action.parse()?;
            if matches!(
                action,
                Key::WorkerStart
                    | Key::Quit
                    | Key::DesktopSettings
                    | Key::DesktopStartup
                    | Key::DesktopShortcut
            ) {
                return Err("unsupported CLI action".into());
            }
            if stdin {
                use std::io::Read;
                let mut bytes = Vec::new();
                std::io::stdin()
                    .take(131073)
                    .read_to_end(&mut bytes)
                    .map_err(|_| "stdin unavailable")?;
                if bytes.len() > 131072 {
                    return Err("request too large".into());
                }
                fields = serde_json::from_slice::<contracts::CommandFields>(&bytes)
                    .map_err(|_| "expected distinct JSON string fields")?
                    .0;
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
    let v = d.submit(CommandRequest::parse(w, a, fields)?).await?;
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
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) if !e.use_stderr() => e.exit(),
        Err(_) => {
            eprintln!("{}", json!(Fault::new(contracts::FaultCode::InvalidFields)));
            std::process::exit(2)
        }
    };
    let compact = cli.json;
    let envelope = cli.envelope;
    match execute(cli).await {
        Ok(v) => {
            let v = if envelope {
                let name = match &v {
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
