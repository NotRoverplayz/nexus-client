# Feature Status

This matrix describes the implementation currently present in this repository. A section is not considered complete merely because it appears in the navigation or roadmap.

| Area | Status | Current implementation / gap |
|---|---|---|
| Desktop foundation | Implemented | Tauri 2, React/TypeScript, Rust, SQLite, responsive dark interface |
| Minecraft version catalog | Partial | Official Mojang manifest and cached catalog; per-version metadata installation is not implemented |
| Installations | Partial | Local configuration create/list/delete, memory and JVM arguments; rename, duplicate, import/export and backup are not implemented |
| Java management | Partial | Scans common platform locations and PATH, reads runtime versions, allows selecting a discovered Java executable, and checks version requirements at launch; does not install Java |
| Microsoft authentication | Partial | Device-code OAuth, Xbox/XSTS exchange, Minecraft entitlement/profile checks, refresh, and OS credential storage are implemented; end-to-end use requires Microsoft Minecraft API approval for this app registration |
| Minecraft download and launch | Partial | Vanilla versions use official metadata, SHA-1/size-verified client/libraries/assets, native extraction, Java compatibility checks, and argument-based process launch; no mod-loader support or live authenticated launch verification yet |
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

## Sign-in and launch prerequisites

NEXUS uses its own public-client registration. Microsoft account sign-in and Mojang metadata/file installation are implemented, but the complete authenticated flow has not been verified with a real Minecraft account.

Microsoft's device-code flow is documented in the [Microsoft identity platform documentation](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-device-code). Microsoft may require apps registered after May 2023 to request Minecraft API access through the [Minecraft app ID review form](https://aka.ms/mce-reviewappid); approval is external and required before Minecraft account exchange can succeed.

Only Vanilla installations can launch. The first launch downloads a large set of libraries and assets. Java must already be installed; NEXUS does not install a runtime.

## Verification policy

Update this matrix as functionality is built and tested. Keep unsupported navigation pages clearly identified as planned; never use sample records or success-shaped placeholders to imply integration.
