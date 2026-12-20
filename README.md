# NEXUS CLIENT

NEXUS CLIENT is a free and open-source desktop launcher for Minecraft Java Edition. It combines a lightweight Rust/Tauri backend with a React and TypeScript interface.

## Status

The foundation, Microsoft sign-in flow, and Vanilla launch path are partially implemented:

- Tauri desktop application scaffold
- Dark React interface with responsive sidebar and dashboard
- Minecraft version catalog from Mojang's official launcher manifest
- Cached version catalog in SQLite for offline reuse
- Local installation configurations
- Java runtime discovery across PATH and standard OS installation locations
- Per-installation Java runtime selection for new and existing configurations
- SQLite-backed local metadata
- Microsoft device-code sign-in, Xbox/Minecraft account verification, and OS credential storage
- Vanilla game-file download with Mojang SHA-1/size checks, asset installation, and Java launch orchestration

**End-to-end sign-in and launch may require Microsoft to approve this newly registered app for Minecraft API access.** The current launcher supports Vanilla only; mod loaders are not implemented. See [FEATURES.md](./FEATURES.md) for current limitations.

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

NEXUS has no telemetry. Minecraft files are requested from official Mojang/Minecraft HTTPS hosts and checked against Mojang's published SHA-1 hashes and sizes. Microsoft refresh credentials and Minecraft session tokens are stored in the operating system's credential manager/keychain, not in the application database. Signing out removes NEXUS's saved credentials.

## License

Original code in this repository is licensed under the MIT License. Third-party dependency licenses are tracked in [THIRD_PARTY_LICENSES.md](./THIRD_PARTY_LICENSES.md).
