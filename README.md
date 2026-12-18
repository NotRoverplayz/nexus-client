# NEXUS CLIENT

NEXUS CLIENT is a free and open-source desktop launcher for Minecraft Java Edition. It combines a lightweight Rust/Tauri backend with a React and TypeScript interface.

## Status

The initial foundation and part of the launcher runtime management are implemented:

- Tauri desktop application scaffold
- Dark React interface with responsive sidebar and dashboard
- Minecraft version catalog from Mojang's official launcher manifest
- Cached version catalog in SQLite for offline reuse
- Local installation configurations
- Java runtime discovery across PATH and standard OS installation locations
- Per-installation Java runtime selection for new and existing configurations
- SQLite-backed local metadata

**NEXUS CLIENT cannot install or launch Minecraft yet.** Microsoft authentication, verified game-file installation and authenticated launch orchestration are not implemented. See [FEATURES.md](./FEATURES.md) for the audited status of every major subsystem.

## Development

Prerequisites:

- Rust 1.77 or newer
- Node.js 20 or newer
- Platform prerequisites for Tauri

Install and run:

```powershell
npm install
npm run tauri:dev
```

Build the frontend:

```powershell
npm run build
```

Test the Rust backend:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```

Build the desktop application:

```powershell
npm run tauri:build
```

## Privacy

The foundation has no telemetry. Minecraft version metadata is requested from Mojang's official launcher manifest. Account credentials are not requested or stored.

## License

Original code in this repository is licensed under the MIT License. Third-party dependency licenses are tracked in [THIRD_PARTY_LICENSES.md](./THIRD_PARTY_LICENSES.md).
