use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use zettledown::{Card, Document, TodoState};

/// Tools for Zettledown files: Markdown with cards, JSON metadata,
/// stateful TODOs, and wikilinks.
#[derive(Parser)]
#[command(name = "zettledown", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check files for format errors; exits non-zero if any are found
    Validate { paths: Vec<PathBuf> },
    /// List the cards in the given files
    Cards { paths: Vec<PathBuf> },
    /// List the TODOs in the given files
    Todos {
        paths: Vec<PathBuf>,
        /// Only show TODOs in this state
        #[arg(long, value_enum)]
        state: Option<StateArg>,
    },
    /// Print a fresh card with a new id and started timestamp
    New,
}

#[derive(Clone, Copy, ValueEnum)]
enum StateArg {
    Recorded,
    Started,
    Completed,
    Canceled,
}

impl From<StateArg> for TodoState {
    fn from(s: StateArg) -> Self {
        match s {
            StateArg::Recorded => TodoState::Recorded,
            StateArg::Started => TodoState::Started,
            StateArg::Completed => TodoState::Completed,
            StateArg::Canceled => TodoState::Canceled,
        }
    }
}

fn main() -> Result<ExitCode> {
    match Cli::parse().command {
        Command::Validate { paths } => validate(&load(&paths)?),
        Command::Cards { paths } => cards(&load(&paths)?),
        Command::Todos { paths, state } => todos(&load(&paths)?, state.map(Into::into)),
        Command::New => {
            print!("{}", Card::new());
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// Reads and parses every given path. Files given explicitly are always
/// included; directories are walked recursively for `.md` and `.markdown`
/// files.
fn load(paths: &[PathBuf]) -> Result<Vec<(PathBuf, Document)>> {
    let mut files = Vec::new();
    for path in paths {
        if path.is_dir() {
            walk(path, &mut files)?;
        } else {
            files.push(path.clone());
        }
    }
    files.sort();
    files
        .iter()
        .map(|path| {
            let text = std::fs::read_to_string(path)
                .with_context(|| format!("reading {}", path.display()))?;
            Ok((path.clone(), Document::parse(&text)))
        })
        .collect()
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        if path.is_dir() {
            walk(&path, out)?;
        } else if path
            .extension()
            .is_some_and(|e| e == "md" || e == "markdown")
        {
            out.push(path);
        }
    }
    Ok(())
}

fn validate(docs: &[(PathBuf, Document)]) -> Result<ExitCode> {
    let mut problems = 0;
    let mut seen_ids: HashMap<uuid::Uuid, PathBuf> = HashMap::new();

    for (path, doc) in docs {
        for issue in &doc.issues {
            println!("{}:{}: {}", path.display(), issue.line, issue.message);
            problems += 1;
        }
        for card in &doc.cards {
            if let Some(first) = seen_ids.insert(card.id, path.clone()) {
                println!(
                    "{}:{}: card id {} already used in {}",
                    path.display(),
                    card.line,
                    card.id,
                    first.display()
                );
                problems += 1;
            }
        }
    }

    let files = docs.len();
    let cards: usize = docs.iter().map(|(_, d)| d.cards.len()).sum();
    if problems == 0 {
        println!("OK: {files} file(s), {cards} card(s), no issues");
        Ok(ExitCode::SUCCESS)
    } else {
        println!("{problems} issue(s) across {files} file(s)");
        Ok(ExitCode::FAILURE)
    }
}

fn cards(docs: &[(PathBuf, Document)]) -> Result<ExitCode> {
    for (path, doc) in docs {
        for card in &doc.cards {
            println!(
                "{}  {}  ({}:{})",
                card.id,
                card.title_or_id(),
                path.display(),
                card.line
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn todos(docs: &[(PathBuf, Document)], state: Option<TodoState>) -> Result<ExitCode> {
    for (path, doc) in docs {
        for todo in doc.all_todos() {
            if state.is_none_or(|s| s == todo.state) {
                println!(
                    "{} {}  ({}:{})",
                    todo.state,
                    todo.text,
                    path.display(),
                    todo.line
                );
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
