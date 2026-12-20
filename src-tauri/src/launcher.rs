use crate::{
    auth::{self, AuthState, MICROSOFT_CLIENT_ID},
    Database, Installation, MINECRAFT_VERSION_MANIFEST,
};
use chrono::Utc;
use futures_util::{stream, StreamExt};
use reqwest::{Client, Url};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{Cursor, Read},
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};
use tauri::{Emitter, Manager, State};
use uuid::Uuid;
use zip::ZipArchive;

const LAUNCHER_NAME: &str = "NEXUS CLIENT";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchProgress {
    pub stage: String,
    pub completed: u64,
    pub total: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub process_id: u32,
    pub username: String,
}

#[derive(Debug, Deserialize)]
struct VersionManifest {
    versions: Vec<ManifestVersion>,
}

#[derive(Debug, Deserialize)]
struct ManifestVersion {
    id: String,
    url: String,
    sha1: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VersionMetadata {
    id: String,
    #[serde(default)]
    r#type: String,
    main_class: Option<String>,
    arguments: Option<serde_json::Value>,
    minecraft_arguments: Option<String>,
    downloads: VersionDownloads,
    asset_index: Option<DownloadArtifact>,
    assets: Option<String>,
    java_version: Option<JavaVersion>,
    libraries: Vec<Library>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JavaVersion {
    major_version: u32,
}

#[derive(Debug, Deserialize)]
struct VersionDownloads {
    client: Option<DownloadArtifact>,
}

#[derive(Debug, Clone, Deserialize)]
struct DownloadArtifact {
    url: String,
    sha1: String,
    size: Option<u64>,
    path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Library {
    downloads: Option<LibraryDownloads>,
    rules: Option<Vec<serde_json::Value>>,
    natives: Option<HashMap<String, String>>,
}

#[derive(Debug, Deserialize)]
struct LibraryDownloads {
    artifact: Option<DownloadArtifact>,
    classifiers: Option<HashMap<String, DownloadArtifact>>,
}

#[derive(Debug, Deserialize)]
struct AssetIndex {
    objects: HashMap<String, AssetObject>,
}

#[derive(Debug, Deserialize)]
struct AssetObject {
    hash: String,
    size: u64,
}

struct FileToDownload {
    url: String,
    relative_path: PathBuf,
    sha1: String,
    size: Option<u64>,
}

#[tauri::command]
pub async fn launch_minecraft(
    app: tauri::AppHandle,
    database: State<'_, Database>,
    auth_state: State<'_, AuthState>,
    installation_id: String,
) -> Result<LaunchResult, String> {
    let installation = load_installation(&database, &installation_id)?;
    if installation.loader != "Vanilla" {
        return Err("Only Vanilla installations can be launched currently".to_string());
    }
    Uuid::parse_str(&installation.id)
        .map_err(|_| "Installation has an invalid identifier".to_string())?;
    if installation.version.is_empty()
        || !installation.version.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-')
        })
    {
        return Err("Installation has an invalid Minecraft version identifier".to_string());
    }

    let local_data = app
        .path()
        .app_local_data_dir()
        .map_err(|error| error.to_string())?;
    let installations_directory = local_data.join("installations");
    let expected_game_directory = installations_directory.join(&installation.id);
    if Path::new(&installation.game_directory) != expected_game_directory {
        return Err("Installation directory does not match its registered location".to_string());
    }
    fs::create_dir_all(&expected_game_directory).map_err(|error| error.to_string())?;
    let canonical_installations_directory = installations_directory
        .canonicalize()
        .map_err(|error| format!("Could not resolve installations directory: {error}"))?;
    let expected_game_directory = expected_game_directory
        .canonicalize()
        .map_err(|error| format!("Could not resolve installation directory: {error}"))?;
    if !expected_game_directory.starts_with(&canonical_installations_directory) {
        return Err("Installation directory resolves outside the installations folder".to_string());
    }

    let session = auth::valid_minecraft_session(auth_state.client()).await?;
    emit_progress(&app, "Reading official version catalog", 0, 0)?;
    let client = Client::builder()
        .user_agent(concat!("NEXUS-CLIENT/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(180))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 || !is_official_url(attempt.url()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|error| format!("Could not prepare game downloads: {error}"))?;

    let manifest: VersionManifest = get_json(&client, MINECRAFT_VERSION_MANIFEST).await?;
    let manifest_version = manifest
        .versions
        .into_iter()
        .find(|version| version.id == installation.version)
        .ok_or_else(|| {
            format!(
                "Minecraft version {} is no longer in Mojang's manifest",
                installation.version
            )
        })?;
    validate_official_url(&manifest_version.url)?;

    emit_progress(&app, "Reading version metadata", 0, 0)?;
    let metadata_bytes =
        get_verified_bytes(&client, &manifest_version.url, &manifest_version.sha1, None).await?;
    let metadata: VersionMetadata = serde_json::from_slice(&metadata_bytes)
        .map_err(|error| format!("Minecraft version metadata is invalid: {error}"))?;
    if metadata.id != installation.version {
        return Err("Mojang metadata does not match the selected Minecraft version".to_string());
    }

    let storage_root = local_data.join("minecraft");
    fs::create_dir_all(&storage_root).map_err(|error| error.to_string())?;
    let storage_root = storage_root
        .canonicalize()
        .map_err(|error| format!("Could not resolve the Minecraft data directory: {error}"))?;
    let version_directory = PathBuf::from("versions").join(&metadata.id);
    let mut files = Vec::new();
    let mut classpath = Vec::new();
    let mut native_archives = Vec::new();

    let client_download = metadata.downloads.client.as_ref().ok_or_else(|| {
        "This Minecraft version does not publish a downloadable client jar".to_string()
    })?;
    let client_path = version_directory.join(format!("{}.jar", metadata.id));
    files.push(file_from_artifact(
        client_download,
        client_path.clone(),
        "Minecraft client",
    )?);
    classpath.push(storage_root.join(&client_path));

    for library in &metadata.libraries {
        if !rules_allow(library.rules.as_deref()) {
            continue;
        }
        let Some(downloads) = &library.downloads else {
            return Err("A required library is missing verified download metadata".to_string());
        };
        if let Some(artifact) = &downloads.artifact {
            let relative_path = safe_relative_path(artifact.path.as_deref().ok_or_else(|| {
                "A Minecraft library is missing its verified storage path".to_string()
            })?)?;
            files.push(file_from_artifact(
                artifact,
                relative_path.clone(),
                "Minecraft library",
            )?);
            classpath.push(storage_root.join(relative_path));
        }
        if let (Some(natives), Some(classifiers)) = (&library.natives, &downloads.classifiers) {
            if let Some(classifier_name) = native_classifier(natives) {
                if let Some(artifact) = classifiers.get(&classifier_name) {
                    let relative_path =
                        safe_relative_path(artifact.path.as_deref().ok_or_else(|| {
                            "A native library is missing its verified storage path".to_string()
                        })?)?;
                    files.push(file_from_artifact(
                        artifact,
                        relative_path.clone(),
                        "Minecraft native library",
                    )?);
                    native_archives.push(storage_root.join(relative_path));
                }
            }
        }
    }

    let asset_index = metadata
        .asset_index
        .as_ref()
        .ok_or_else(|| "Mojang did not provide an asset index for this version".to_string())?;
    let asset_index_id = metadata
        .assets
        .as_deref()
        .unwrap_or(&metadata.id)
        .to_string();
    if asset_index_id.is_empty()
        || !asset_index_id.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-')
        })
    {
        return Err("Mojang metadata contains an invalid asset index identifier".to_string());
    }
    let asset_index_path = PathBuf::from("assets")
        .join("indexes")
        .join(format!("{asset_index_id}.json"));
    files.push(file_from_artifact(
        asset_index,
        asset_index_path.clone(),
        "Minecraft asset index",
    )?);

    let files = deduplicate_files(files)?;
    download_batch(
        &app,
        &client,
        &storage_root,
        files,
        "Downloading game files",
    )
    .await?;

    let asset_index_bytes = fs::read(storage_root.join(&asset_index_path))
        .map_err(|error| format!("Could not read Minecraft asset index: {error}"))?;
    let asset_index: AssetIndex = serde_json::from_slice(&asset_index_bytes)
        .map_err(|error| format!("Minecraft asset index is invalid: {error}"))?;
    let mut assets = Vec::with_capacity(asset_index.objects.len());
    for object in asset_index.objects.values() {
        if !is_sha1(&object.hash) {
            return Err("Minecraft asset index contains an invalid checksum".to_string());
        }
        assets.push(FileToDownload {
            url: format!(
                "https://resources.download.minecraft.net/{}/{}",
                &object.hash[..2],
                object.hash
            ),
            relative_path: PathBuf::from("assets")
                .join("objects")
                .join(&object.hash[..2])
                .join(&object.hash),
            sha1: object.hash.clone(),
            size: Some(object.size),
        });
    }
    download_batch(
        &app,
        &client,
        &storage_root,
        assets,
        "Downloading game assets",
    )
    .await?;

    let native_directory = expected_game_directory.join("natives").join(&metadata.id);
    fs::create_dir_all(&native_directory).map_err(|error| error.to_string())?;
    for archive in native_archives {
        extract_native_archive(&archive, &native_directory)?;
    }

    let required_java = metadata
        .java_version
        .as_ref()
        .map(|version| version.major_version)
        .unwrap_or(8);
    let java = resolve_java(&installation, required_java)?;
    let classpath = classpath
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(if cfg!(windows) { ";" } else { ":" });

    let mut substitutions = HashMap::from([
        ("${auth_player_name}", session.account.username.clone()),
        ("${version_name}", metadata.id.clone()),
        (
            "${game_directory}",
            expected_game_directory.to_string_lossy().into_owned(),
        ),
        (
            "${assets_root}",
            storage_root.join("assets").to_string_lossy().into_owned(),
        ),
        ("${assets_index_name}", asset_index_id),
        ("${auth_uuid}", session.account.uuid.replace('-', "")),
        ("${auth_access_token}", session.access_token.clone()),
        ("${clientid}", MICROSOFT_CLIENT_ID.to_string()),
        ("${auth_xuid}", session.account.xuid.clone()),
        ("${user_type}", "msa".to_string()),
        ("${version_type}", metadata.r#type.clone()),
        (
            "${natives_directory}",
            native_directory.to_string_lossy().into_owned(),
        ),
        ("${launcher_name}", LAUNCHER_NAME.to_string()),
        ("${launcher_version}", env!("CARGO_PKG_VERSION").to_string()),
        ("${classpath}", classpath.clone()),
        (
            "${classpath_separator}",
            if cfg!(windows) { ";" } else { ":" }.to_string(),
        ),
        (
            "${library_directory}",
            storage_root
                .join("libraries")
                .to_string_lossy()
                .into_owned(),
        ),
        ("${resolution_width}", "854".to_string()),
        ("${resolution_height}", "480".to_string()),
        (
            "${auth_session}",
            format!(
                "token:{}:{}",
                session.access_token,
                session.account.uuid.replace('-', "")
            ),
        ),
        ("${user_properties}", "{}".to_string()),
    ]);

    let mut jvm_arguments = metadata_arguments(&metadata, "jvm")?;
    if jvm_arguments.is_empty() {
        jvm_arguments = metadata_arguments(&metadata, "default-user-jvm")?;
    }
    if !jvm_arguments
        .iter()
        .any(|argument| argument == "-cp" || argument == "-classpath")
    {
        jvm_arguments.extend(["-cp".to_string(), "${classpath}".to_string()]);
    }
    jvm_arguments.push(format!("-Xmx{}M", installation.memory_mb));
    jvm_arguments.extend(installation.jvm_args);

    let mut arguments = jvm_arguments
        .iter()
        .map(|argument| substitute(argument, &mut substitutions))
        .collect::<Vec<_>>();
    let main_class = metadata
        .main_class
        .as_ref()
        .ok_or_else(|| "Minecraft metadata is missing its main class".to_string())?;
    arguments.push(main_class.clone());
    arguments.extend(game_arguments(&metadata, &mut substitutions)?);

    emit_progress(&app, "Starting Minecraft", 1, 1)?;
    let log_directory = expected_game_directory.join("logs");
    fs::create_dir_all(&log_directory).map_err(|error| error.to_string())?;
    let log_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_directory.join("nexus-launcher.log"))
        .map_err(|error| format!("Could not open Minecraft log file: {error}"))?;
    let stderr = log_file
        .try_clone()
        .map_err(|error| format!("Could not prepare Minecraft log file: {error}"))?;
    let mut process = Command::new(java);
    process
        .args(arguments)
        .current_dir(&expected_game_directory)
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(stderr));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        process.creation_flags(0x08000000);
    }
    let child = process
        .spawn()
        .map_err(|error| format!("Could not start Minecraft: {error}"))?;

    let played_at = Utc::now().to_rfc3339();
    database
        .connection
        .lock()
        .map_err(|_| "Database lock unavailable")?
        .execute(
            "UPDATE installations SET last_played = ?1 WHERE id = ?2",
            params![played_at, installation.id],
        )
        .map_err(|error| {
            format!("Minecraft started, but last-played time could not be saved: {error}")
        })?;

    Ok(LaunchResult {
        process_id: child.id(),
        username: session.account.username,
    })
}

