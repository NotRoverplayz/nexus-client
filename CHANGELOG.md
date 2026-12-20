# Changelog

## Unreleased

- Added Java runtime discovery and per-installation Java selection.
- Added a repository-wide implementation gap matrix.
- Added Microsoft device-code sign-in, Minecraft account checks and secure OS credential storage.
- Added verified Vanilla game downloads, asset/library setup, Java checks and launch orchestration.
- Live authenticated launching requires Microsoft Minecraft API approval for this app registration.

## 0.1.2 — Launcher fixes

- Remove all saved Microsoft session entries when signing out.
- Report corrupt saved JVM arguments rather than silently discarding them.
- Reset the expired sign-in prompt after authentication fails so a new flow can be started.
- Keep the selected installation valid after deleting or refreshing profiles and enforce the UI's memory limit in Rust.

## 0.1.1 — Xbox sign-in compatibility

- Accept Xbox Live authentication responses that omit the optional XUID claim; require it from XSTS instead.

## 0.1.0 — Foundation

- Established the Tauri, Rust, React and TypeScript application structure.
- Added SQLite-backed installation metadata and Minecraft version catalog caching.
- Added the initial dashboard, game library, documentation, MIT license and CI workflow.
