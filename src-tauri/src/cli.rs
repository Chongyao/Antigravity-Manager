use clap::{Parser, Subcommand};
use colored::Colorize;
use crate::core::service::start_proxy_server_core;
use crate::modules::config::load_app_config;
use inquire::{Select, Text, Confirm};
use crate::models::{TokenData};
use chrono::{DateTime, Utc};
use std::io::{self, Write};
use tokio::io::AsyncReadExt;
use tokio::time::{interval, Duration};

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Start the proxy server in headless mode with a live dashboard
    Start {
        /// Port to listen on (overrides config)
        #[arg(short, long)]
        port: Option<u16>,
    },
    /// Manage accounts
    Account {
        #[command(subcommand)]
        action: AccountAction,
    },
    /// Show server status (connects to running server)
    Status,
    /// Interactive mode (REPL)
    Interactive,
}

#[derive(Subcommand)]
pub enum AccountAction {
    /// List all accounts
    List,
    /// Add a new account manually
    Add,
    /// Remove an account
    Remove,
    /// Refresh quotas for all accounts
    Refresh,
    /// Switch the active system account
    Switch,
}

pub async fn run_cli(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    match cli.command {
        Some(Commands::Start { port }) => handle_start(port).await,
        Some(Commands::Account { action }) => handle_account(action).await,
        Some(Commands::Status) => handle_status().await,
        Some(Commands::Interactive) => handle_interactive().await,
        None => handle_interactive().await,
    }
}

