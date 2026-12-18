use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaRuntime {
    pub path: String,
    pub version: String,
    pub major_version: u32,
    pub vendor: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaDetectionResult {
    pub runtimes: Vec<JavaRuntime>,
    pub errors: Vec<String>,
}

#[tauri::command]
pub fn detect_java_runtimes() -> JavaDetectionResult {
    let candidates = candidate_paths();
    let mut runtimes = Vec::new();
    let mut errors = Vec::new();

    for path in candidates {
        match inspect_java(&path) {
            Ok(runtime) => runtimes.push(runtime),
            Err(error) => errors.push(error),
        }
    }

    runtimes.sort_by(|left, right| {
        right
            .major_version
            .cmp(&left.major_version)
            .then_with(|| left.path.cmp(&right.path))
    });

    JavaDetectionResult { runtimes, errors }
}

fn candidate_paths() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let mut seen = HashSet::new();
    let executable = if cfg!(windows) { "java.exe" } else { "java" };

    for key in ["JAVA_HOME", "JDK_HOME"] {
        if let Some(value) = std::env::var_os(key) {
            add_java_candidate(PathBuf::from(value), executable, &mut candidates, &mut seen);
        }
    }

    if let Some(path) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&path) {
            add_candidate_file(directory.join(executable), &mut candidates, &mut seen);
        }
    }

    for root in common_java_roots() {
        add_java_candidate(root.clone(), executable, &mut candidates, &mut seen);
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if cfg!(target_os = "macos") {
                add_candidate_file(
                    path.join("Contents")
                        .join("Home")
                        .join("bin")
                        .join(executable),
                    &mut candidates,
                    &mut seen,
                );
            } else {
                add_java_candidate(path, executable, &mut candidates, &mut seen);
            }
        }
    }

    candidates
}

fn add_java_candidate(
    path: PathBuf,
    executable: &str,
    candidates: &mut Vec<PathBuf>,
    seen: &mut HashSet<String>,
) {
    if path.is_file() {
        add_candidate_file(path, candidates, seen);
    } else {
        add_candidate_file(path.join("bin").join(executable), candidates, seen);
    }
}

fn add_candidate_file(path: PathBuf, candidates: &mut Vec<PathBuf>, seen: &mut HashSet<String>) {
    if !path.is_file() {
        return;
    }

    let canonical = path.canonicalize().unwrap_or(path);
    let key = canonical.to_string_lossy().to_lowercase();
    if seen.insert(key) {
        candidates.push(canonical);
    }
}

#[cfg(windows)]
fn common_java_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for variable in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Some(base) = std::env::var_os(variable) {
            let base = PathBuf::from(base);
            if variable == "LOCALAPPDATA" {
                roots.push(base.join("Programs").join("Eclipse Adoptium"));
            } else {
                for vendor in [
                    "Java",
                    "Eclipse Adoptium",
                    "Microsoft",
                    "Amazon Corretto",
                    "BellSoft",
                    "Zulu",
                ] {
                    roots.push(base.join(vendor));
                }
            }
        }
    }
    roots
}

#[cfg(target_os = "macos")]
fn common_java_roots() -> Vec<PathBuf> {
    vec![PathBuf::from("/Library/Java/JavaVirtualMachines")]
}

#[cfg(all(unix, not(target_os = "macos")))]
fn common_java_roots() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/usr/lib/jvm"),
        PathBuf::from("/usr/java"),
        PathBuf::from("/opt/java"),
    ]
}

fn inspect_java(path: &Path) -> Result<JavaRuntime, String> {
    let output = Command::new(path)
        .arg("-version")
        .output()
        .map_err(|error| format!("Could not inspect {}: {error}", path.display()))?;
    if !output.status.success() {
        return Err(format!(
            "{} exited with status {} while checking its version",
            path.display(),
            output.status
        ));
    }

    let version_output = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let (version, major_version, vendor) =
        parse_java_version(&version_output).ok_or_else(|| {
            format!(
                "Could not parse Java version reported by {}",
                path.display()
            )
        })?;

    Ok(JavaRuntime {
        path: path.to_string_lossy().into_owned(),
        version,
        major_version,
        vendor,
    })
}

fn parse_java_version(output: &str) -> Option<(String, u32, String)> {
    let line = output
        .lines()
        .find(|line| line.to_lowercase().contains("version"))?;
    let version = if let Some(start) = line.find('"') {
        let rest = &line[start + 1..];
        rest.split('"').next()?
    } else {
        let token = line.split_whitespace().find(|token| {
            token
                .chars()
                .next()
                .map(|character| character.is_ascii_digit())
                .unwrap_or(false)
        })?;
        token.trim_matches(|character: char| !character.is_ascii_alphanumeric() && character != '.')
    };

    let major = if version.starts_with("1.") {
        version.split('.').nth(1)?.parse().ok()?
    } else {
        version
            .split(|character: char| !character.is_ascii_digit())
            .find(|part| !part.is_empty())?
            .parse()
            .ok()?
    };
    let vendor = if line.to_ascii_lowercase().contains("openjdk") {
        "OpenJDK".to_string()
    } else {
        "Java".to_string()
    };

    Some((version.to_string(), major, vendor))
}

#[cfg(test)]
mod tests {
    use super::parse_java_version;

    #[test]
    fn parses_legacy_java_eight_version() {
        let parsed = parse_java_version("java version \"1.8.0_513\"\nJava(TM) SE Runtime");
        assert_eq!(
            parsed,
            Some(("1.8.0_513".to_string(), 8, "Java".to_string()))
        );
    }

    #[test]
    fn parses_modern_openjdk_version() {
        let parsed = parse_java_version("openjdk version \"21.0.5\" 2024-10-15 LTS");
        assert_eq!(
            parsed,
            Some(("21.0.5".to_string(), 21, "OpenJDK".to_string()))
        );
    }

    #[test]
    fn rejects_output_without_a_version() {
        assert_eq!(parse_java_version("not a Java runtime"), None);
    }
}
