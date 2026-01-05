use clap::{Parser, Subcommand};
use colored::Colorize;
use crate::core::service::start_proxy_server_core;
use crate::modules::config::load_app_config;
use inquire::{Select, Text, Confirm};
use crate::models::{TokenData};
use chrono::{DateTime, Utc};
use std::io::{self, Write};
use tokio::time::{interval, Duration};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};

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

// 辅助宏：在 Raw Mode 下正确打印换行
macro_rules! println_raw {
    ($($arg:tt)*) => {
        print!("{}\r\n", format!($($arg)*));
        let _ = io::stdout().flush();
    };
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
            
            enable_raw_mode()?;
            
            loop {
                tokio::select! {
                    _ = refresh_tick.tick() => {
                        let mut stdout = io::stdout();
                        write!(stdout, "\x1B[2J\x1B[1;1H")?;
                        stdout.flush()?;

                        println_raw!("{}", "=== Antigravity Server Dashboard ===".cyan().bold());
                        println_raw!("Status:   {}", "Running".green().bold());
                        println_raw!("Endpoint: {}", format!("http://127.0.0.1:{}", actual_port).white().bold());
                        println_raw!("Accounts: {}", instance.token_manager.len().to_string().yellow().bold());
                        println_raw!("Time:     {}", Utc::now().format("%Y-%m-%d %H:%M:%S").to_string().dimmed());
                        println_raw!("");

                        let accounts = crate::modules::account::list_accounts().unwrap_or_default();
                        if accounts.is_empty() {
                            println_raw!("{}", "No accounts found.".yellow());
                        } else {
                            let table = build_accounts_table(accounts);
                            // 将表格的所有 \n 替换为 \r\n 以便在 Raw Mode 下正确显示
                            println_raw!("{}", table.to_string().replace('\n', "\r\n"));
                        }

                        println_raw!("");
                        println_raw!("{}", "Controls:".bold());
                        println_raw!("  {} - Refresh Quotas | {} - Stop Server", "[r]".yellow(), "[q]".red());
                        println_raw!("");
                        print!("> \r");
                        let _ = io::stdout().flush();
                    }
                    _ = tokio::signal::ctrl_c() => break,
                    event_res = async {
                        if event::poll(Duration::from_millis(100)).unwrap_or(false) {
                            if let Event::Key(key) = event::read().unwrap() {
                                if key.kind == KeyEventKind::Press {
                                    return Some(key.code);
                                }
                            }
                        }
                        None
                    } => {
                        if let Some(code) = event_res {
                            match code {
                                KeyCode::Char('q') | KeyCode::Char('Q') => break,
                                KeyCode::Char('r') | KeyCode::Char('R') => {
                                    let _ = disable_raw_mode();
                                    println!("\nRefreshing quotas...");
                                    let _ = refresh_all_quotas_cli().await;
                                    let _ = enable_raw_mode();
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            
            let _ = disable_raw_mode();
            println!("\n{}", "Shutting down...".yellow());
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
                 println!("  URL: http://127.0.0.1:{}", config.port);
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
        let _ = io::stdout().flush();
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

fn build_accounts_table(accounts: Vec<crate::models::Account>) -> comfy_table::Table {
    let mut table = comfy_table::Table::new();
    table.load_preset(comfy_table::presets::UTF8_FULL);
    table.set_content_arrangement(comfy_table::ContentArrangement::Dynamic);
    table.set_header(vec!["Email", "Name", "Status", "Quota"]);
    
    for acc in accounts {
        let quota_str = if let Some(quota) = &acc.quota {
             if quota.models.is_empty() {
                "No models".to_string()
            } else {
                quota.models.iter()
                    .map(|m| {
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
                        
                        let line = format!("{}: {}% {}", m.name, m.percentage, reset_info);
                        if m.name.to_lowercase().contains("claude") {
                            line.magenta().to_string()
                        } else {
                            line
                        }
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

        table.add_row(vec![
            comfy_table::Cell::new(&acc.email).add_attribute(comfy_table::Attribute::Bold),
            comfy_table::Cell::new(&acc.name.clone().unwrap_or_default()),
            comfy_table::Cell::new(status_text).fg(status_color),
            comfy_table::Cell::new(quota_str),
        ]);
    }
    table
}

fn print_accounts() -> Result<(), Box<dyn std::error::Error>> {
    match crate::modules::account::list_accounts() {
        Ok(accounts) => {
            if accounts.is_empty() {
                println!("No accounts found.");
                return Ok(())
            }
            let table = build_accounts_table(accounts);
            println!("{}", table);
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