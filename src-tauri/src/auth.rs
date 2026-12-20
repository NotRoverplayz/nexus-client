use chrono::Utc;
use keyring::Entry;
use reqwest::{Client, Response, StatusCode};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

pub const MICROSOFT_CLIENT_ID: &str = "34ab4933-f08e-40ee-ba06-775428905fb3";
const OAUTH_BASE: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
const OAUTH_SCOPE: &str = "XboxLive.signin offline_access";
const CREDENTIAL_SERVICE: &str = "dev.nexusclient.launcher";
const REFRESH_TOKEN_ACCOUNT: &str = "minecraft-refresh-token";
const MINECRAFT_TOKEN_ACCOUNT: &str = "minecraft-access-token";
const PROFILE_ACCOUNT: &str = "minecraft-profile";
const SESSION_ACCOUNT: &str = "minecraft-session-metadata";
static CREDENTIAL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub struct AuthState {
    client: Client,
    pending_device_code: Mutex<Option<PendingDeviceCode>>,
}

impl Default for AuthState {
    fn default() -> Self {
        Self {
            client: Client::builder()
                .timeout(Duration::from_secs(30))
                .build()
                .expect("valid HTTP client configuration"),
            pending_device_code: Mutex::new(None),
        }
    }
}

impl AuthState {
    pub fn client(&self) -> &Client {
        &self.client
    }
}