fn load_installation(database: &Database, id: &str) -> Result<Installation, String> {
    let connection = database
        .connection
        .lock()
        .map_err(|_| "Database lock unavailable")?;
    connection
        .query_row(
            "SELECT id, name, version, loader, memory_mb, game_directory, java_path,
                    jvm_args, last_played, created_at
             FROM installations WHERE id = ?1",
            params![id],
            |row| {
                let serialized_arguments: String = row.get(7)?;
                let jvm_args = serde_json::from_str(&serialized_arguments).map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(
                        7,
                        rusqlite::types::Type::Text,
                        Box::new(error),
                    )
                })?;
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
            },
        )
        .map_err(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => "Installation not found".to_string(),
            other => format!("Could not load installation: {other}"),
        })
}

async fn get_json<T: for<'de> Deserialize<'de>>(client: &Client, url: &str) -> Result<T, String> {
    validate_official_url(url)?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|error| format!("Could not download Mojang metadata: {error}"))?
        .error_for_status()
        .map_err(|error| format!("Mojang metadata request failed: {error}"))?;
    response
        .json()
        .await
        .map_err(|error| format!("Mojang metadata is invalid: {error}"))
}

async fn get_verified_bytes(
    client: &Client,
    url: &str,
    expected_sha1: &str,
    expected_size: Option<u64>,
) -> Result<Vec<u8>, String> {
    validate_official_url(url)?;
    if !is_sha1(expected_sha1) {
        return Err("Mojang metadata contains an invalid SHA-1 checksum".to_string());
    }
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|error| format!("Download request failed: {error}"))?
        .error_for_status()
        .map_err(|error| format!("Download failed: {error}"))?;
    let bytes = response
        .bytes()
        .await
        .map_err(|error| format!("Downloaded file could not be read: {error}"))?
        .to_vec();
    verify_bytes(&bytes, expected_sha1, expected_size)?;
    Ok(bytes)
}

