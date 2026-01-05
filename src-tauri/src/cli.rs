use clap::{Parser, Subcommand};
use colored::Colorize;
use crate::core::service::start_proxy_server_core;
use crate::modules::config::load_app_config;
use inquire::{Select, Text, Confirm};
use crate::models::{TokenData};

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
}

pub async fn run_cli(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    match cli.command {
        Some(Commands::Start { port }) => handle_start(port).await,
        Some(Commands::Account { action }) => handle_account(action).await,
        Some(Commands::Interactive) => handle_interactive().await,
        None => {
            // Default to interactive if running CLI explicitely but no command provided?
            // Actually main.rs logic says:
            // if args.len() == 1 -> run GUI
            // else -> parse CLI
            // So if we are here, it means some args were passed or main logic chose CLI.
            // But main.rs: "if cli.command.is_some()"
            // So if None, main.rs runs GUI.
            // This branch is technically unreachable unless main.rs logic changes.
            // But let's be safe:
            handle_interactive().await
        }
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
    }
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
                            .map(|m| format!("{}: {}%", m.name, m.percentage))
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
                    acc.email.clone(),
                    acc.name.clone().unwrap_or_default(),
                    acc.id.clone(),
                    status_str,
                    quota_str
                ]);
            }
            println!("{table}");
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
            "Add Account",
            "Remove Account",
            "Start Server (Foreground)",
            "Exit"
        ];
        
        let choice = Select::new("Select action:", options).prompt();
        
        match choice {
            Ok("List Accounts") => print_accounts()?,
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
