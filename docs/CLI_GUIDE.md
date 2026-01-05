# Antigravity Tools CLI & Interactive Mode Guide

**Antigravity Tools** (v3.3.15+) now features a powerful Command Line Interface (CLI) and an Interactive Terminal Mode. This allows you to run the proxy server on headless servers (Linux/VPS), manage accounts via SSH, or simply perform quick tasks without launching the full GUI.

## 🚀 Getting Started

The CLI functionality is built into the main application binary. You don't need to install a separate tool.

### Accessing the CLI

**macOS:**
```bash
/Applications/Antigravity\ Tools.app/Contents/MacOS/antigravity_tools [COMMAND]
```
*(Tip: Add this to your PATH for easier access)*

**Linux / Built from source:**
```bash
./src-tauri/target/release/antigravity_tools [COMMAND]
```

## 🛠️ Command Reference

### 1. Interactive Mode (REPL)
The easiest way to use the CLI. It provides a menu-driven interface to manage accounts and control the server.

```bash
antigravity_tools interactive
# Or simply
antigravity_tools i
```

**Features:**
*   Navigate menus using arrow keys (↑/↓).
*   **List Accounts**: View all configured accounts and their status.
*   **Add Account**: Interactively input Email, Access Token, and Refresh Token.
*   **Remove Account**: Select an account from a list to delete it.
*   **Start Server**: Launch the proxy server in the foreground.

### 2. Headless Server (`start`)
Ideal for servers or background services. Starts the API proxy without any GUI overhead.

```bash
antigravity_tools start [OPTIONS]
```

**Options:**
*   `-p, --port <PORT>`: Override the listening port (default is from config or 8045).

**Example:**
```bash
# Start on port 9090
antigravity_tools start --port 9090
```

### 3. Server Status (`status`)
Check if the proxy server is running and reachable.

```bash
antigravity_tools status
```

### 4. Account Management (`account`)
Quickly manage accounts directly from the command line.

**List Accounts:**
Displays a formatted table of all accounts, including their ID, status, and detailed model quotas.
```bash
antigravity_tools account list
```

**Refresh Quotas:**
Fetch and update the latest quota information for all accounts.
```bash
antigravity_tools account refresh
```

**Switch Active Account:**
Change the account used by the system (injects tokens into the local database).
```bash
antigravity_tools account switch
```

**Add Account (Interactive):**
```bash
antigravity_tools account add
```

**Remove Account (Interactive):**
```bash
antigravity_tools account remove
```

## ⚙️ Advanced Usage

### Running on Linux VPS (Headless)
1.  Build the binary on the server or cross-compile it.
2.  Run the start command in the background (using `nohup` or `systemd`).

```bash
# Example using nohup
nohup ./antigravity_tools start > app.log 2>&1 &
```

### Automation / Scripting
You can use the `start` command in your startup scripts (`.sh` or `.bat`) to ensure the proxy is always running.

## ❓ FAQ

**Q: What happens if I run `antigravity_tools` without arguments?**
A: It will launch the standard GUI application. The CLI mode is only activated when you provide a subcommand (like `start` or `interactive`).

**Q: Where is the configuration stored?**
A: The CLI shares the exact same database and configuration files as the GUI.
*   **Linux**: `~/.antigravity_tools/` or `~/.config/antigravity-tools/`
*   **macOS**: `~/Library/Application Support/antigravity-tools/`

**Q: Can I run the CLI and GUI at the same time?**
A: Yes, but you cannot start the **Proxy Server** in both at the same time if they use the same port. You can use the CLI to manage accounts while the GUI is open.
