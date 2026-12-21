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
pub const DEFAULT_CLIENT_ID: &str = "";

/// Client ID compilé (optionnel). L'utilisateur peut aussi le saisir
/// directement dans l'app — il sera prioritaire sur cette constante.

const SCOPES: &str = "user-read-currently-playing user-read-playback-state user-modify-playback-state playlist-read-private playlist-read-collaborative user-library-read";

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

pub fn auth_url(client_id: &str, challenge: &str, state: &str) -> String {
    format!(
        "{auth}?client_id={cid}&response_type=code&redirect_uri={redir}&scope={scopes}&code_challenge_method=S256&code_challenge={challenge}&state={state}",
        auth = AUTH_URL,
        cid = client_id,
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

pub async fn exchange_code(client: &reqwest::Client, client_id: &str, code: &str, verifier: &str) -> Result<Tokens, String> {
    let params = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", REDIRECT_URI),
        ("client_id", client_id),
        ("code_verifier", verifier),
    ];
    token_request(client, &params).await
}

pub async fn refresh(client: &reqwest::Client, client_id: &str, refresh_token: &str) -> Result<Tokens, String> {
    let params = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
        ("client_id", client_id),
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
    pub progress_ms: Option<u64>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct PlaybackResponse {
    currently_playing_type: Option<String>,
    is_playing: Option<bool>,
    progress_ms: Option<u64>,
    item: Option<PlaybackItem>,
}

#[derive(Debug, Deserialize)]
struct PlaybackItem {
    name: Option<String>,
    duration_ms: Option<u64>,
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
        progress_ms: body.progress_ms,
        ..Default::default()
    };
    if let Some(item) = body.item {
        np.title = item.name.filter(|s| s.len() <= 500);
        np.duration_ms = item.duration_ms;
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

// ---------------------------------------------------------------------------
// Playlists et contrôle de lecture (Spotify Connect)
// ---------------------------------------------------------------------------

const PLAYER_BASE: &str = "https://api.spotify.com/v1/me/player";
const PLAYLISTS_URL: &str = "https://api.spotify.com/v1/me/playlists?limit=50";

#[derive(Debug, Clone, Serialize, Default)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub image_url: Option<String>,
    pub tracks_total: u32,
    pub uri: String,
    pub owner: String,
}

#[derive(Debug, Deserialize)]
struct PlaylistsResponse {
    items: Option<Vec<PlaylistEntity>>,
}

#[derive(Debug, Deserialize)]
struct PlaylistEntity {
    id: Option<String>,
    name: Option<String>,
    uri: Option<String>,
    images: Option<Vec<ImageEntity>>,
    tracks: Option<TracksInfo>,
    owner: Option<OwnerInfo>,
}

#[derive(Debug, Deserialize)]
struct TracksInfo {
    total: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct OwnerInfo {
    display_name: Option<String>,
}

/// Lit le corps d'une réponse d'erreur Spotify pour diagnostiquer précisément
/// la cause (ex: "user may not be registered", Premium requis, scope insuffisant).
/// Borné à 300 caractères pour ne pas polluer l'UI.
async fn error_body(resp: reqwest::Response) -> String {
    let status = resp.status();
    match resp.text().await {
        Ok(t) => {
            let trimmed: String = t.chars().take(300).collect();
            let clean = trimmed.trim();
            if clean.is_empty() {
                format!("HTTP {status}")
            } else {
                format!("HTTP {status} — {clean}")
            }
        }
        Err(_) => format!("HTTP {status}"),
    }
}

pub async fn get_playlists(client: &reqwest::Client, access_token: &str) -> Result<Vec<Playlist>, String> {
    let resp = client
        .get(PLAYLISTS_URL)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| format!("network: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("playlists error: {}", error_body(resp).await));
    }
    let body: PlaylistsResponse = resp.json().await.map_err(|e| format!("json: {e}"))?;
    let mut out = Vec::new();
    for p in body.items.unwrap_or_default().into_iter().take(50) {
        let name = p.name.unwrap_or_default();
        if name.len() > 500 {
            continue;
        }
        out.push(Playlist {
            id: p.id.unwrap_or_default(),
            uri: p.uri.unwrap_or_default(),
            name,
            tracks_total: p.tracks.and_then(|t| t.total).unwrap_or(0),
            owner: p.owner.and_then(|o| o.display_name).unwrap_or_default(),
            image_url: p.images.and_then(|imgs| {
                imgs.into_iter()
                    .filter_map(|i| i.url)
                    .find(|u| u.starts_with("https://") && u.len() <= 512)
            }),
        });
    }
    Ok(out)
}

/// Actions simples du lecteur : play, pause, next, previous.
pub async fn playback_action(client: &reqwest::Client, access_token: &str, action: &str) -> Result<(), String> {
    let (method, url) = match action {
        "play" | "pause" => (
            reqwest::Method::PUT,
            format!("{}/{}", PLAYER_BASE, action),
        ),
        "next" | "previous" => (
            reqwest::Method::POST,
            format!("{}/{}", PLAYER_BASE, action),
        ),
        _ => return Err("action inconnue".into()),
    };
    let resp = client
        .request(method, &url)
        .bearer_auth(access_token)
        .header("Content-Length", "0")
        .send()
        .await
        .map_err(|e| format!("network: {e}"))?;
    if resp.status().is_success() || resp.status().as_u16() == 204 {
        Ok(())
    } else if resp.status().as_u16() == 404 {
        Err("aucun appareil Spotify actif - ouvrez Spotify sur votre téléphone".into())
    } else if resp.status().as_u16() == 403 {
        Err("contrôle de lecture réservé aux comptes Spotify Premium".into())
    } else {
        Err(format!("playback error: HTTP {}", resp.status()))
    }
}

/// Lance la lecture d'une playlist entière sur l'appareil actif.
pub async fn play_context(client: &reqwest::Client, access_token: &str, context_uri: &str) -> Result<(), String> {
    // Validation stricte : seuls les URIs Spotify sont acceptés (anti-injection).
    let ok = context_uri.starts_with("spotify:playlist:") || context_uri.starts_with("spotify:album:");
    if !ok || context_uri.len() > 128 {
        return Err("uri invalide".into());
    }
    let body = serde_json::json!({ "context_uri": context_uri });
    let resp = client
        .put(format!("{}/play", PLAYER_BASE))
        .bearer_auth(access_token)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("network: {e}"))?;
    if resp.status().is_success() || resp.status().as_u16() == 204 {
        Ok(())
    } else if resp.status().as_u16() == 404 {
        Err("aucun appareil Spotify actif - ouvrez Spotify sur votre téléphone".into())
    } else {
        Err(format!("play error: HTTP {}", resp.status()))
    }
}

// ---------------------------------------------------------------------------
// Recherche et lecture de titres individuels
// ---------------------------------------------------------------------------

const SEARCH_URL: &str = "https://api.spotify.com/v1/search";

#[derive(Debug, Clone, Serialize, Default)]
pub struct SearchResults {
    pub tracks: Vec<SearchTrack>,
    pub playlists: Vec<Playlist>,
    pub albums: Vec<SearchAlbum>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SearchTrack {
    pub name: String,
    pub artist: String,
    pub uri: String,
    pub image_url: Option<String>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SearchAlbum {
    pub name: String,
    pub artist: String,
    pub uri: String,
    pub image_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SearchResponse {
    tracks: Option<SearchTracks>,
    playlists: Option<SearchPlaylists>,
    albums: Option<SearchAlbums>,
}

#[derive(Debug, Deserialize)]
struct SearchTracks {
    items: Option<Vec<SearchTrackEntity>>,
}

#[derive(Debug, Deserialize)]
struct SearchTrackEntity {
    name: Option<String>,
    uri: Option<String>,
    duration_ms: Option<u64>,
    artists: Option<Vec<NamedEntity>>,
    album: Option<AlbumEntity>,
}

#[derive(Debug, Deserialize)]
struct SearchPlaylists {
    items: Option<Vec<Option<PlaylistEntity>>>,
}

#[derive(Debug, Deserialize)]
struct SearchAlbums {
    items: Option<Vec<SearchAlbumEntity>>,
}

#[derive(Debug, Deserialize)]
struct SearchAlbumEntity {
    name: Option<String>,
    uri: Option<String>,
    artists: Option<Vec<NamedEntity>>,
    images: Option<Vec<ImageEntity>>,
}

fn valid_img(images: Option<Vec<ImageEntity>>) -> Option<String> {
    images.and_then(|imgs| {
        imgs.into_iter()
            .filter_map(|i| i.url)
            .find(|u| u.starts_with("https://") && u.len() <= 512)
    })
}

fn join_artists(artists: Option<Vec<NamedEntity>>) -> String {
    artists
        .map(|a| {
            a.iter()
                .filter_map(|x| x.name.clone())
                .take(10)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

pub async fn search(client: &reqwest::Client, access_token: &str, query: &str) -> Result<SearchResults, String> {
    // Requête bornée pour éviter les abus
    let q: String = query.chars().take(120).collect();
    if q.trim().is_empty() {
        return Ok(SearchResults::default());
    }
    let resp = client
        .get(SEARCH_URL)
        .bearer_auth(access_token)
        .query(&[
            ("q", q.as_str()),
            ("type", "track,playlist,album"),
            ("limit", "10"),
            ("market", "from_token"),
        ])
        .send()
        .await
        .map_err(|e| format!("network: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("search error: {}", error_body(resp).await));
    }
    let body: SearchResponse = resp.json().await.map_err(|e| format!("json: {e}"))?;
    let mut out = SearchResults::default();

    if let Some(t) = body.tracks.and_then(|x| x.items) {
        for item in t.into_iter().take(10) {
            let name = item.name.unwrap_or_default();
            if name.len() > 500 {
                continue;
            }
            out.tracks.push(SearchTrack {
                name,
                artist: join_artists(item.artists),
                uri: item.uri.unwrap_or_default(),
                duration_ms: item.duration_ms,
                image_url: item.album.and_then(|a| valid_img(a.images)),
            });
        }
    }
    if let Some(p) = body.playlists.and_then(|x| x.items) {
        for item in p.into_iter().flatten().take(10) {
            let name = item.name.unwrap_or_default();
            if name.len() > 500 {
                continue;
            }
            out.playlists.push(Playlist {
                id: item.id.unwrap_or_default(),
                uri: item.uri.unwrap_or_default(),
                name,
                tracks_total: item.tracks.and_then(|t| t.total).unwrap_or(0),
                owner: item.owner.and_then(|o| o.display_name).unwrap_or_default(),
                image_url: valid_img(item.images),
            });
        }
    }
    if let Some(a) = body.albums.and_then(|x| x.items) {
        for item in a.into_iter().take(10) {
            let name = item.name.unwrap_or_default();
            if name.len() > 500 {
                continue;
            }
            out.albums.push(SearchAlbum {
                name,
                artist: join_artists(item.artists),
                uri: item.uri.unwrap_or_default(),
                image_url: valid_img(item.images),
            });
        }
    }
    Ok(out)
}

/// Lance la lecture de titres précis (uris spotify:track:*).
pub async fn play_uris(client: &reqwest::Client, access_token: &str, uris: &[String]) -> Result<(), String> {
    // Validation stricte anti-injection : uniquement des URIs de titres Spotify
    let clean: Vec<&str> = uris
        .iter()
        .filter(|u| u.starts_with("spotify:track:") && u.len() <= 128)
        .take(50)
        .map(|u| u.as_str())
        .collect();
    if clean.is_empty() {
        return Err("aucun uri valide".into());
    }
    let body = serde_json::json!({ "uris": clean });
    let resp = client
        .put(format!("{}/play", PLAYER_BASE))
        .bearer_auth(access_token)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("network: {e}"))?;
    if resp.status().is_success() || resp.status().as_u16() == 204 {
        Ok(())
    } else if resp.status().as_u16() == 404 {
        Err("aucun appareil Spotify actif - ouvrez Spotify sur votre téléphone".into())
    } else if resp.status().as_u16() == 403 {
        Err("lecture à la demande réservée aux comptes Spotify Premium".into())
    } else {
        Err(format!("play error: HTTP {}", resp.status()))
    }
}
