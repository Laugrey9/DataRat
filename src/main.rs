// DataRat - Blazing fast terminal data analysis tool
use clap::Parser;
use std::path::PathBuf;
use anyhow::Result;
use crossterm::{
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    Terminal,
};

mod app;
mod data;
mod ui;
mod handler;
mod filters;
mod query;

use app::App;

/// DataRat CLI arguments
#[derive(Parser)]
#[command(name = "DataRat")]
#[command(version = "0.1.0")]
#[command(about = "Blazing fast terminal data analysis", long_about = None)]
struct Cli {
    /// Path to data file (CSV, Parquet, JSON, JSONL)
    file: PathBuf,

    /// Enable debug mode
    #[arg(short, long)]
    debug: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize application state
    let mut app = App::new(cli.file.clone());

    // Load data BEFORE setting up terminal
    // This way if there's an error, we don't mess up the terminal
    if let Err(e) = app.load_data() {
        eprintln!("Error loading file '{}': {}", cli.file.display(), e);
        eprintln!("\nSupported formats: CSV, Parquet, JSON, JSONL");
        std::process::exit(1);
    }

    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen)?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Run the main loop
    let res = run_app(&mut terminal, &mut app);

    // Cleanup terminal (always executed even if error occurred)
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;

    // Print error if any
    if let Err(e) = res {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }

    Ok(())
}

/// Main application loop
fn run_app<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
) -> Result<()> {
    loop {
        // Render UI (delegated to ui module)
        terminal.draw(|f| {
            ui::render(f, app);
        })?;

        // Handle events (delegated to handler module)
        handler::handle_events(app)?;

        // Check quit flag
        if app.should_quit {
            break;
        }
    }

    Ok(())
}