fn file_from_artifact(
    artifact: &DownloadArtifact,
    relative_path: PathBuf,
    description: &str,
) -> Result<FileToDownload, String> {
    if !is_sha1(&artifact.sha1) {
        return Err(format!("{description} metadata has an invalid checksum"));
    }
    validate_official_url(&artifact.url)?;
    Ok(FileToDownload {
        url: artifact.url.clone(),
        relative_path,
        sha1: artifact.sha1.to_ascii_lowercase(),
        size: artifact.size,
    })
}

fn safe_relative_path(path: &str) -> Result<PathBuf, String> {
    let path = Path::new(path);
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("Minecraft metadata contains an unsafe library path".to_string());
    }
    Ok(path.to_path_buf())
}

fn validate_official_url(value: &str) -> Result<(), String> {
    let url =
        Url::parse(value).map_err(|_| "Minecraft metadata contains an invalid URL".to_string())?;
    if !is_official_url(&url) {
        return Err(
            "Minecraft downloads must use an official HTTPS Mojang or Minecraft host".to_string(),
        );
    }
    Ok(())
}

fn is_official_url(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    url.scheme() == "https"
        && ["mojang.com", "minecraft.net"]
            .iter()
            .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")))
}

fn is_sha1(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn verify_bytes(
    bytes: &[u8],
    expected_sha1: &str,
    expected_size: Option<u64>,
) -> Result<(), String> {
    if let Some(size) = expected_size {
        if bytes.len() as u64 != size {
            return Err(format!(
                "Downloaded file size mismatch: expected {size} bytes, got {}",
                bytes.len()
            ));
        }
    }
    let digest = format!("{:x}", Sha1::digest(bytes));
    if digest != expected_sha1.to_ascii_lowercase() {
        return Err("Downloaded file failed SHA-1 integrity verification".to_string());
    }
    Ok(())
}

fn deduplicate_files(files: Vec<FileToDownload>) -> Result<Vec<FileToDownload>, String> {
    let mut unique = HashMap::new();
    for file in files {
        if let Some(existing) = unique.get(&file.relative_path) {
            let existing: &FileToDownload = existing;
            if existing.sha1 != file.sha1 {
                return Err("Minecraft metadata assigns conflicting files to one path".to_string());
            }
        } else {
            unique.insert(file.relative_path.clone(), file);
        }
    }
    Ok(unique.into_values().collect())
}

async fn download_batch(
    app: &tauri::AppHandle,
    client: &Client,
    root: &Path,
    files: Vec<FileToDownload>,
    stage: &str,
) -> Result<(), String> {
    let total = files.len() as u64;
    emit_progress(app, stage, 0, total)?;
    let downloads = stream::iter(files)
        .map(|file| {
            let client = client.clone();
            let root = root.to_path_buf();
            async move { download_one(&client, &root, file).await }
        })
        .buffer_unordered(8);
    tokio::pin!(downloads);
    let mut completed = 0;
    while let Some(result) = downloads.next().await {
        result?;
        completed += 1;
        emit_progress(app, stage, completed, total)?;
    }
    Ok(())
}

async fn download_one(client: &Client, root: &Path, file: FileToDownload) -> Result<(), String> {
    let relative_path = safe_relative_path(
        file.relative_path
            .to_str()
            .ok_or_else(|| "Minecraft file path is not valid Unicode".to_string())?,
    )?;
    let target = root.join(relative_path);
    match tokio::fs::read(&target).await {
        Ok(existing) => {
            if verify_bytes(&existing, &file.sha1, file.size).is_ok() {
                return Ok(());
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(format!(
                "Could not inspect existing Minecraft file: {error}"
            ));
        }
    }
    let bytes = get_verified_bytes(client, &file.url, &file.sha1, file.size).await?;
    let parent = target
        .parent()
        .ok_or_else(|| "Minecraft download path has no parent directory".to_string())?;
    tokio::fs::create_dir_all(parent)
        .await
        .map_err(|error| format!("Could not create Minecraft download directory: {error}"))?;
    let canonical_parent = tokio::fs::canonicalize(parent)
        .await
        .map_err(|error| format!("Could not resolve Minecraft download directory: {error}"))?;
    if !canonical_parent.starts_with(root) {
        return Err("Minecraft download path resolves outside the game data directory".to_string());
    }
    let file_name = target
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| "Minecraft download path has no file name".to_string())?;
    let temporary = parent.join(format!("{file_name}.nexus-download"));
    tokio::fs::write(&temporary, bytes)
        .await
        .map_err(|error| format!("Could not write downloaded Minecraft file: {error}"))?;
    match tokio::fs::try_exists(&target).await {
        Ok(true) => tokio::fs::remove_file(&target)
            .await
            .map_err(|error| format!("Could not replace an invalid Minecraft file: {error}"))?,
        Ok(false) => {}
        Err(error) => {
            return Err(format!(
                "Could not inspect downloaded Minecraft path: {error}"
            ))
        }
    }
    tokio::fs::rename(&temporary, &target)
        .await
        .map_err(|error| format!("Could not finalize Minecraft download: {error}"))
}

fn native_classifier(natives: &HashMap<String, String>) -> Option<String> {
    let os = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        return None;
    };
    let classifier = natives.get(os)?;
    let architecture = if cfg!(target_arch = "x86") {
        "32"
    } else {
        "64"
    };
    Some(classifier.replace("${arch}", architecture))
}

