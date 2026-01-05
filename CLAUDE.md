# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Antigravity Tools is a Tauri v2 desktop application that serves as an AI account management and API proxy system. It converts web-based AI sessions (Google/Anthropic) into standardized API interfaces, providing a local AI gateway with multi-account management, protocol conversion, and intelligent request scheduling.

**Tech Stack:**
- Frontend: React 19 + TypeScript + Vite + TailwindCSS + DaisyUI
- Backend: Rust (Tauri v2) + Axum (HTTP server) + SQLite (rusqlite)
- State Management: Zustand

## Build Commands

```bash
# Install dependencies
npm install

# Development (starts Vite dev server + Tauri)
npm run tauri dev

# Production build
npm run build          # TypeScript + Vite build (frontend only)
npm run tauri build    # Full desktop app build

# Preview production build
npm run preview
```

## Architecture

### Frontend (`src/`)

```
src/
├── pages/           # Main views (Dashboard, Accounts, ApiProxy, Settings, Monitor)
├── components/      # Reusable UI components organized by feature
│   ├── accounts/    # Account list/card components
│   ├── dashboard/   # Dashboard widgets
│   ├── proxy/       # Proxy settings components
│   ├── common/      # Shared components (modals, toggles)
│   └── layout/      # App layout (sidebar, titlebar)
├── stores/          # Zustand stores (useAccountStore, useConfigStore)
├── services/        # Frontend services (accountService, configService)
├── types/           # TypeScript type definitions
├── locales/         # i18n translations (zh/en)
└── utils/           # Utility functions
```

### Backend (`src-tauri/src/`)

```
src-tauri/src/
├── commands/        # Tauri IPC commands (mod.rs, proxy.rs, autostart.rs)
├── models/          # Data models (account, config, quota, token)
├── modules/         # Business logic modules
├── proxy/           # API proxy server (Axum-based)
│   ├── handlers/    # Request handlers for different protocols
│   ├── mappers/     # Protocol converters (OpenAI/Claude/Gemini)
│   ├── middleware/  # Auth, logging, CORS middleware
│   ├── providers/   # Upstream API providers
│   ├── upstream/    # Upstream request handling
│   ├── common/      # Shared proxy utilities
│   ├── server.rs    # Main Axum server
│   ├── token_manager.rs    # Account rotation & session management
│   ├── rate_limit.rs       # Rate limiting & quota tracking
│   └── session_manager.rs  # Session sticky & cache
└── utils/           # Shared utilities
```

### Key Proxy Architecture

The proxy converts between AI protocols:
- **OpenAI Protocol**: `/v1/chat/completions`, `/v1/completions`, `/v1/responses`
- **Claude/Anthropic Protocol**: `/v1/messages` (supports Claude Code CLI)
- **Gemini Protocol**: Native Google API format

Request flow: Client → Gateway (Axum) → Middleware → Model Router → Account Dispatcher → Protocol Mapper → Upstream API → Response Mapper → Client

### Account Management

Accounts are stored in local SQLite database. The system supports:
- OAuth 2.0 authorization flow for Google accounts
- Multi-account rotation with rate limit detection
- Session stickiness for context continuity
- Automatic failover on 429/401/403 errors

## Development Notes

### Rust Backend
- Entry point: `src-tauri/src/main.rs` → `lib.rs`
- Tauri commands exposed via `#[tauri::command]` in `commands/mod.rs`
- Proxy server runs on port 8045 by default

### Frontend-Backend Communication
- Uses Tauri's IPC invoke pattern: `invoke('command_name', { args })`
- Commands defined in `src-tauri/src/commands/`
- Frontend calls via `@tauri-apps/api`

### Logging
- Rust: Uses `tracing` with file + terminal output
- Log file: `app.log` in app data directory
- Debug mode: Set `RUST_LOG=debug` for verbose logging

### Protocol Notes
- Thinking mode (extended thinking) requires valid `thoughtSignature` from upstream
- Tool calls require JSON Schema cleaning for Gemini compatibility
- Rate limits parsed from Google API `quotaResetDelay` field
