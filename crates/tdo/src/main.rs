use clap::Parser;
use engine::Engine;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "tdo", about = "A terminal todo manager")]
struct Args {
    #[arg(
        long,
        help = "Print today's pending and done tasks as JSON (for QuickShell)"
    )]
    today: bool,

    #[arg(
        long,
        value_name = "ID",
        help = "Mark a task done by its id and print the updated task as JSON"
    )]
    mark_done: Option<i64>,
}

fn db_path() -> PathBuf {
    let base = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join(".local/share/tdo/tdo.db")
}

fn main() {
    let args = Args::parse();

    let path = db_path();

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("Failed to create data directory");
    }

    let engine = Engine::open(&path).expect("Failed to open database");

    if args.today {
        match engine.list_today_tasks() {
            Ok(tasks) => {
                let json = serde_json::json!(
                    tasks
                        .iter()
                        .map(|nt| {
                            serde_json::json!({
                                "id":       nt.task.id,
                                "name":     nt.task.name,
                                "due":      nt.task.due_date,
                                "project":  nt.project_name,
                                "priority": nt.task.priority,
                                "done":     nt.task.done,
                                "done_at":  nt.task.done_at,
                            })
                        })
                        .collect::<Vec<_>>()
                );
                println!("{}", json);
            }
            Err(e) => {
                eprintln!("Error: {:?}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(id) = args.mark_done {
        match engine.toggle_done_by_id(id) {
            Ok(task) => {
                let json = serde_json::json!({
                    "id":      task.id,
                    "done":    task.done,
                    "done_at": task.done_at,
                });
                println!("{}", json);
            }
            Err(e) => {
                eprintln!("Error: {:?}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    tdo_tui::run(engine).expect("Failed to run TUI");
}