fn extract_native_archive(archive_path: &Path, destination: &Path) -> Result<(), String> {
    let destination = destination
        .canonicalize()
        .map_err(|error| format!("Could not resolve native library directory: {error}"))?;
    let bytes = fs::read(archive_path)
        .map_err(|error| format!("Could not read native library archive: {error}"))?;
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|error| format!("Native library archive is invalid: {error}"))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("Could not inspect native library archive: {error}"))?;
        let Some(relative_path) = entry.enclosed_name() else {
            return Err("Native library archive contains an unsafe path".to_string());
        };
        if entry.is_dir() || relative_path.starts_with("META-INF") {
            continue;
        }
        if entry.size() > 256 * 1024 * 1024 {
            return Err("Native library archive contains an unexpectedly large entry".to_string());
        }
        if entry
            .unix_mode()
            .map(|mode| mode & 0o170000 == 0o120000)
            .unwrap_or(false)
        {
            return Err("Native library archive contains a symbolic link".to_string());
        }
        let output = destination.join(relative_path);
        let parent = output
            .parent()
            .ok_or_else(|| "Native library path has no parent directory".to_string())?;
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        if !parent
            .canonicalize()
            .map_err(|error| format!("Could not resolve native library path: {error}"))?
            .starts_with(&destination)
        {
            return Err(
                "Native library path resolves outside its extraction directory".to_string(),
            );
        }
        match fs::symlink_metadata(&output) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err("Native library extraction would overwrite a symbolic link".to_string())
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("Could not inspect extracted native file: {error}")),
        }
        let mut contents = Vec::new();
        entry
            .read_to_end(&mut contents)
            .map_err(|error| format!("Could not extract native library: {error}"))?;
        fs::write(output, contents)
            .map_err(|error| format!("Could not save native library: {error}"))?;
    }
    Ok(())
}