async fn handle_start(port: Option<u16>) -> Result<(), Box<dyn std::error::Error>> {
    let mut config = match load_app_config() {
        Ok(c) => c.proxy,
        Err(e) => {
            eprintln!("Warning: Failed to load config, using defaults. {}", e);
            crate::proxy::ProxyConfig::default()
        }
    };
    
    if let Some(p) = port {
        config.port = p;
    }

    println!("{}", "Starting Antigravity Proxy Server...".green().bold());
    
    match start_proxy_server_core(config.clone(), None, None).await {
        Ok((instance, _)) => {
            let actual_port = instance.config.port;
            let mut refresh_tick = interval(Duration::from_secs(1));
            
            loop {
                let mut buffer = [0; 1];
                let mut reader = tokio::io::stdin();
                
                tokio::select! {
                    _ = refresh_tick.tick() => {
                        // Clear screen and redraw
                        print!("\x1B[2J\x1B[1;1H"); 
                        io::stdout().flush()?;

                        println!("{}", "=== Antigravity Server Dashboard ===".cyan().bold());
                        println!("Status: Running on port {}", actual_port.to_string().green());
                        println!("Time:   {}", Utc::now().format("%Y-%m-%d %H:%M:%S").to_string().white().bold());
                        println!();

                        if let Err(e) = print_accounts() {
                            println!("Error displaying accounts: {}", e);
                        }

                        println!();
                        println!("{}", "Controls:".bold());
                        println!("  {} - Refresh Quotas | {} - Stop Server | {} - Force Redraw", "[r]".yellow(), "[q]".red(), "[c]".blue());
                        println!();
                        print!("> ");
                        io::stdout().flush()?;
                    }
                    _ = tokio::signal::ctrl_c() => {
                        println!("\nShutting down...");
                        break;
                    }
                    read_res = reader.read(&mut buffer) => {
                        if let Ok(1) = read_res {
                            match buffer[0] {
                                b'q' | b'Q' => break,
                                b'r' | b'R' => {
                                    println!("\nRefreshing quotas...");
                                    if let Err(e) = refresh_all_quotas_cli().await {
                                        println!("Refresh failed: {}", e);
                                    }
                                }
                                b'c' | b'C' => {
                                    // Loop will tick and redraw
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        },
        Err(e) => eprintln!("Error starting server: {}", e),
    }
    Ok(())
}

async fn handle_account(action: AccountAction) -> Result<(), Box<dyn std::error::Error>> {
    match action {
        AccountAction::List => print_accounts(),
        AccountAction::Add => add_account_interactive(),
        AccountAction::Remove => remove_account_interactive(),
        AccountAction::Refresh => refresh_all_quotas_cli().await,
        AccountAction::Switch => switch_account_interactive().await,
    }
}

async fn handle_status() -> Result<(), Box<dyn std::error::Error>> {
    let config = load_app_config()?.proxy;
    let url = format!("http://127.0.0.1:{}/healthz", config.port);
    
    match reqwest::get(&url).await {
        Ok(resp) => {
            if resp.status().is_success() {
                 println!("{}", "✓ Server is running".green().bold());
                 println!("  URL: {}", url.replace("/healthz", ""));
            } else {
                 println!("{} (Status: {})", "✗ Server returned error".red(), resp.status());
            }
        },
        Err(_) => {
             println!("{} (or not reachable)", "✗ Server is NOT running".red());
        }
    }
    Ok(())
}

async fn refresh_all_quotas_cli() -> Result<(), Box<dyn std::error::Error>> {
    let mut accounts = crate::modules::account::list_accounts()?;
    for acc in &mut accounts {
        print!("  Refreshing {}... ", acc.email);
        io::stdout().flush()?;
        match crate::modules::account::fetch_quota_with_retry(acc).await {
            Ok(quota) => {
                let _ = crate::modules::account::update_account_quota(&acc.id, quota);
                println!("✓");
            },
            Err(e) => println!("✗ ({})", e),
        }
    }
    Ok(())
}

async fn switch_account_interactive() -> Result<(), Box<dyn std::error::Error>> {
    let accounts = crate::modules::account::list_accounts()?;
    if accounts.is_empty() {
        println!("No accounts found.");
        return Ok(())
    }
    let options: Vec<String> = accounts.iter().map(|a| format!("{} ({})", a.email, a.id)).collect();
    let selection = Select::new("Select active account:", options).prompt()?;
    let index = accounts.iter().position(|a| format!("{} ({})", a.email, a.id) == selection).unwrap();
    let account = &accounts[index];
    match crate::modules::account::switch_account(&account.id).await {
        Ok(_) => println!("{} Account switched!", "✓".green().bold()),
        Err(e) => eprintln!("Error: {}", e),
    }
    Ok(())
}

fn print_accounts() -> Result<(), Box<dyn std::error::Error>> {
    match crate::modules::account::list_accounts() {
        Ok(accounts) => {
            if accounts.is_empty() {
                println!("No accounts found.");
                return Ok(())
            }

            let mut table = comfy_table::Table::new();
            table.load_preset(comfy_table::presets::UTF8_FULL);
            table.set_content_arrangement(comfy_table::ContentArrangement::Dynamic);
            table.set_header(vec!["Email", "Name", "ID", "Status", "Quota"]);
            
            for acc in accounts {
                let is_claude_account = acc.email.to_lowercase().contains("claude");
                let mut contains_claude_model = false;

                let quota_str = if let Some(quota) = &acc.quota {
                     if quota.models.is_empty() {
                        "No models".to_string()
                    } else {
                        quota.models.iter()
                            .map(|m| {
                                if m.name.to_lowercase().contains("claude") {
                                    contains_claude_model = true;
                                }
                                let reset_info = if let Ok(parsed_time) = DateTime::parse_from_rfc3339(&m.reset_time) {
                                    let now = Utc::now();
                                    let diff = parsed_time.with_timezone(&Utc) - now;
                                    if diff.num_seconds() > 0 {
                                        format!("(in {}h {}m)", diff.num_hours(), diff.num_minutes() % 60)
                                    } else {
                                        "(Ready)".to_string()
                                    }
                                } else {
                                    "".to_string()
                                };
                                format!("{}: {}% {}", m.name, m.percentage, reset_info)
                            })
                            .collect::<Vec<_>>()
                            .join("\n")
                    }
                } else {
                    "N/A".to_string()
                };

                let (status_text, status_color) = if acc.disabled {
                    ("Disabled", comfy_table::Color::Red)
                } else if acc.proxy_disabled {
                    ("Proxy Off", comfy_table::Color::Yellow)
                } else {
                    ("Active", comfy_table::Color::Green)
                };

                let highlight_claude = is_claude_account || contains_claude_model;
                let email_color = if highlight_claude { Some(comfy_table::Color::Magenta) } else { None };
                let quota_color = if highlight_claude { Some(comfy_table::Color::Magenta) } else { None };

                let mut email_cell = comfy_table::Cell::new(&acc.email).add_attribute(comfy_table::Attribute::Bold);
                if let Some(c) = email_color { email_cell = email_cell.fg(c); }

                let mut quota_cell = comfy_table::Cell::new(quota_str);
                if let Some(c) = quota_color { quota_cell = quota_cell.fg(c); }

                table.add_row(vec![
                    email_cell,
                    comfy_table::Cell::new(&acc.name.clone().unwrap_or_default()),
                    comfy_table::Cell::new(&acc.id).fg(comfy_table::Color::DarkGrey),
                    comfy_table::Cell::new(status_text).fg(status_color),
                    quota_cell,
                ]);
            }
            println!("{table}");
        },
        Err(e) => eprintln!("Error: {}", e),
    }
    Ok(())
}

fn add_account_interactive() -> Result<(), Box<dyn std::error::Error>> {
    let email = Text::new("Email:").prompt()?;
    let access_token = Text::new("Access Token:").prompt()?;
    let refresh_token = Text::new("Refresh Token:").prompt()?;
    let token = TokenData::new(access_token, refresh_token, 3600, Some(email.clone()), None, None);
    match crate::modules::account::add_account(email.clone(), None, token) {
        Ok(_) => println!("✓ Account added!"),
        Err(e) => eprintln!("Error: {}", e),
    }
    Ok(())
}

fn remove_account_interactive() -> Result<(), Box<dyn std::error::Error>> {
    let accounts = crate::modules::account::list_accounts()?;
    if accounts.is_empty() { return Ok(()) }
    let options: Vec<String> = accounts.iter().map(|a| format!("{} ({})", a.email, a.id)).collect();
    let selection = Select::new("Select account to remove:", options).prompt()?;
    let index = accounts.iter().position(|a| format!("{} ({})", a.email, a.id) == selection).unwrap();
    if Confirm::new(&format!("Remove {}?", accounts[index].email)).with_default(false).prompt()? {
        let _ = crate::modules::account::delete_account(&accounts[index].id);
        println!("✓ Removed");
    }
    Ok(())
}

async fn handle_interactive() -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", "Antigravity Interactive Shell".cyan().bold());
    loop {
        let options = vec!["List Accounts", "Refresh All Quotas", "Switch Active Account", "Check Server Status", "Add Account", "Remove Account", "Start Server (Dashboard)", "Exit"];
        let choice = Select::new("Select action:", options).prompt();
        match choice {
            Ok("List Accounts") => print_accounts()?,
            Ok("Refresh All Quotas") => refresh_all_quotas_cli().await?,
            Ok("Switch Active Account") => switch_account_interactive().await?,
            Ok("Check Server Status") => handle_status().await?,
            Ok("Add Account") => add_account_interactive()?,
            Ok("Remove Account") => remove_account_interactive()?,
            Ok("Start Server (Dashboard)") => handle_start(None).await?,
            Ok("Exit") | Err(_) => break,
            _ => {}
        }
    }
    Ok(())
}
