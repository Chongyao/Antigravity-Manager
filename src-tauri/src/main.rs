// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use clap::Parser;
use antigravity_tools_lib::cli::{Cli, run_cli};

fn main() {
    // 1. Check arguments count
    // If running as standard GUI application (e.g. via double click or menu), 
    // there is usually only 1 argument (the executable path).
    // In this case, we bypass clap entirely to avoid any interference with GUI/GTK initialization.
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 1 {
        antigravity_tools_lib::run();
        return;
    }

    // 2. Try to parse CLI arguments
    let cli = Cli::parse();

    if cli.command.is_some() {
        // CLI Mode
        let rt = tokio::runtime::Runtime::new().expect("Failed to create Tokio runtime");
        if let Err(e) = rt.block_on(run_cli(cli)) {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    } else {
        // Fallback to GUI Mode (e.g. if command is None but arguments were present? Should not happen with current clap setup)
        antigravity_tools_lib::run()
    }
}