fn rules_allow(rules: Option<&[serde_json::Value]>) -> bool {
    let Some(rules) = rules else {
        return true;
    };
    let mut allowed = false;
    for rule in rules {
        if rule_matches(rule) {
            allowed = rule.get("action").and_then(serde_json::Value::as_str) == Some("allow");
        }
    }
    allowed
}

fn rule_matches(rule: &serde_json::Value) -> bool {
    if let Some(os) = rule.get("os") {
        if os.get("versionRange").is_some() {
            return false;
        }
        if let Some(name) = os.get("name").and_then(serde_json::Value::as_str) {
            let current_os = if cfg!(target_os = "windows") {
                "windows"
            } else if cfg!(target_os = "macos") {
                "osx"
            } else if cfg!(target_os = "linux") {
                "linux"
            } else {
                return false;
            };
            if name != current_os {
                return false;
            }
        }
        if let Some(architecture) = os.get("arch").and_then(serde_json::Value::as_str) {
            let architecture_matches = match architecture {
                "x86" => cfg!(target_arch = "x86"),
                "x86_64" => cfg!(target_arch = "x86_64"),
                "arm64" | "aarch64" => cfg!(target_arch = "aarch64"),
                other => other == std::env::consts::ARCH,
            };
            if !architecture_matches {
                return false;
            }
        }
    }
    if let Some(features) = rule.get("features").and_then(serde_json::Value::as_object) {
        if features.values().any(|value| value.as_bool() == Some(true)) {
            return false;
        }
    }
    true
}

