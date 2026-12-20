# DEVELOPMENT_PROGRESS

Last updated: 2026-12-20

## Phase 1 — Foundation

Status: Complete for initial foundation scope

### Completed

- Tauri 2, React, TypeScript and Rust project structure
- Premium dark responsive desktop interface
- Dashboard, Game Library and honestly documented upcoming subsystem pages
- Official Mojang Minecraft version manifest integration
- SQLite version catalog cache
- SQLite installation metadata
- Installation creation and deletion
- Memory allocation validation
- Java executable discovery
- Application icons
- MIT license and repository documentation
- Automated cross-platform build workflow

### Files added

- `package.json`, `vite.config.ts`, `tsconfig*.json`
- `src/App.tsx`, `src/main.tsx`, `src/styles.css`, `src/types.ts`
- `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`
- `src-tauri/src/lib.rs`, `src-tauri/src/commands.rs`
- `src-tauri/src/runtime.rs`
- `README.md`, `ARCHITECTURE.md`, `CONTRIBUTING.md`
- `CODE_OF_CONDUCT.md`, `SECURITY.md`, `THIRD_PARTY_LICENSES.md`
- `FEATURES.md`, `CHANGELOG.md`

### Verification

- React/TypeScript production build passed
- Rust cargo check passed
- Rust unit tests passed: 2 tests
- Dependency audit reported 0 npm vulnerabilities
- Windows desktop release build passed
- MSI and NSIS installers produced successfully
- Packaged executable startup smoke test passed and remained running

### Known issues

- At the Phase 1 baseline, Microsoft authentication and game launch were not implemented; see Phase B below.
- Phase 1 did not download Minecraft game files; Vanilla installation and launch are implemented in Phase B below.
- Upcoming subsystem pages remain honestly identified as future work
- Windows packaging should be validated on a clean machine before release

## Phase A completion summary

- Java runtime discovery, selection, and compatibility checks are implemented.
- Microsoft device-code authentication and Vanilla launch were implemented in Phase B below.
- Fabric and NeoForge integration remains future work.

## Prompt 2 — Existing ecosystem audit and Phase A

Status: Completed for repository audit and runtime-management scope

### Repository gap audit

At the end of this audit, the repository had no account flow or authenticated launcher. The remaining subsystem gaps are listed in `FEATURES.md`.

### Implemented in this increment

- Java runtime discovery from environment variables, PATH and common Windows/Linux/macOS installation locations
- Java version/vendor parsing, including legacy `1.8` version formats
- Per-installation selection and persistence of a discovered Java executable
- Updating Java runtime selection on existing installations
- Settings page with runtime scan results and explicit probe diagnostics
- Independent loading of version, installation and Java state so a failed network catalog does not hide local installations
- Disabled the misleading Play action and unimplemented mod-loader choices until those integrations exist

### Phase A launch blockers at that point (addressed in Phase B below)

At the end of Phase A, sign-in and launch were not yet implemented. Phase B adds these flows, with real account testing still gated on Microsoft app approval.

### Phase A tests

- `cargo fmt -- --check` passed.
- `cargo test` passed: 7 tests, including Java 8/modern version parsing and install-setting validation.
- `npm run build` passed.
- Windows desktop UI smoke test showed the detected Java runtimes, including Java 26 and Java 8 installations.

## Phase B — Microsoft sign-in and Vanilla launch

Status: Implemented; live account verification depends on Microsoft app approval

### Implemented

- Device-code OAuth using the NEXUS public-client ID, with pending/declined/expired/cancel handling
- Xbox Live and XSTS exchange, Minecraft ownership/profile checks, and token refresh
- Refresh and Minecraft session tokens stored through the OS credential manager/keychain
- Sign-in, sign-out, verification-code, launch, download progress, and explicit error UI
- Official Vanilla version metadata handling, bounded concurrent downloads, HTTPS host/redirect checks, and SHA-1/size verification
- Asset/library installation, safe native archive extraction, Java version checks, launch argument assembly, process spawn, and last-played updates
- Coverage for manifest argument shape, path traversal rejection, download integrity, OS rules, and official host validation

### External verification requirement

- Microsoft may require approval through the [Minecraft app ID review form](https://aka.ms/mce-reviewappid) before Xbox credentials can be exchanged for a Minecraft session.
- No authenticated live launch has been claimed or tested until that approval is granted and an eligible Minecraft account completes sign-in.

### Verification

- `cargo fmt -- --check` passed.
- `cargo test` passed: 15 tests.
- `cargo clippy --all-targets -- -D warnings` passed.
- `npm run build` passed.
- Windows MSI and NSIS bundles built successfully for version 0.1.2.
