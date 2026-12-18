# Feature Status

This matrix describes the implementation currently present in this repository. A section is not considered complete merely because it appears in the navigation or roadmap.

| Area | Status | Current implementation / gap |
|---|---|---|
| Desktop foundation | Implemented | Tauri 2, React/TypeScript, Rust, SQLite, responsive dark interface |
| Minecraft version catalog | Partial | Official Mojang manifest and cached catalog; per-version metadata installation is not implemented |
| Installations | Partial | Local configuration create/list/delete, memory and JVM arguments; rename, duplicate, import/export and backup are not implemented |
| Java management | Partial | Scans common platform locations and PATH, reads runtime version, allows selecting a discovered Java executable for new configurations; no compatibility recommendation yet |
| Microsoft authentication | Not implemented | No registered NEXUS Microsoft application or token storage flow |
| Minecraft download and launch | Not implemented | No version asset/library installer, authenticated launch orchestration or game process management |
| Mod library and distribution | Not implemented | No Modrinth/CurseForge search, install, update or removal |
| Mod dependency and compatibility engine | Not implemented | No dependency resolver, conflict analysis or loader setup |
| Mod profiles and configuration adapters | Not implemented | No profile persistence or per-mod configuration APIs |
| HUD Studio and client-side features | Not implemented | No in-game Fabric mod or HUD editor |
| Accessories and cosmetics | Not implemented | No Trinkets, Accessories, Curios or cosmetic integrations |
| Performance and monitoring | Not implemented | No hardware inventory, profiles, runtime metrics or benchmark system |
| Resource packs, shaders and modpacks | Not implemented | No manager, import/export or compatibility checks |
| Multiplayer, screenshots and replay | Not implemented | No server tools, screenshot browser or replay integration |
| Crash diagnostics and backups | Not implemented | No log analysis or backup/restore flow |
| Community extension API | Not implemented | No extension manifest, permissions or execution sandbox |
| Open-source infrastructure | Partial | MIT license, contributor/security docs and cross-platform CI config; Linux/macOS jobs have not been run in this environment |

## Phase A gaps

The current build still cannot install or launch Minecraft. A legitimate launch requires official game metadata and files, a compatible Java runtime, Microsoft/Xbox/Minecraft ownership authentication, and a launch command built from the selected version metadata. Only Java discovery and selection are being implemented in this increment.

Microsoft device-code authentication requires a client ID registered for this application. NEXUS must use its own registered public-client identity; it must not borrow another launcher’s identifier. Until that is registered and the token flow is implemented, the application must not claim that login or launching works.

Microsoft's protocol requirements are documented in the [official Microsoft identity platform device-code flow documentation](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-device-code).

## Verification policy

Update this matrix as functionality is built and tested. Keep unsupported navigation pages clearly identified as planned; never use sample records or success-shaped placeholders to imply integration.