#[derive(Clone)]
struct PendingDeviceCode {
    device_code: String,
    interval: u64,
    expires_at: Instant,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCodePrompt {
    pub user_code: String,
    pub verification_uri: String,
    pub message: String,
    pub expires_in: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MinecraftAccount {
    pub username: String,
    pub uuid: String,
    pub xuid: String,
}

pub struct MinecraftSession {
    pub access_token: String,
    pub account: MinecraftAccount,
}

#[derive(Debug)]
struct StoredCredentials {
    refresh_token: String,
    minecraft_access_token: String,
    minecraft_expires_at: i64,
    account: MinecraftAccount,
}

#[derive(Debug, Serialize, Deserialize)]
struct StoredSession {
    minecraft_expires_at: i64,
}

#[derive(Debug, Deserialize)]
struct DeviceCodeResponse {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: u64,
    interval: Option<u64>,
    message: String,
}

#[derive(Debug, Deserialize)]
struct OAuthToken {
    access_token: String,
    refresh_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OAuthFailure {
    error: String,
    error_description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct XboxTokenResponse {
    token: String,
    #[serde(rename = "DisplayClaims")]
    display_claims: XboxDisplayClaims,
}

#[derive(Debug, Deserialize)]
struct XboxDisplayClaims {
    xui: Vec<XboxUserClaim>,
}

#[derive(Debug, Deserialize)]
struct XboxUserClaim {
    uhs: String,
    #[serde(default)]
    xid: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MinecraftTokenResponse {
    access_token: String,
    expires_in: u64,
}

#[derive(Debug, Deserialize)]
struct MinecraftEntitlements {
    items: Vec<MinecraftEntitlement>,
}

#[derive(Debug, Deserialize)]
struct MinecraftEntitlement {
    name: String,
}

#[derive(Debug, Deserialize)]
struct MinecraftProfile {
    id: String,
    name: String,
}

#[tauri::command]
pub async fn begin_microsoft_sign_in(
    auth: tauri::State<'_, AuthState>,
) -> Result<DeviceCodePrompt, String> {
    let response = auth
        .client
        .post(format!("{OAUTH_BASE}/devicecode"))
        .form(&[("client_id", MICROSOFT_CLIENT_ID), ("scope", OAUTH_SCOPE)])
        .send()
        .await
        .map_err(|error| format!("Could not contact Microsoft sign-in: {error}"))?;
    let device_code: DeviceCodeResponse = parse_response(response, "Microsoft sign-in").await?;

    *auth.pending_device_code.lock().await = Some(PendingDeviceCode {
        device_code: device_code.device_code,
        interval: device_code.interval.unwrap_or(5).max(1),
        expires_at: Instant::now() + Duration::from_secs(device_code.expires_in),
    });

    Ok(DeviceCodePrompt {
        user_code: device_code.user_code,
        verification_uri: device_code.verification_uri,
        message: device_code.message,
        expires_in: device_code.expires_in,
    })
}

#[tauri::command]
pub async fn complete_microsoft_sign_in(
    auth: tauri::State<'_, AuthState>,
) -> Result<MinecraftAccount, String> {
    let mut pending = auth
        .pending_device_code
        .lock()
        .await
        .clone()
        .ok_or_else(|| "Start Microsoft sign-in before completing it".to_string())?;

    let oauth_token = loop {
        if Instant::now() >= pending.expires_at {
            clear_pending(&auth).await;
            return Err("Microsoft sign-in code expired. Start sign-in again.".to_string());
        }
        tokio::time::sleep(Duration::from_secs(pending.interval)).await;
        if !has_pending(&auth).await {
            return Err("Microsoft sign-in was cancelled".to_string());
        }

        let response = auth
            .client
            .post(format!("{OAUTH_BASE}/token"))
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", MICROSOFT_CLIENT_ID),
                ("device_code", pending.device_code.as_str()),
            ])
            .send()
            .await
            .map_err(|error| format!("Could not poll Microsoft sign-in: {error}"))?;

        if response.status().is_success() {
            break response.json::<OAuthToken>().await.map_err(|error| {
                format!("Microsoft returned an invalid token response: {error}")
            })?;
        }

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|error| format!("Could not read Microsoft sign-in response: {error}"))?;
        let failure = serde_json::from_str::<OAuthFailure>(&body).ok();
        match failure.as_ref().map(|error| error.error.as_str()) {
            Some("authorization_pending") => continue,
            Some("slow_down") => {
                pending.interval = pending.interval.saturating_add(5);
                continue;
            }
            Some("authorization_declined") => {
                clear_pending(&auth).await;
                return Err("Microsoft sign-in was declined".to_string());
            }
            Some("expired_token") | Some("bad_verification_code") => {
                clear_pending(&auth).await;
                return Err(
                    "Microsoft sign-in code expired or is invalid. Start again.".to_string()
                );
            }
            _ => {
                clear_pending(&auth).await;
                return Err(format_oauth_failure(status, failure));
            }
        }
    };

    clear_pending(&auth).await;
    let (minecraft_access_token, minecraft_expires_at, account) =
        authenticate_minecraft(&auth.client, &oauth_token.access_token).await?;
    let refresh_token = oauth_token.refresh_token.ok_or_else(|| {
        "Microsoft did not return a refresh token; sign-in cannot be persisted securely".to_string()
    })?;
    if refresh_token.trim().is_empty() {
        return Err(
            "Microsoft returned an empty refresh token; sign-in cannot be persisted".to_string(),
        );
    }
    save_credentials(&StoredCredentials {
        refresh_token,
        minecraft_access_token,
        minecraft_expires_at,
        account: account.clone(),
    })?;
    Ok(account)
}

#[tauri::command]
pub async fn cancel_microsoft_sign_in(auth: tauri::State<'_, AuthState>) -> Result<(), String> {
    clear_pending(&auth).await;
    Ok(())
}

#[tauri::command]
pub fn get_minecraft_account() -> Result<Option<MinecraftAccount>, String> {
    Ok(load_credentials()?.map(|credentials| credentials.account))
}

#[tauri::command]
pub fn sign_out_minecraft() -> Result<(), String> {
    let _guard = CREDENTIAL_LOCK
        .lock()
        .map_err(|_| "Credential store lock unavailable".to_string())?;
    let mut failures = Vec::new();
    for account in [
        REFRESH_TOKEN_ACCOUNT,
        MINECRAFT_TOKEN_ACCOUNT,
        PROFILE_ACCOUNT,
        SESSION_ACCOUNT,
    ] {
        if let Err(error) = delete_credential(account) {
            failures.push(error);
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

pub async fn valid_minecraft_session(client: &Client) -> Result<MinecraftSession, String> {
    let mut credentials = load_credentials()?
        .ok_or_else(|| "Sign in with a Microsoft account before launching Minecraft".to_string())?;
    if credentials.minecraft_expires_at <= Utc::now().timestamp() + 60 {
        credentials = refresh_credentials(client, credentials).await?;
        save_credentials(&credentials)?;
    }
    Ok(MinecraftSession {
        access_token: credentials.minecraft_access_token,
        account: credentials.account,
    })
}

async fn refresh_credentials(
    client: &Client,
    current: StoredCredentials,
) -> Result<StoredCredentials, String> {
    let response = client
        .post(format!("{OAUTH_BASE}/token"))
        .form(&[
            ("client_id", MICROSOFT_CLIENT_ID),
            ("grant_type", "refresh_token"),
            ("refresh_token", current.refresh_token.as_str()),
            ("scope", OAUTH_SCOPE),
        ])
        .send()
        .await
        .map_err(|error| format!("Could not refresh Microsoft sign-in: {error}"))?;
    let oauth_token: OAuthToken = parse_response(response, "Microsoft token refresh").await?;
    let (minecraft_access_token, minecraft_expires_at, account) =
        authenticate_minecraft(client, &oauth_token.access_token).await?;
    Ok(StoredCredentials {
        refresh_token: oauth_token.refresh_token.unwrap_or(current.refresh_token),
        minecraft_access_token,
        minecraft_expires_at,
        account,
    })
}

async fn authenticate_minecraft(
    client: &Client,
    microsoft_access_token: &str,
) -> Result<(String, i64, MinecraftAccount), String> {
    let xbox_response = client
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .json(&serde_json::json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={microsoft_access_token}")
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        }))
        .send()
        .await
        .map_err(|error| format!("Could not authenticate with Xbox Live: {error}"))?;
    let xbox_token: XboxTokenResponse =
        parse_response(xbox_response, "Xbox Live authentication").await?;
    let user_hash = xbox_token
        .display_claims
        .xui
        .first()
        .map(|claim| claim.uhs.as_str())
        .ok_or_else(|| {
            "Xbox Live did not return the account identity required by Minecraft".to_string()
        })?;

    let xsts_response = client
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .json(&serde_json::json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [xbox_token.token]
            },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        }))
        .send()
        .await
        .map_err(|error| format!("Could not verify the Xbox account for Minecraft: {error}"))?;
    let xsts_token: XboxTokenResponse =
        parse_response(xsts_response, "Minecraft Xbox verification").await?;
    let xsts_claim = xsts_token.display_claims.xui.first().ok_or_else(|| {
        "Xbox verification did not return a Minecraft account identity".to_string()
    })?;
    let xsts_user_hash = xsts_claim.uhs.as_str();
    let xuid = xsts_claim
        .xid
        .as_deref()
        .filter(|xuid| !xuid.trim().is_empty())
        .ok_or_else(|| "Xbox verification did not return a Minecraft XUID".to_string())?;
    if xsts_user_hash != user_hash {
        return Err(
            "Xbox identity changed during authentication; please sign in again".to_string(),
        );
    }

