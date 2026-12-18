# NEXUS CLIENT

NEXUS CLIENT is a free and open-source desktop launcher for Minecraft Java Edition. It combines a lightweight Rust/Tauri backend with a React and TypeScript interface.

## Status

Phase 1 foundation is implemented:

- Tauri desktop application scaffold
- Dark React interface with responsive sidebar and dashboard
- Minecraft version catalog from Mojang's official launcher manifest
- Cached version catalog in SQLite for offline reuse
- Local installation configurations
- Java executable discovery on Windows
- SQLite-backed local metadata

Microsoft authentication, game downloading and launching, mod management, profiles, resource packs and performance systems are planned for subsequent phases.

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
