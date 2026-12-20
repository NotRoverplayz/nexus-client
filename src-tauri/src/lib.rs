use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::Manager;

mod auth;
mod commands;
mod launcher;
mod runtime;

const MINECRAFT_VERSION_MANIFEST: &str =
    "https://launchermeta.mojang.com/mc/game/version_manifest_v2.json";

pub struct Database {
    connection: Mutex<Connection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MinecraftVersion {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub release_time: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ManifestVersion {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(rename = "releaseTime")]
    release_time: String,
}

#[derive(Debug, Clone, Deserialize)]
struct VersionManifest {
    versions: Vec<ManifestVersion>,
}

impl MinecraftVersion {
    fn from_manifest(value: ManifestVersion) -> Self {
        Self {
            id: value.id,
            kind: value.kind,
            release_time: value.release_time,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Installation {
    pub id: String,
    pub name: String,
    pub version: String,
    pub loader: String,
    pub memory_mb: i64,
    pub game_directory: String,
    pub java_path: Option<String>,
    pub jvm_args: Vec<String>,
    pub last_played: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateInstallationRequest {
    pub name: String,
    pub version: String,
    pub loader: String,
    pub memory_mb: i64,
    pub jvm_args: Vec<String>,
    pub java_path: Option<String>,
}

fn initialize_database(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS minecraft_versions (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL,
            release_time TEXT NOT NULL,
            fetched_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS installations (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            version TEXT NOT NULL,
            loader TEXT NOT NULL,
            memory_mb INTEGER NOT NULL CHECK (memory_mb >= 1024),
            game_directory TEXT NOT NULL,
            java_path TEXT,
            jvm_args TEXT NOT NULL,
            last_played TEXT,
            created_at TEXT NOT NULL
        );",
    )
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_local_data_dir()
                .map_err(|error| error.to_string())?;
            std::fs::create_dir_all(&data_dir).map_err(|error| error.to_string())?;
            let database_path = data_dir.join("nexus.db");
            let connection = Connection::open(database_path).map_err(|error| error.to_string())?;
            initialize_database(&connection).map_err(|error| error.to_string())?;
            app.manage(Database {
                connection: Mutex::new(connection),
            });
            app.manage(auth::AuthState::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            auth::begin_microsoft_sign_in,
            auth::complete_microsoft_sign_in,
            auth::cancel_microsoft_sign_in,
            auth::get_minecraft_account,
            auth::sign_out_minecraft,
            launcher::launch_minecraft,
            commands::list_minecraft_versions,
            commands::list_installations,
            commands::create_installation,
            commands::delete_installation,
            commands::set_installation_java,
            runtime::detect_java_runtimes
        ])
        .run(tauri::generate_context!())
        .expect("error while running NEXUS CLIENT");
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn initializes_required_database_tables() {
        let connection = Connection::open_in_memory().unwrap();
        initialize_database(&connection).unwrap();

        let tables: Vec<String> = connection
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();

        assert!(tables.iter().any(|name| name == "minecraft_versions"));
        assert!(tables.iter().any(|name| name == "installations"));
    }
}
