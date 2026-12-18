# Architecture

## Desktop shell

Tauri 2 provides the native desktop shell and IPC bridge. Rust owns persistent state and system integration. React and TypeScript provide the interface.

## Frontend

- `src/App.tsx`: application navigation and phase 1 pages
- `src/styles.css`: design system and responsive layout
- `src/types.ts`: IPC-facing client types
- `src/main.tsx`: React entry point

## Rust backend

- `src-tauri/src/lib.rs`: application setup and SQLite initialization
- `src-tauri/src/commands.rs`: version catalog and installation commands
- `src-tauri/src/runtime.rs`: Java executable discovery and version parsing
- `src-tauri/tauri.conf.json`: desktop configuration and CSP
- `src-tauri/capabilities/default.json`: least-privilege IPC permissions

## Local data

SQLite stores the Minecraft version cache and installation metadata under the operating system's application-local-data directory. Installation directories are created inside the NEXUS CLIENT application data directory.

Java detection inspects executables in `JAVA_HOME`, `JDK_HOME`, `PATH` and common platform install locations by running the executable with `-version`. Discovered executable paths can be assigned to installations. Java compatibility recommendations and runtime download/management are not implemented.

## Roadmap boundaries

Minecraft downloading, launching and authentication remain unimplemented. Microsoft sign-in must use NEXUS CLIENT's own registered OAuth application; do not reuse another launcher's client ID. Mod installation and profile switching must share a compatibility and metadata model implemented in the backend rather than in the React layer.