fn metadata_arguments(metadata: &VersionMetadata, key: &str) -> Result<Vec<String>, String> {
    let Some(values) = metadata.arguments.as_ref().and_then(|value| value.get(key)) else {
        return Ok(Vec::new());
    };
    let values = values
        .as_array()
        .ok_or_else(|| format!("Minecraft {key} arguments are invalid"))?;
    let mut output = Vec::new();
    for item in values {
        if let Some(value) = item.as_str() {
            output.push(value.to_string());
            continue;
        }
        if let Some(rules) = item.get("rules").and_then(serde_json::Value::as_array) {
            if !rules_allow(Some(rules)) {
                continue;
            }
        }
        if let Some(value) = item.get("value") {
            match value {
                serde_json::Value::String(value) => output.push(value.clone()),
                serde_json::Value::Array(values) => {
                    for value in values {
                        output.push(
                            value
                                .as_str()
                                .ok_or_else(|| "Minecraft launch argument is not text".to_string())?
                                .to_string(),
                        );
                    }
                }
                _ => return Err("Minecraft launch argument has an unsupported format".to_string()),
            }
        }
    }
    Ok(output)
}

fn game_arguments(
    metadata: &VersionMetadata,
    substitutions: &mut HashMap<&'static str, String>,
) -> Result<Vec<String>, String> {
    let modern = metadata_arguments(metadata, "game")?;
    let arguments = if !modern.is_empty() {
        modern
    } else if let Some(legacy) = &metadata.minecraft_arguments {
        legacy.split_whitespace().map(str::to_owned).collect()
    } else {
        return Err("Minecraft metadata does not contain game launch arguments".to_string());
    };
    Ok(arguments
        .iter()
        .map(|argument| substitute(argument, substitutions))
        .collect())
}