    let minecraft_response = client
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&serde_json::json!({
            "identityToken": format!("XBL3.0 x={xsts_user_hash};{}", xsts_token.token)
        }))
        .send()
        .await
        .map_err(|error| format!("Could not obtain a Minecraft session: {error}"))?;
    let minecraft_token: MinecraftTokenResponse =
        parse_response(minecraft_response, "Minecraft account authentication").await?;

    let entitlement_response = client
        .get("https://api.minecraftservices.com/entitlements/mcstore")
        .bearer_auth(&minecraft_token.access_token)
        .send()
        .await
        .map_err(|error| format!("Could not verify Minecraft ownership: {error}"))?;
    let entitlements: MinecraftEntitlements =
        parse_response(entitlement_response, "Minecraft ownership check").await?;
    let owns_java_edition = entitlements.items.iter().any(|item| {
        matches!(
            item.name.as_str(),
            "game_minecraft"
                | "product_minecraft"
                | "product_game_pass_pc"
                | "product_game_pass_ultimate"
        )
    });
    if !owns_java_edition {
        return Err("This Microsoft account has no Minecraft Java Edition entitlement. Sign in with the account that owns the game.".to_string());
    }

    let profile_response = client
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&minecraft_token.access_token)
        .send()
        .await
        .map_err(|error| format!("Could not load the Minecraft profile: {error}"))?;
    let profile: MinecraftProfile =
        parse_response(profile_response, "Minecraft profile lookup").await?;
    let expires_in = i64::try_from(minecraft_token.expires_in)
        .map_err(|_| "Minecraft returned an invalid session lifetime".to_string())?;
    let expires_at = Utc::now()
        .timestamp()
        .checked_add(expires_in)
        .ok_or_else(|| "Minecraft session lifetime is out of range".to_string())?;
    Ok((
        minecraft_token.access_token,
        expires_at,
        MinecraftAccount {
            username: profile.name,
            uuid: profile.id,
            xuid: xuid.to_string(),
        },
    ))
}

