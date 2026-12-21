//! Client Spotify Web API + flux OAuth 2.0 PKCE.
//!
//! Sécurité :
//! - PKCE (Proof Key for Code Exchange) : pas de client secret embarqué dans l'APK.
//! - Le verifier est généré aléatoirement (128 octets) à chaque connexion.
//! - Seuls les scopes strictement nécessaires sont demandés.
//! - Toutes les réponses JSON sont désérialisées en structs typés (pas de eval).

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const REDIRECT_URI: &str = "spotblockad://auth";
pub const AUTH_URL: &str = "https://accounts.spotify.com/authorize";
pub const TOKEN_URL: &str = "https://accounts.spotify.com/api/token";
pub const NOW_PLAYING_URL: &str = "https://api.spotify.com/v1/me/player/currently-playing";

/// IMPORTANT : à créer sur https://developer.spotify.com/dashboard
/// (app "SpotBlockAd", redirect URI = spotblockad://auth).
/// Le client ID Spotify n'est PAS un secret (app publique PKCE).
pub const CLIENT_ID: &str = "REMPLACER_PAR_CLIENT_ID_SPOTIFY";

const SCOPES: &str = "user-read-currently-playing user-read-playback-state";

pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
}

pub fn generate_pkce() -> Pkce {
    let mut bytes = [0u8; 64];
    rand::thread_rng().fill_bytes(&mut bytes);
    let verifier = URL_SAFE_NO_PAD.encode(bytes);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    Pkce { verifier, challenge }
}

pub fn auth_url(challenge: &str, state: &str) -> String {
    format!(
        "{auth}?client_id={cid}&response_type=code&redirect_uri={redir}&scope={scopes}&code_challenge_method=S256&code_challenge={challenge}&state={state}",
        auth = AUTH_URL,
        cid = CLIENT_ID,
        redir = urlencoding::encode(REDIRECT_URI),
        scopes = urlencoding::encode(SCOPES),
        challenge = challenge,
        state = state,
    )
}

mod urlencoding {
    /// Encodage percent minimaliste et strict (allowlist alphanumeric + -_.~).
    pub fn encode(input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        for b in input.bytes() {
            match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    out.push(b as char)
                }
                _ => out.push_str(&format!("%{:02X}", b)),
            }
        }
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    /// Timestamp unix d'expiration.
    pub expires_at: i64,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: i64,
}

pub async fn exchange_code(client: &reqwest::Client, code: &str, verifier: &str) -> Result<Tokens, String> {
    let params = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", REDIRECT_URI),
        ("client_id", CLIENT_ID),
        ("code_verifier", verifier),
    ];
    token_request(client, &params).await
}

pub async fn refresh(client: &reqwest::Client, refresh_token: &str) -> Result<Tokens, String> {
    let params = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
        ("client_id", CLIENT_ID),
    ];
    token_request(client, &params).await
}

async fn token_request(client: &reqwest::Client, params: &[(&str, &str)]) -> Result<Tokens, String> {
    let resp = client
        .post(TOKEN_URL)
        .form(params)
        .send()
        .await
        .map_err(|e| format!("network: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("spotify token error: HTTP {}", resp.status()));
    }
    let tr: TokenResponse = resp.json().await.map_err(|e| format!("json: {e}"))?;
    Ok(Tokens {
        access_token: tr.access_token,
        refresh_token: tr.refresh_token,
        expires_at: chrono::Utc::now().timestamp() + tr.expires_in - 60,
    })
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct NowPlaying {
    pub is_ad: bool,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub image_url: Option<String>,
    pub is_playing: bool,
}

#[derive(Debug, Deserialize)]
struct PlaybackResponse {
    currently_playing_type: Option<String>,
    is_playing: Option<bool>,
    item: Option<PlaybackItem>,
}

#[derive(Debug, Deserialize)]
struct PlaybackItem {
    name: Option<String>,
    artists: Option<Vec<NamedEntity>>,
    album: Option<AlbumEntity>,
}

#[derive(Debug, Deserialize)]
struct NamedEntity {
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AlbumEntity {
    name: Option<String>,
    images: Option<Vec<ImageEntity>>,
}

#[derive(Debug, Deserialize)]
struct ImageEntity {
    url: Option<String>,
}

/// Récupère la lecture en cours. `None` = rien ne joue / endpoint 204.
pub async fn now_playing(client: &reqwest::Client, access_token: &str) -> Result<Option<NowPlaying>, String> {
    let resp = client
        .get(NOW_PLAYING_URL)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| format!("network: {e}"))?;

    match resp.status().as_u16() {
        204 => return Ok(None),
        401 => return Err("unauthorized".into()),
        s if !(200..300).contains(&s) => return Err(format!("spotify playback error: HTTP {s}")),
        _ => {}
    }

    let body: PlaybackResponse = resp.json().await.map_err(|e| format!("json: {e}"))?;
    let is_ad = body.currently_playing_type.as_deref() == Some("ad");

    let mut np = NowPlaying {
        is_ad,
        is_playing: body.is_playing.unwrap_or(false),
        ..Default::default()
    };
    if let Some(item) = body.item {
        np.title = item.name.filter(|s| s.len() <= 500);
        np.artist = item.artists.and_then(|a| {
            let names: Vec<String> = a
                .iter()
                .filter_map(|x| x.name.clone())
                .take(10)
                .collect();
            if names.is_empty() { None } else { Some(names.join(", ")) }
        });
        if let Some(album) = item.album {
            np.album = album.name.filter(|s| s.len() <= 500);
            // Ne garder que les URLs du CDN officiel Spotify (anti-injection d'URL).
            np.image_url = album.images.and_then(|imgs| {
                imgs.into_iter()
                    .filter_map(|i| i.url)
                    .find(|u| u.starts_with("https://i.scdn.co/") && u.len() <= 512)
            });
        }
    }
    Ok(Some(np))
}
