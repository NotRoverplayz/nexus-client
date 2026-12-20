use chrono::Utc;
use rusqlite::params;
use std::fs;
use std::path::Path;
use tauri::{Manager, State};
use uuid::Uuid;

use crate::{
    CreateInstallationRequest, Database, Installation, MinecraftVersion, VersionManifest,
    MINECRAFT_VERSION_MANIFEST,
};

fn game_directory(app: &tauri::AppHandle, installation_id: &str) -> Result<String, String> {
    let base = app
        .path()
        .app_local_data_dir()
        .map_err(|error| error.to_string())?;
    let path = base.join("installations").join(installation_id);
    fs::create_dir_all(&path).map_err(|error| error.to_string())?;
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| "Installation path contains invalid Unicode".to_string())
}

#[tauri::command]
pub async fn list_minecraft_versions(
    database: State<'_, Database>,
) -> Result<Vec<MinecraftVersion>, String> {
    let fetched_manifest = match reqwest::get(MINECRAFT_VERSION_MANIFEST).await {
        Ok(response) => response.json::<VersionManifest>().await.ok(),
        Err(_) => None,
    };
    let has_network_catalog = fetched_manifest.is_some();
    let versions: Vec<MinecraftVersion> = if let Some(manifest) = fetched_manifest {
        manifest
            .versions
            .into_iter()
            .filter(|version| {
                matches!(
                    version.kind.as_str(),
                    "release" | "snapshot" | "old_beta" | "old_alpha"
                )
            })
            .map(MinecraftVersion::from_manifest)
            .collect()
    } else {
        let connection = database
            .connection
            .lock()
            .map_err(|_| "Database lock unavailable")?;
        let mut statement = connection
            .prepare(
                "SELECT id, kind, release_time FROM minecraft_versions ORDER BY release_time DESC",
            )
            .map_err(|error| error.to_string())?;
        let cached = statement
            .query_map([], |row| {
                Ok(MinecraftVersion {
                    id: row.get(0)?,
                    kind: row.get(1)?,
                    release_time: row.get(2)?,
                })
            })
            .map_err(|error| error.to_string())?;
        let cached_versions = cached
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())?;
        if cached_versions.is_empty() {
            return Err("Unable to reach Minecraft's version service and no cached version catalog is available".to_string());
        }
        cached_versions
    };

    if has_network_catalog {
        let connection = database
            .connection
            .lock()
            .map_err(|_| "Database lock unavailable")?;
        connection
            .execute("DELETE FROM minecraft_versions", [])
            .map_err(|error| error.to_string())?;
        let fetched_at = Utc::now().to_rfc3339();
        for version in &versions {
            connection
                .execute(
                    "INSERT INTO minecraft_versions (id, kind, release_time, fetched_at) VALUES (?1, ?2, ?3, ?4)",
                    params![version.id, version.kind, version.release_time, fetched_at],
                )
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(versions)
}

#[tauri::command]
pub fn list_installations(database: State<'_, Database>) -> Result<Vec<Installation>, String> {
    let connection = database
        .connection
        .lock()
        .map_err(|_| "Database lock unavailable")?;
    let mut statement = connection
        .prepare(
            "SELECT id, name, version, loader, memory_mb, game_directory, java_path,
                    jvm_args, last_played, created_at
             FROM installations ORDER BY created_at DESC",
        )
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| {
            let args_json: String = row.get(7)?;
            let jvm_args = parse_jvm_args(&args_json)?;
            Ok(Installation {
                id: row.get(0)?,
                name: row.get(1)?,
                version: row.get(2)?,
                loader: row.get(3)?,
                memory_mb: row.get(4)?,
                game_directory: row.get(5)?,
                java_path: row.get(6)?,
                jvm_args,
                last_played: row.get(8)?,
                created_at: row.get(9)?,
            })
        })
        .map_err(|error| error.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| error.to_string())
}

fn parse_jvm_args(serialized: &str) -> rusqlite::Result<Vec<String>> {
    serde_json::from_str(serialized).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(7, rusqlite::types::Type::Text, Box::new(error))
    })
}

