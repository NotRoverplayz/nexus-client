# Architecture

## Desktop shell

Tauri 2 provides the native desktop shell and IPC bridge. Rust owns persistent state and system integration. React and TypeScript provide the interface.

## Frontend

- `src/App.tsx`: application navigation, Microsoft sign-in, and launch controls
- `src/styles.css`: design system and responsive layout
- `src/types.ts`: IPC-facing client types
- `src/main.tsx`: React entry point

## Rust backend

- `src-tauri/src/lib.rs`: application setup and SQLite initialization
- `src-tauri/src/commands.rs`: version catalog and installation commands
- `src-tauri/src/auth.rs`: Microsoft device-code flow, Xbox/Minecraft account exchange, OS credential storage and refresh
- `src-tauri/src/launcher.rs`: verified Vanilla downloads, Java argument assembly, native extraction and process launch
- `src-tauri/src/runtime.rs`: Java executable discovery and version parsing
- `src-tauri/tauri.conf.json`: desktop configuration and CSP
- `src-tauri/capabilities/default.json`: least-privilege IPC permissions

## Local data

SQLite stores the Minecraft version cache and installation metadata under the operating system's application-local-data directory. Installation directories and the shared Mojang asset/library cache are kept under NEXUS CLIENT's application data directory. Microsoft refresh credentials and Minecraft session tokens are kept in the platform credential store, not SQLite.

Java detection inspects executables in `JAVA_HOME`, `JDK_HOME`, `PATH` and common platform install locations by running the executable with `-version`. Launch checks the selected Minecraft version's Java requirement and uses a compatible detected runtime. NEXUS does not download Java.

## Roadmap boundaries

The current launch path supports Vanilla only. Microsoft device-code sign-in uses NEXUS CLIENT's public-client registration; no client secret is used. Newly registered app IDs may need Microsoft's Minecraft API approval before authenticated launch can be verified. Mod installation and profile switching remain future work and must share a compatibility and metadata model implemented in the backend rather than in the React layer.
