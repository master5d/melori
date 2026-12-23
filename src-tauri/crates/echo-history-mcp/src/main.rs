//! `echo-history-mcp [--db <path>]` — MCP server on stdin/stdout.

use echo_history_mcp::server::Server;
use echo_history_mcp::store::{resolve_db_path, DB_ENV_VAR};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
echo-history-mcp — read-only MCP server (stdio) over Echo's dictation history

USAGE: echo-history-mcp [--db <path/to/history.db>]

Database path, first match wins:
  --db <path>
  $ECHO_HISTORY_DB
  <exe dir>/Data/history.db        (Echo portable mode marker next to this binary)
  <app data dir>/lab.melori.app/history.db
";

fn main() -> ExitCode {
    let mut cli_db: Option<PathBuf> = None;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--db") => match args.next() {
                Some(p) => cli_db = Some(PathBuf::from(p)),
                None => {
                    eprintln!("--db needs a path\n\n{USAGE}");
                    return ExitCode::from(2);
                }
            },
            Some("-h" | "--help") => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            _ => {
                eprintln!("unknown argument: {}\n\n{USAGE}", arg.to_string_lossy());
                return ExitCode::from(2);
            }
        }
    }

    let env_db = std::env::var_os(DB_ENV_VAR)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from));
    let db_path = match resolve_db_path(cli_db, env_db, exe_dir.as_deref(), dirs::data_dir()) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("echo-history-mcp: {e}");
            return ExitCode::FAILURE;
        }
    };

    // A missing database is NOT fatal here: each tool call reports it, so the
    // MCP client shows a clear message instead of a dead server.
    let server = Server::new(db_path);
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if let Some(reply) = server.handle_line(&line) {
            if writeln!(stdout, "{reply}")
                .and_then(|_| stdout.flush())
                .is_err()
            {
                break;
            }
        }
    }
    ExitCode::SUCCESS
}
