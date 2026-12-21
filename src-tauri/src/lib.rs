//! SpotBlockAd — cœur de l'application.
//!
//! Architecture :
//! - `begin_auth` lance le flux OAuth PKCE dans le navigateur du téléphone.
//! - Le plugin deep-link capture `spotblockad://auth?code=...` et échange le code.
//! - Une tâche de fond interroge `/me/player/currently-playing` toutes les 3 s.
//! - Quand `currently_playing_type == "ad"` : mute du volume média Android,
//!   unmute dès que la musique reprend. Compteur de pubs bloquées.

mod spotify;

use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::time::{sleep, Duration};

use spotify::{generate_pkce, NowPlaying, Tokens};

pub struct AppState {
    tokens: Mutex<Option<Tokens>>,
    client_id: Mutex<String>,
    pkce_verifier: Mutex<Option<String>>,
    blocker_enabled: Mutex<bool>,
    muted: Mutex<bool>,
    total_blocked: Mutex<u64>,
    session_blocked: Mutex<u64>,
    ad_active: Mutex<bool>,
    now_playing: Mutex<Option<NowPlaying>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            tokens: Mutex::new(None),
            client_id: Mutex::new(spotify::DEFAULT_CLIENT_ID.to_string()),
            pkce_verifier: Mutex::new(None),
            blocker_enabled: Mutex::new(true),
            muted: Mutex::new(false),
            total_blocked: Mutex::new(0),
            session_blocked: Mutex::new(0),
            ad_active: Mutex::new(false),
            now_playing: Mutex::new(None),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PlayerState {
    authenticated: bool,
    blocker_enabled: bool,
    muted: bool,
    is_ad: bool,
    total_blocked: u64,
    session_blocked: u64,
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    image_url: Option<String>,
    is_playing: bool,
    progress_ms: Option<u64>,
    duration_ms: Option<u64>,
}

fn snapshot(state: &AppState) -> PlayerState {
    let np = state.now_playing.lock().unwrap();
    PlayerState {
        authenticated: state.tokens.lock().unwrap().is_some(),
        blocker_enabled: *state.blocker_enabled.lock().unwrap(),
        muted: *state.muted.lock().unwrap(),
        is_ad: np.as_ref().map(|n| n.is_ad).unwrap_or(false),
        total_blocked: *state.total_blocked.lock().unwrap(),
        session_blocked: *state.session_blocked.lock().unwrap(),
        title: np.as_ref().and_then(|n| n.title.clone()),
        artist: np.as_ref().and_then(|n| n.artist.clone()),
        album: np.as_ref().and_then(|n| n.album.clone()),
        image_url: np.as_ref().and_then(|n| n.image_url.clone()),
        is_playing: np.as_ref().map(|n| n.is_playing).unwrap_or(false),
        progress_ms: np.as_ref().and_then(|n| n.progress_ms),
        duration_ms: np.as_ref().and_then(|n| n.duration_ms),
    }
}

// ---------------------------------------------------------------------------
// Contrôle du volume Android via le plugin Kotlin VolumePlugin.
// Sur desktop : no-op (l'app vise l'APK Android).
// ---------------------------------------------------------------------------

fn apply_mute<R: tauri::Runtime>(app: &AppHandle<R>, state: &AppState, mute: bool) {
    let mut current = state.muted.lock().unwrap();
    if *current == mute {
        return;
    }
    *current = mute;
    volume::set_mute(app, mute);
}

#[cfg(target_os = "android")]
mod volume {
    use serde::Serialize;
    use tauri::plugin::PluginHandle;
    use tauri::{AppHandle, Manager, Runtime};

    #[derive(Serialize)]
    struct MuteArgs {
        mute: bool,
    }

    pub fn set_mute<R: Runtime>(app: &AppHandle<R>, mute: bool) {
        if let Some(handle) = app.try_state::<PluginHandle<R>>() {
            let _ = handle
                .inner()
                .run_mobile_plugin::<serde_json::Value>("setMute", MuteArgs { mute });
        } else {
            log::warn!("plugin volume non initialisé");
        }
    }
}

#[cfg(target_os = "android")]
mod dns_settings {
    use tauri::plugin::PluginHandle;
    use tauri::{AppHandle, Manager, Runtime};