#[tauri::command]
pub fn create_installation(
    app: tauri::AppHandle,
    database: State<'_, Database>,
    request: CreateInstallationRequest,
) -> Result<Installation, String> {
    validate_installation_request(&request)?;
    let id = Uuid::new_v4().to_string();
    let directory = game_directory(&app, &id)?;
    let created_at = Utc::now().to_rfc3339();
    let args_json = serde_json::to_string(&request.jvm_args).map_err(|error| error.to_string())?;
    let connection = database
        .connection
        .lock()
        .map_err(|_| "Database lock unavailable")?;
    connection
        .execute(
            "INSERT INTO installations (
                id, name, version, loader, memory_mb, game_directory, java_path,
                jvm_args, last_played, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, ?9)",
            params![
                id,
                request.name.trim(),
                request.version,
                request.loader,
                request.memory_mb,
                directory,
                request.java_path,
                args_json,
                created_at
            ],
        )
        .map_err(|error| error.to_string())?;
    Ok(Installation {
        id,
        name: request.name.trim().to_string(),
        version: request.version,
        loader: request.loader,
        memory_mb: request.memory_mb,
        game_directory: directory,
        java_path: request.java_path,
        jvm_args: request.jvm_args,
        last_played: None,
        created_at,
    })
}

fn validate_installation_request(request: &CreateInstallationRequest) -> Result<(), String> {
    if request.name.trim().is_empty() {
        return Err("Installation name cannot be empty".to_string());
    }
    if request.memory_mb < 1024 {
        return Err("Memory allocation must be at least 1024 MB".to_string());
    }
    if request.memory_mb > 32768 {
        return Err("Memory allocation cannot exceed 32768 MB".to_string());
    }
    if let Some(java_path) = &request.java_path {
        validate_java_path(java_path)?;
    }
    Ok(())
}

fn validate_java_path(java_path: &str) -> Result<(), String> {
    let path = Path::new(java_path);
    let expected_name = if cfg!(windows) { "java.exe" } else { "java" };
    if !path.is_file()
        || !path
            .file_name()
            .and_then(|name| name.to_str())
            .map(|name| name.eq_ignore_ascii_case(expected_name))
            .unwrap_or(false)
    {
        return Err("Selected Java path must point to an existing Java executable".to_string());
    }
    Ok(())
}

#[tauri::command]
pub fn set_installation_java(
    database: State<'_, Database>,
    id: String,
    java_path: Option<String>,
) -> Result<(), String> {
    if let Some(path) = &java_path {
        validate_java_path(path)?;
    }
    let connection = database
        .connection
        .lock()
        .map_err(|_| "Database lock unavailable")?;
    let changes = connection
        .execute(
            "UPDATE installations SET java_path = ?1 WHERE id = ?2",
            params![java_path, id],
        )
        .map_err(|error| error.to_string())?;
    if changes == 0 {
        return Err("Installation not found".to_string());
    }
    Ok(())
}

#[tauri::command]
pub fn delete_installation(database: State<'_, Database>, id: String) -> Result<(), String> {
    let connection = database
        .connection
        .lock()
        .map_err(|_| "Database lock unavailable")?;
    let changes = connection
        .execute("DELETE FROM installations WHERE id = ?1", params![id])
        .map_err(|error| error.to_string())?;
    if changes == 0 {
        return Err("Installation not found".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{parse_jvm_args, validate_installation_request, validate_java_path};
    use crate::CreateInstallationRequest;

    fn request(memory_mb: i64, java_path: Option<String>) -> CreateInstallationRequest {
        CreateInstallationRequest {
            name: "Test".to_string(),
            version: "1.21".to_string(),
            loader: "Vanilla".to_string(),
            memory_mb,
            jvm_args: Vec::new(),
            java_path,
        }
    }

    #[test]
    fn rejects_invalid_installation_settings() {
        assert!(validate_installation_request(&request(512, None)).is_err());
        assert!(validate_installation_request(&request(32769, None)).is_err());
        assert!(
            validate_installation_request(&request(4096, Some("not-java".to_string()))).is_err()
        );
    }

    #[test]
    fn accepts_valid_settings_without_an_explicit_java_path() {
        assert!(validate_installation_request(&request(4096, None)).is_ok());
    }

    #[test]
    fn rejects_nonexistent_java_executables() {
        assert!(validate_java_path("missing-java.exe").is_err());
    }

    #[test]
    fn rejects_corrupt_saved_jvm_arguments() {
        assert!(parse_jvm_args("{").is_err());
        assert_eq!(
            parse_jvm_args(r#"["-XX:+UseG1GC"]"#).unwrap(),
            vec!["-XX:+UseG1GC"]
        );
    }
}