async fn parse_response<T: DeserializeOwned>(
    response: Response,
    operation: &str,
) -> Result<T, String> {
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| format!("{operation} response could not be read: {error}"))?;
    if !status.is_success() {
        let failure = serde_json::from_str::<OAuthFailure>(&body).ok();
        return Err(format_service_failure(operation, status, failure, &body));
    }
    serde_json::from_str(&body)
        .map_err(|error| format!("{operation} returned invalid JSON: {error}"))
}

fn format_service_failure(
    operation: &str,
    status: StatusCode,
    failure: Option<OAuthFailure>,
    body: &str,
) -> String {
    let details = failure
        .and_then(|value| value.error_description.or(Some(value.error)))
        .unwrap_or_else(|| {
            serde_json::from_str::<serde_json::Value>(body)
                .ok()
                .and_then(|value| {
                    value
                        .get("XErr")
                        .and_then(serde_json::Value::as_u64)
                        .map(|code| format!("Xbox error code {code}"))
                        .or_else(|| {
                            value
                                .get("errorMessage")
                                .and_then(serde_json::Value::as_str)
                                .map(str::to_owned)
                        })
                })
                .unwrap_or_else(|| "the service rejected the request".to_string())
        });
    let approval_note = if operation == "Minecraft account authentication"
        && (status == StatusCode::FORBIDDEN || status == StatusCode::UNAUTHORIZED)
    {
        " Microsoft may require this app registration to be approved for Minecraft API access."
    } else {
        ""
    };
    format!("{operation} failed (HTTP {status}): {details}.{approval_note}")
}

fn format_oauth_failure(status: StatusCode, failure: Option<OAuthFailure>) -> String {
    let details = failure
        .map(|value| value.error_description.unwrap_or(value.error))
        .unwrap_or_else(|| "Microsoft rejected the sign-in request".to_string());
    format!("Microsoft sign-in failed (HTTP {status}): {details}")
}

fn credential_entry(account: &str) -> Result<Entry, String> {
    Entry::new(CREDENTIAL_SERVICE, account)
        .map_err(|error| format!("Could not access the operating-system credential store: {error}"))
}