fn substitute(value: &str, substitutions: &mut HashMap<&'static str, String>) -> String {
    substitutions
        .iter()
        .fold(value.to_string(), |result, (placeholder, replacement)| {
            result.replace(placeholder, replacement)
        })
}

fn resolve_java(installation: &Installation, required_major: u32) -> Result<PathBuf, String> {
    let detection = crate::runtime::detect_java_runtimes();
    let runtime = if let Some(path) = &installation.java_path {
        detection
            .runtimes
            .iter()
            .find(|runtime| runtime.path == *path)
            .ok_or_else(|| {
                "The selected Java runtime is no longer available; rescan Java runtimes".to_string()
            })?
    } else {
        detection
            .runtimes
            .iter()
            .find(|runtime| runtime.major_version >= required_major)
            .ok_or_else(|| format!("Minecraft {} requires Java {required_major} or newer; install a compatible runtime in Settings", installation.version))?
    };
    if runtime.major_version < required_major {
        return Err(format!(
            "Minecraft {} requires Java {required_major} or newer, but the selected runtime is Java {}",
            installation.version, runtime.major_version
        ));
    }
    Ok(PathBuf::from(&runtime.path))
}

fn emit_progress(
    app: &tauri::AppHandle,
    stage: &str,
    completed: u64,
    total: u64,
) -> Result<(), String> {
    app.emit(
        "launch-progress",
        LaunchProgress {
            stage: stage.to_string(),
            completed,
            total,
        },
    )
    .map_err(|error| format!("Could not report game installation progress: {error}"))
}