    pub fn open_private_dns<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
        if let Some(handle) = app.try_state::<PluginHandle<R>>() {
            handle
                .inner()
                .run_mobile_plugin::<serde_json::Value>("openPrivateDnsSettings", ())
                .map(|_| ())
                .map_err(|e| format!("{e}"))
        } else {
            Err("plugin non initialisé".into())
        }
    }
}

#[cfg(not(target_os = "android"))]
mod volume {
    use tauri::{AppHandle, Runtime};
    pub fn set_mute<R: Runtime>(_app: &AppHandle<R>, _mute: bool) {
        log::info!("desktop: mute non applicable (cible Android)");
    }
}

#[cfg(not(target_os = "android"))]
mod dns_settings {
    use tauri::{AppHandle, Runtime};
    pub fn open_private_dns<R: Runtime>(_app: &AppHandle<R>) -> Result<(), String> {
        Err("disponible uniquement sur Android".into())
    }
}

/// Ouvre les paramètres DNS privé d'Android pour activer un DNS filtrant gratuit.
#[tauri::command]
async fn open_private_dns_settings<R: tauri::Runtime>(app: AppHandle<R>) -> Result<(), String> {
    dns_settings::open_private_dns(&app)
}

// ---------------------------------------------------------------------------
// Persistance des identifiants (répertoire privé de l'app)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct StoredCreds {
    client_id: String,
    tokens: Option<Tokens>,
}

fn creds_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_data_dir().ok().map(|d| d.join("creds.json"))
}

fn persist_creds(app: &AppHandle) {
    let state = app.state::<AppState>();
    let creds = StoredCreds {
        client_id: state.client_id.lock().unwrap().clone(),
        tokens: state.tokens.lock().unwrap().clone(),
    };
    if let Some(path) = creds_path(app) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string(&creds) {
            let _ = std::fs::write(path, json);
        }
    }
}

fn load_creds(app: &AppHandle) {
    if let Some(path) = creds_path(app) {
        if let Ok(json) = std::fs::read_to_string(&path) {
            if let Ok(creds) = serde_json::from_str::<StoredCreds>(&json) {
                let state = app.state::<AppState>();
                if !creds.client_id.is_empty() {
                    *state.client_id.lock().unwrap() = creds.client_id;
                }
                if creds.tokens.is_some() {
                    *state.tokens.lock().unwrap() = creds.tokens;
                }
                log::info!("identifiants restaurés");
            }
        }
    }
}

fn clear_creds(app: &AppHandle) {
    if let Some(path) = creds_path(app) {
        let _ = std::fs::remove_file(path);
    }
}

// ---------------------------------------------------------------------------
// Commandes Tauri exposées au frontend
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_state(state: State<'_, AppState>) -> PlayerState {
    snapshot(&state)
}

/// Indique au frontend si un Client ID est déjà configuré.
#[tauri::command]
fn get_client_id_configured(state: State<'_, AppState>) -> bool {
    !state.client_id.lock().unwrap().is_empty()
}

/// Enregistre le Client ID Spotify saisi par l'utilisateur.
/// Validation stricte : 32 caractères alphanumériques (format Spotify).
#[tauri::command]
fn set_client_id(client_id: String, state: State<'_, AppState>, app: AppHandle) -> Result<(), String> {
    let id = client_id.trim().to_string();
    if id.len() != 32 || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("Client ID invalide : 32 caractères alphanumériques attendus".into());
    }
    *state.client_id.lock().unwrap() = id;
    persist_creds(&app);
    Ok(())
}

#[tauri::command]
fn set_blocker_enabled(enabled: bool, state: State<'_, AppState>, app: AppHandle) {
    *state.blocker_enabled.lock().unwrap() = enabled;
    if !enabled {
        apply_mute(&app, &state, false);
    }
    emit_state(&app);
}

