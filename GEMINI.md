# Antigravity Tools - GEMINI.md

## Project Overview

**Antigravity Tools** is a comprehensive desktop application designed as a local AI gateway and account manager. It acts as a bridge between various AI providers (primarily Google Gemini and Anthropic Claude) and standard API clients (OpenAI-compatible).

**Core Functionality:**
*   **Account Management:** Manages multiple AI accounts with OAuth 2.0 support, monitoring quotas and health.
*   **API Proxy:** Provides a local API server (default port 8045) that accepts OpenAI, Anthropic, and Gemini format requests and forwards them to the appropriate upstream provider using managed accounts.
*   **Smart Routing:** Implements load balancing, failover (automatic account rotation on 429/401/403 errors), and model mapping (routing generic model IDs to specific upstream models).
*   **Dashboard:** Visualizes account status, quota usage, and proxy metrics.

## Technology Stack

### Frontend (`/src`)
*   **Framework:** React 19 (TypeScript)
*   **Build Tool:** Vite
*   **Styling:** Tailwind CSS + DaisyUI
*   **State Management:** Zustand
*   **Routing:** React Router DOM
*   **Icons:** Lucide React
*   **Charts:** Recharts

### Backend (`/src-tauri`)
*   **Framework:** Tauri v2 (Rust)
*   **Web Server (Proxy):** Axum
*   **Async Runtime:** Tokio
*   **HTTP Client:** Reqwest
*   **Database:** Rusqlite (SQLite)
*   **Logging:** Tracing

## Project Structure

### Root Directory
*   `package.json`: Frontend dependencies and scripts.
*   `src-tauri/Cargo.toml`: Backend dependencies.
*   `README.md`: General user documentation.

### Frontend (`src/`)
*   `components/`: Reusable UI components.
    *   `accounts/`: Account management specific components.
    *   `dashboard/`: Dashboard widgets.
    *   `proxy/`: Proxy settings and monitoring components.
*   `pages/`: Main application views (Dashboard, Accounts, Settings, etc.).
*   `stores/`: Global state management (Zustand stores).
    *   `useAccountStore.ts`: Manages account data.
    *   `useConfigStore.ts`: Manages application configuration.
*   `services/`: Abstractions for Tauri command invocations.
*   `types/`: TypeScript type definitions.

### Backend (`src-tauri/src/`)
*   `lib.rs`: Main library entry point, initializes Tauri application.
*   `main.rs`: Binary entry point.
*   `commands/`: Tauri commands callable from the frontend.
*   `proxy/`: Core logic for the AI gateway (Axum server, request handlers, protocol mappers).
    *   This is the most critical part of the backend logic.
*   `utils/`: Utility functions.
*   `models/`: Data structures (likely matching DB schema).

## Building and Running

### Prerequisites
*   Node.js (v18+)
*   Rust (stable)
*   System dependencies for Tauri (check Tauri docs for Linux/macOS/Windows specific requirements)

### Development
1.  **Install Frontend Dependencies:**
    ```bash
    npm install
    ```
2.  **Start Development Server:**
    ```bash
    npm run tauri dev
    ```
    This command starts the Vite dev server and compiles/runs the Rust backend.

### Production Build
1.  **Build Application:**
    ```bash
    npm run tauri build
    ```
    This produces the platform-specific installer/executable (e.g., `.deb`, `.dmg`, `.msi`) in `src-tauri/target/release/bundle/`.

## Development Conventions

*   **State Management:** Use Zustand for global state. Avoid prop drilling where possible.
*   **Styling:** Use Tailwind utility classes. Use DaisyUI components for standard UI elements to maintain consistency.
*   **Async/Await:** Both frontend (JS/TS) and backend (Rust) rely heavily on async/await patterns.
*   **Tauri Commands:** All communication between frontend and backend happens via Tauri commands defined in `src-tauri/src/commands/` and invoked via `src/services/` or directly using `@tauri-apps/api`.
*   **Error Handling:** Rust backend uses `thiserror` and `anyhow`. Frontend should gracefully handle errors returned by Tauri commands.

## Key Configuration Files
*   `vite.config.ts`: Vite configuration.
*   `tailwind.config.js`: Tailwind CSS configuration.
*   `src-tauri/tauri.conf.json`: Main Tauri configuration (permissions, bundle settings, window config).
*   `src-tauri/capabilities/default.json`: Tauri permission capabilities.