#[cfg(test)]
mod tests {
    use super::{
        game_arguments, metadata_arguments, rules_allow, safe_relative_path, validate_official_url,
        verify_bytes, VersionMetadata,
    };
    use serde_json::json;
    use sha1::{Digest, Sha1};
    use std::collections::HashMap;

    #[test]
    fn verifies_download_checksum_and_size() {
        let bytes = b"verified content";
        let checksum = format!("{:x}", Sha1::digest(bytes));
        assert!(verify_bytes(bytes, &checksum, Some(bytes.len() as u64)).is_ok());
        assert!(verify_bytes(bytes, &checksum, Some(1)).is_err());
        assert!(verify_bytes(bytes, &"0".repeat(40), None).is_err());
    }

    #[test]
    fn rejects_paths_that_escape_the_game_data_directory() {
        assert!(safe_relative_path("libraries/example/library.jar").is_ok());
        assert!(safe_relative_path("../outside.jar").is_err());
        assert!(safe_relative_path("C:\\outside.jar").is_err());
    }

    #[test]
    fn applies_manifest_os_and_feature_rules() {
        assert!(rules_allow(None));
        assert!(!rules_allow(Some(&[json!({
            "action": "allow",
            "os": { "name": "another-os" }
        })])));
        assert!(!rules_allow(Some(&[json!({
            "action": "allow",
            "features": { "is_demo_user": true }
        })])));
    }

    #[test]
    fn reads_current_mojang_metadata_argument_shape() {
        let metadata: VersionMetadata = serde_json::from_value(json!({
            "id": "26.4.1",
            "type": "release",
            "mainClass": "net.minecraft.client.main.Main",
            "arguments": {
                "default-user-jvm": [{"value": ["-XX:+UseZGC"]}],
                "game": ["--username", "${auth_player_name}", "--uuid", "${auth_uuid}"]
            },
            "downloads": {
                "client": {
                    "url": "https://piston-data.mojang.com/client.jar",
                    "sha1": "a".repeat(40),
                    "size": 1
                }
            },
            "assetIndex": {
                "id": "36",
                "url": "https://piston-meta.mojang.com/36.json",
                "sha1": "b".repeat(40),
                "size": 1
            },
            "assets": "36",
            "javaVersion": {"component": "java-runtime-epsilon", "majorVersion": 25},
            "libraries": []
        }))
        .unwrap();
        let mut substitutions = HashMap::from([
            ("${auth_player_name}", "Player".to_string()),
            ("${auth_uuid}", "uuid".to_string()),
        ]);
        assert_eq!(
            metadata_arguments(&metadata, "default-user-jvm").unwrap(),
            vec!["-XX:+UseZGC"]
        );
        assert_eq!(
            game_arguments(&metadata, &mut substitutions).unwrap(),
            vec!["--username", "Player", "--uuid", "uuid"]
        );
        assert_eq!(metadata.java_version.unwrap().major_version, 25);
        assert_eq!(metadata.r#type, "release");
    }

    #[test]
    fn only_accepts_https_urls_on_official_mojang_domains() {
        assert!(validate_official_url("https://libraries.minecraft.net/a.jar").is_ok());
        assert!(validate_official_url("https://piston-data.mojang.com/a.jar").is_ok());
        assert!(validate_official_url("http://libraries.minecraft.net/a.jar").is_err());
        assert!(validate_official_url("https://minecraft.net.example.org/a.jar").is_err());
    }
}