/// Construit l'URL d'autorisation Spotify et la retourne au frontend,
/// qui l'ouvre via le plugin opener (navigateur système / Custom Tab).
/// Le verifier PKCE est stocké côté Rust, jamais exposé au JS.
#[tauri::command]
fn begin_auth(state: State<'_, AppState>) -> Result<String, String> {
    let client_id = state.client_id.lock().unwrap().clone();
    if client_id.is_empty() {
        return Err("Client ID Spotify non configuré".into());
    }
    let pkce = generate_pkce();
    let csrf = {
        let mut bytes = [0u8; 16];
        rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut bytes);
        base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, bytes)
    };
    *state.pkce_verifier.lock().unwrap() = Some(format!("{}|{}", csrf, pkce.verifier));
    Ok(spotify::auth_url(&client_id, &pkce.challenge, &csrf))
}

#[tauri::command]
fn logout(state: State<'_, AppState>, app: AppHandle) {
    *state.tokens.lock().unwrap() = None;
    *state.now_playing.lock().unwrap() = None;
    apply_mute(&app, &state, false);
    clear_creds(&app);
    persist_creds(&app);
    let _ = app.emit("logged-out", ());
}

fn emit_state(app: &AppHandle) {
    let state = app.state::<AppState>();
    let snap = snapshot(&state);
    let _ = app.emit("player-state", snap);
}

/// Récupère un access token valide (avec refresh automatique si expiré).
async fn valid_token(app: &AppHandle) -> Option<(reqwest::Client, String)> {
    let client = reqwest::Client::new();
    let state = app.state::<AppState>();
    let stored = state.tokens.lock().unwrap().clone();
    match stored {
        None => None,
        Some(t) if t.expires_at > chrono::Utc::now().timestamp() => Some((client, t.access_token)),
        Some(t) => {
            let rt = t.refresh_token.clone()?;
            let client_id = state.client_id.lock().unwrap().clone();
            match spotify::refresh(&client, &client_id, &rt).await {
                Ok(newt) => {
                    let access = newt.access_token.clone();
                    *state.tokens.lock().unwrap() = Some(Tokens {
                        refresh_token: newt.refresh_token.or(Some(rt)),
                        ..newt
                    });
                    persist_creds(app);
                    Some((client, access))
                }
                Err(e) => {
                    log::warn!("refresh failed: {e}");
                    None
                }
            }
        }
    }
}

#[tauri::command]
async fn get_playlists(app: AppHandle) -> Result<Vec<spotify::Playlist>, String> {
    let (client, token) = valid_token(&app).await.ok_or("non authentifié")?;
    spotify::get_playlists(&client, &token).await
}

#[tauri::command]
async fn playback(action: String, app: AppHandle) -> Result<(), String> {
    let (client, token) = valid_token(&app).await.ok_or("non authentifié")?;
    spotify::playback_action(&client, &token, &action).await
}

#[tauri::command]
async fn play_playlist(uri: String, app: AppHandle) -> Result<(), String> {
    let (client, token) = valid_token(&app).await.ok_or("non authentifié")?;
    spotify::play_context(&client, &token, &uri).await
}

#[tauri::command]
async fn search(query: String, app: AppHandle) -> Result<spotify::SearchResults, String> {
    let (client, token) = valid_token(&app).await.ok_or("non authentifié")?;
    spotify::search(&client, &token, &query).await
}

#[tauri::command]
async fn play_tracks(uris: Vec<String>, app: AppHandle) -> Result<(), String> {
    let (client, token) = valid_token(&app).await.ok_or("non authentifié")?;
    spotify::play_uris(&client, &token, &uris).await
}

// ---------------------------------------------------------------------------
// Tâche de fond : polling + blocage des pubs
// ---------------------------------------------------------------------------

