use clap::{Parser, Subcommand};
use colored::Colorize;
use crate::core::service::start_proxy_server_core;
use crate::modules::config::load_app_config;
use inquire::{Select, Text, Confirm};
use crate::models::{TokenData};
use chrono::{DateTime, Utc};

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Start the proxy server in headless mode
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
    println!("{}", "Starting Antigravity Proxy Server...".green().bold());
    
    let mut config = match load_app_config() {
        Ok(c) => c.proxy,
        Err(e) => {
            eprintln!("{} {}", "Warning: Failed to load config, using defaults.".yellow(), e);
            crate::proxy::ProxyConfig::default()
        }
    };
    
    if let Some(p) = port {
        config.port = p;
    }
    
    match start_proxy_server_core(config.clone(), None, None).await {
        Ok((instance, _)) => {
            println!("{} http://127.0.0.1:{}", "✓ Server running at:".green(), instance.config.port);
            println!("{} {}", "✓ Active Accounts:".green(), instance.token_manager.len());
            println!("{}", "Press Ctrl+C to stop".dimmed());
            tokio::signal::ctrl_c().await?;
            println!("\n{}", "Shutting down...".yellow());
        },
        Err(e) => eprintln!("{} {}", "Error starting server:".red(), e),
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
                 // TODO: Fetch more detailed status if endpoint supports it
            } else {
                 println!("{} (Status: {})", "✗ Server returned error".red(), resp.status());
            }
        },
        Err(_) => {
             println!("{}", "✗ Server is NOT running (or not reachable)".red());
        }
    }
    Ok(())
}

async fn refresh_all_quotas_cli() -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", "Refreshing all quotas... this may take a while.".cyan());
    let mut accounts = crate::modules::account::list_accounts()?;
    
    for acc in &mut accounts {
        print!("  Refreshing {}... ", acc.email);
        use std::io::Write;
        std::io::stdout().flush()?;
        
        match crate::modules::account::fetch_quota_with_retry(acc).await {
            Ok(quota) => {
                let _ = crate::modules::account::update_account_quota(&acc.id, quota);
                println!("{}", "✓ Done".green());
            },
            Err(e) => println!("{} {}", "✗ Failed:".red(), e),
        }
    }
    println!("{}", "✓ All quotas updated.".green().bold());
    Ok(())
}

async fn switch_account_interactive() -> Result<(), Box<dyn std::error::Error>> {
    let accounts = crate::modules::account::list_accounts()?;
    if accounts.is_empty() {
        println!("{}", "No accounts found.".yellow());
        return Ok(())
    }

    let options: Vec<String> = accounts.iter()
        .map(|a| format!("{} ({})", a.email, a.id))
        .collect();

    let selection = Select::new("Select account to set as active:", options.clone()).prompt()?;
    let index = options.iter().position(|r| r == &selection).unwrap();
    let account = &accounts[index];

    println!("{}", format!("Switching to account: {}...", account.email).cyan());
    match crate::modules::account::switch_account(&account.id).await {
        Ok(_) => println!("{}", "✓ Account switched successfully!".green().bold()),
        Err(e) => eprintln!("{} {}", "Error switching account:".red(), e),
    }
    Ok(())
}

