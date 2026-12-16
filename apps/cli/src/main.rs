use clap::{Parser, Subcommand};
use contracts::{Fault, Request};
use engine::{Answer, Args, Local};
use serde_json::{Value, json};

#[derive(Parser)]
#[command(
    version,
    about = "Agent Desk local workspace client. All successful responses are JSON."
)]
struct Cli {
    #[arg(long, global = true)]
    workspace: Option<String>,
    #[arg(long, global = true, help = "Compact JSON (default is pretty JSON)")]
    json: bool,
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
async fn execute(c: Cli) -> Answer {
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
        Doctor => "doctor",
        Workspaces => "workspaces",
        Brief => "brief",
        PauseAll => "pause-all",
        Resume => "resume",
        Emergency => "emergency",
        Backup => "backup",
        Demo(self::Demo::Init { template }) => {
            fields.insert("template".into(), template);
            "init"
        }
        Schedule(self::Schedule::Preview { date }) => {
            fields.insert("date".into(), date);
            "schedule-preview"
        }
        Agent(_) => {
            projection = "agents";
            "state"
        }
        Skill(_) => {
            projection = "skills";
            "state"
        }
        Logs => {
            projection = "events";
            "state"
        }
        Inbox(_) => {
            projection = "inbox";
            "state"
        }
        Run(self::Run::Preview { agent, task }) => {
            fields.extend([("agent".into(), agent), ("task".into(), task)]);
            "preview"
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
            "start"
        }
        Run(self::Run::Cancel { id }) => {
            fields.insert("id".into(), id);
            "cancel"
        }
        Worker(self::Worker::Once) => return d.tick(&w).await,
        Worker(self::Worker::Start) => return d.worker(&w).await,
        Worker(self::Worker::Stop) => "worker-stop",
        Worker(self::Worker::Status) => "worker-status",
        Action {
            action,
            stdin,
            fields: input,
        } => {
            if stdin {
                use std::io::Read;
                fields = serde_json::from_reader(std::io::stdin().take(131073))
                    .map_err(|_| "expected JSON string map")?
            }
            for item in input {
                let (k, v) = item.split_once('=').ok_or("expected FIELD=VALUE")?;
                fields.insert(k.into(), v.into());
            }
            return d
                .call(Request {
                    workspace: w,
                    action,
                    args: fields,
                })
                .await;
        }
    };
    let v = d
        .call(Request {
            workspace: w,
            action: a.into(),
            args: fields,
        })
        .await?;
    Ok(match projection {
        "" => v,
        "inbox" => {
            json!({"messages":v["messages"],"reviews":v["runs"].as_array().unwrap().iter().filter(|x|x["decision"]=="pending").collect::<Vec<&Value>>()})
        }
        key => v[key].clone(),
    })
}
#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let compact = cli.json;
    match execute(cli).await {
        Ok(v) => {
            if compact {
                println!("{v}")
            } else {
                println!("{v:#}")
            }
        }
        Err(message) => {
            eprintln!(
                "{}",
                json!(Fault {
                    version: 1,
                    code: "action_failed".into(),
                    message,
                    correlation: engine::correlation()
                })
            );
            std::process::exit(1)
        }
    }
}