async fn poll_loop(app: AppHandle) {
    let client = reqwest::Client::new();
    loop {
        sleep(Duration::from_secs(3)).await;
        let state = app.state::<AppState>();

        // 1. Récupérer un token valide (refresh si nécessaire)
        let token = match valid_token(&app).await {
            Some((_, t)) => t,
            None => continue,
        };

        // 2. Lecture en cours
        match spotify::now_playing(&client, &token).await {
            Ok(np) => {
                let is_ad = np.as_ref().map(|n| n.is_ad).unwrap_or(false);
                let was_ad = {
                    let mut ad = state.ad_active.lock().unwrap();
                    let prev = *ad;
                    *ad = is_ad;
                    prev
                };
                if is_ad && !was_ad {
                    *state.total_blocked.lock().unwrap() += 1;
                    *state.session_blocked.lock().unwrap() += 1;
                    log::info!("publicité détectée -> mute");
                }
                if *state.blocker_enabled.lock().unwrap() {
                    apply_mute(&app, &state, is_ad);
                }
                *state.now_playing.lock().unwrap() = np;
                emit_state(&app);
            }
            Err(e) => {
                log::warn!("now_playing error: {e}");
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Gestion du deep link spotblockad://auth?code=...&state=...
// ---------------------------------------------------------------------------

async fn handle_auth_callback(app: AppHandle, url_str: &str) {
    let parsed = match url::Url::parse(url_str) {
        Ok(u) => u,
        Err(_) => return,
    };
    let mut code = None;
    let mut csrf = None;
    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "code" => code = Some(v.to_string()),
            "state" => csrf = Some(v.to_string()),
            _ => {}
        }
    }
    let (code, csrf) = match (code, csrf) {
        (Some(c), Some(s)) => (c, s),
        _ => return,
    };

    let state = app.state::<AppState>();
    // Vérification CSRF : le paramètre state doit correspondre à celui stocké.
    let stored = state.pkce_verifier.lock().unwrap().take();
    let verifier = match stored {
        Some(combined) => {
            let mut parts = combined.splitn(2, '|');
            let expected_csrf = parts.next().unwrap_or("").to_string();
            let verifier = parts.next().unwrap_or("").to_string();
            if expected_csrf != csrf {
                log::warn!("csrf state mismatch - rejet du callback OAuth");
                return;
            }
            verifier
        }
        None => return,
    };

    let client_id = state.client_id.lock().unwrap().clone();
    let client = reqwest::Client::new();
    match spotify::exchange_code(&client, &client_id, &code, &verifier).await {
        Ok(tokens) => {
            log::info!("authentification Spotify réussie");
            *state.tokens.lock().unwrap() = Some(tokens);
            persist_creds(&app);
            emit_state(&app);
        }
        Err(e) => log::error!("échange du code échoué: {e}"),
    }
}

// ---------------------------------------------------------------------------
// Enregistrement du plugin volume (Kotlin côté Android)
// ---------------------------------------------------------------------------

fn volume_plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("volume")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            {
                let handle =
                    api.register_android_plugin("com.cypherdev.spotblockad", "VolumePlugin")?;
                app.manage(handle);
            }
            let _ = api;
            let _ = app;
            Ok(())
        })
        .build()
}

// ---------------------------------------------------------------------------
// Entrée de l'application
// ---------------------------------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(volume_plugin())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
        open_private_dns_settings,
            get_state,
            set_blocker_enabled,
            begin_auth,
            logout,
            get_client_id_configured,
            set_client_id,
            get_playlists,
            playback,
            play_playlist,
            search,
            play_tracks
        ])
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            // Écoute des deep links (retour OAuth Spotify)
            use tauri_plugin_deep_link::DeepLinkExt;
            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                for u in event.urls() {
                    let u = u.to_string();
                    if u.starts_with("spotblockad://auth") {
                        let app2 = handle.clone();
                        tauri::async_runtime::spawn(async move {
                            handle_auth_callback(app2, &u).await;
                        });
                    }
                }
            });

            // Restauration des identifiants persistés
            load_creds(&app.handle());

            // Tâche de fond de détection des pubs
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                poll_loop(handle).await;
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while building SpotBlockAd");
}