fn print_accounts() -> Result<(), Box<dyn std::error::Error>> {
    match crate::modules::account::list_accounts() {
        Ok(accounts) => {
            if accounts.is_empty() {
                println!("{}", "No accounts found.".yellow());
                return Ok(())
            }

            let mut table = comfy_table::Table::new();
            table.load_preset(comfy_table::presets::UTF8_FULL);
            table.set_header(vec!["Email", "Name", "ID", "Status", "Quota"]);
            
            for acc in accounts {
                let quota_str = if let Some(quota) = &acc.quota {
                     if quota.models.is_empty() {
                        "No models".dimmed().to_string()
                    } else {
                        quota.models.iter()
                            .map(|m| {
                                let reset_info = if let Ok(parsed_time) = DateTime::parse_from_rfc3339(&m.reset_time) {
                                    let now = Utc::now();
                                    let diff = parsed_time.with_timezone(&Utc) - now;
                                    if diff.num_seconds() > 0 {
                                        let hours = diff.num_hours();
                                        let minutes = diff.num_minutes() % 60;
                                        format!("(in {}h {}m)", hours, minutes).yellow()
                                    } else {
                                        "".to_string().normal()
                                    }
                                } else {
                                    "".to_string().normal()
                                };
                                
                                format!("{}: {}% {}", m.name.cyan(), m.percentage, reset_info)
                            })
                            .collect::<Vec<_>>()
                            .join("\n")
                    }
                } else {
                    "N/A".dimmed().to_string()
                };

                let status_str = if acc.disabled {
                    "Disabled".red().to_string()
                } else if acc.proxy_disabled {
                    "Proxy Off".yellow().to_string()
                } else {
                    "Active".green().to_string()
                };

                table.add_row(vec![
                    comfy_table::Cell::new(&acc.email).add_attribute(comfy_table::Attribute::Bold),
                    comfy_table::Cell::new(&acc.name.clone().unwrap_or_default()),
                    comfy_table::Cell::new(&acc.id).fg(comfy_table::Color::DarkGrey),
                    comfy_table::Cell::new(status_str),
                    comfy_table::Cell::new(quota_str)
                ]);
            }
            println!("{{table}}");
        },
        Err(e) => eprintln!("{} {}", "Error listing accounts:".red(), e),
    }
    Ok(())
}

fn add_account_interactive() -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", "Adding new account...".cyan());
    
    let email = Text::new("Email:").prompt()?;
    let access_token = Text::new("Access Token:").prompt()?;
    let refresh_token = Text::new("Refresh Token:").prompt()?;
    
    let token = TokenData::new(
        access_token,
        refresh_token,
        3600, // Default expiry
        Some(email.clone()),
        None, // No project_id initially
        None, // No session_id
    );
    
    match crate::modules::account::add_account(email.clone(), None, token) {
        Ok(_) => println!("{}", format!("✓ Account {} added successfully!", email).green()),
        Err(e) => eprintln!("{} {}", "Error adding account:".red(), e),
    }
    Ok(())
}

fn remove_account_interactive() -> Result<(), Box<dyn std::error::Error>> {
    let accounts = crate::modules::account::list_accounts()?;
    if accounts.is_empty() {
        println!("{}", "No accounts to remove.".yellow());
        return Ok(())
    }
    
    let options: Vec<String> = accounts.iter()
        .map(|a| format!("{} ({})", a.email, a.id))
        .collect();
        
    let selection = Select::new("Select account to remove:", options.clone()).prompt()?;
    
    // Find ID from selection
    let index = options.iter().position(|r| r == &selection).unwrap();
    let account = &accounts[index];
    
    if Confirm::new(&format!("Are you sure you want to remove {}?", account.email))
        .with_default(false)
        .prompt()? 
    {
        match crate::modules::account::delete_account(&account.id) {
            Ok(_) => println!("{}", "✓ Account removed.".green()),
            Err(e) => eprintln!("{} {}", "Error removing account:".red(), e),
        }
    }
    
    Ok(())
}

async fn handle_interactive() -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", "Antigravity Interactive Shell".cyan().bold());
    println!("{}", "Type 'help' for commands, 'exit' to quit.".dimmed());
    
    loop {
        let options = vec![
            "List Accounts",
            "Refresh All Quotas",
            "Switch Active Account",
            "Check Server Status",
            "Add Account",
            "Remove Account",
            "Start Server (Foreground)",
            "Exit"
        ];
        
        let choice = Select::new("Select action:", options).prompt();
        
        match choice {
            Ok("List Accounts") => print_accounts()?,
            Ok("Refresh All Quotas") => refresh_all_quotas_cli().await?,
            Ok("Switch Active Account") => switch_account_interactive().await?,
            Ok("Check Server Status") => handle_status().await?,
            Ok("Add Account") => add_account_interactive()?,
            Ok("Remove Account") => remove_account_interactive()?,
            Ok("Start Server (Foreground)") => {
                if let Err(e) = handle_start(None).await {
                    eprintln!("Server error: {}", e);
                }
            },
            Ok("Exit") | Err(_) => {
                println!("Bye!");
                break;
            },
            _ => {} // Should not happen
        }
        println!(); // Spacer
    }
    Ok(())
}