fn save_credentials(credentials: &StoredCredentials) -> Result<(), String> {
    let session = serde_json::to_string(&StoredSession {
        minecraft_expires_at: credentials.minecraft_expires_at,
    })
    .map_err(|error| format!("Could not prepare secure session metadata: {error}"))?;
    let profile = serde_json::to_string(&credentials.account)
        .map_err(|error| format!("Could not prepare Minecraft profile metadata: {error}"))?;
    let _guard = CREDENTIAL_LOCK
        .lock()
        .map_err(|_| "Credential store lock unavailable".to_string())?;
    let result = credential_entry(REFRESH_TOKEN_ACCOUNT)
        .and_then(|entry| {
            entry
                .set_password(&credentials.refresh_token)
                .map_err(|error| error.to_string())
        })
        .and_then(|()| {
            credential_entry(MINECRAFT_TOKEN_ACCOUNT).and_then(|entry| {
                entry
                    .set_password(&credentials.minecraft_access_token)
                    .map_err(|error| error.to_string())
            })
        })
        .and_then(|()| {
            credential_entry(PROFILE_ACCOUNT).and_then(|entry| {
                entry
                    .set_password(&profile)
                    .map_err(|error| error.to_string())
            })
        })
        .and_then(|()| {
            credential_entry(SESSION_ACCOUNT).and_then(|entry| {
                entry
                    .set_password(&session)
                    .map_err(|error| error.to_string())
            })
        });
    if let Err(error) = result {
        let cleanup_errors = [
            REFRESH_TOKEN_ACCOUNT,
            MINECRAFT_TOKEN_ACCOUNT,
            PROFILE_ACCOUNT,
            SESSION_ACCOUNT,
        ]
        .iter()
        .filter_map(|account| delete_credential(account).err())
        .collect::<Vec<_>>();
        let cleanup = if cleanup_errors.is_empty() {
            String::new()
        } else {
            format!(" Cleanup also failed: {}", cleanup_errors.join("; "))
        };
        return Err(format!(
            "Could not save credentials in the operating-system credential store: {error}.{cleanup}"
        ));
    }
    Ok(())
}

fn load_credentials() -> Result<Option<StoredCredentials>, String> {
    let _guard = CREDENTIAL_LOCK
        .lock()
        .map_err(|_| "Credential store lock unavailable".to_string())?;
    let refresh_token = get_credential(REFRESH_TOKEN_ACCOUNT)?;
    let minecraft_access_token = get_credential(MINECRAFT_TOKEN_ACCOUNT)?;
    let profile = get_credential(PROFILE_ACCOUNT)?;
    let session = get_credential(SESSION_ACCOUNT)?;
    match (refresh_token, minecraft_access_token, profile, session) {
        (None, None, None, None) => Ok(None),
        (Some(refresh_token), Some(minecraft_access_token), Some(profile), Some(session)) => {
            let account = serde_json::from_str(&profile).map_err(|error| {
                format!("Saved Minecraft profile could not be decoded: {error}")
            })?;
            let session: StoredSession = serde_json::from_str(&session)
                .map_err(|error| format!("Saved session metadata could not be decoded: {error}"))?;
            Ok(Some(StoredCredentials {
                refresh_token,
                minecraft_access_token,
                minecraft_expires_at: session.minecraft_expires_at,
                account,
            }))
        }
        _ => {
            Err("Saved account credentials are incomplete; sign out and sign in again".to_string())
        }
    }
}

fn get_credential(account: &str) -> Result<Option<String>, String> {
    let entry = credential_entry(account)?;
    match entry.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(format!(
            "Could not read from the operating-system credential store: {error}"
        )),
    }
}

fn delete_credential(account: &str) -> Result<(), String> {
    match credential_entry(account)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(format!(
            "Could not remove saved credential {account}: {error}"
        )),
    }
}

async fn has_pending(auth: &AuthState) -> bool {
    auth.pending_device_code.lock().await.is_some()
}

async fn clear_pending(auth: &AuthState) {
    *auth.pending_device_code.lock().await = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xbox_authentication_claim_does_not_require_xuid() {
        let response: XboxTokenResponse = serde_json::from_str(
            r#"{"token":"xbox-token","DisplayClaims":{"xui":[{"uhs":"user-hash"}]}}"#,
        )
        .expect("Xbox authentication claims may omit xid");

        assert_eq!(response.display_claims.xui[0].uhs, "user-hash");
        assert_eq!(response.display_claims.xui[0].xid, None);
    }

    #[test]
    fn xsts_claim_retains_xuid_when_provided() {
        let response: XboxTokenResponse = serde_json::from_str(
            r#"{"token":"xsts-token","DisplayClaims":{"xui":[{"uhs":"user-hash","xid":"12345"}]}}"#,
        )
        .expect("XSTS claims should deserialize with xid");

        assert_eq!(response.display_claims.xui[0].xid.as_deref(), Some("12345"));
    }
}
