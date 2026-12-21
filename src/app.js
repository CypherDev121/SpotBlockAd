// SpotBlockAd - frontend v1.1 (interface type Spotify pour Android)
// Sécurité XSS : toutes les données venant de l'API Spotify (titres, artistes,
// playlists, URLs) sont insérées exclusivement via textContent / propriétés
// DOM sûres. Aucune donnée externe ne transite par innerHTML.

"use strict";

const $ = (id) => document.getElementById(id);
const tauri = window.__TAURI__ || null;
const invoke = tauri ? tauri.core.invoke : null;
const listen = tauri ? tauri.event.listen : null;

let lastState = null;
let progressTimer = null;
let playlistsLoaded = false;

function setText(id, value) {
  // textContent échappe automatiquement tout HTML -> pas d'injection possible
  $(id).textContent = value == null ? "—" : String(value);
}

function safeImage(img, ph, url) {
  // Validation stricte : seules les URLs HTTPS des CDN Spotify sont acceptées
  const ok = typeof url === "string" &&
    /^https:\/\/(i\.scdn\.co|mosaic\.scdn\.co|image-cdn-[a-z]+\.spotifycdn\.com)\//.test(url) &&
    url.length <= 512;
  if (ok) {
    img.src = url;
    img.classList.remove("hidden");
    ph.classList.add("hidden");
  } else {
    img.removeAttribute("src");
    img.classList.add("hidden");
    ph.classList.remove("hidden");
  }
}

function fmtTime(ms) {
  if (!ms || ms < 0) return "0:00";
  const s = Math.floor(ms / 1000);
  return Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0");
}

function showScreen(name) {
  $("view-login").classList.toggle("hidden", name !== "login");
  $("view-main").classList.toggle("hidden", name !== "main");
}

function setStatus(state) {
  const dot = $("status-dot");
  dot.classList.remove("on", "off", "ad");
  dot.classList.add(state);
}

function openFullPlayer() { $("full-player").classList.remove("hidden"); }
function closeFullPlayer() { $("full-player").classList.add("hidden"); }

// ---------- Mise à jour du lecteur ----------

function updatePlayer(s) {
  lastState = s;
  const isAd = !!s.is_ad;
  const title = isAd ? "Publicité en cours" : (s.title || "En attente de lecture…");
  const artist = isAd ? "Le son est coupé automatiquement" : (s.artist || "—");

  // Mini lecteur
  const mini = $("mini-player");
  if (s.title || isAd) {
    mini.classList.remove("hidden");
    setText("mini-title", title);
    setText("mini-artist", artist);
    safeImage($("mini-art"), $("mini-art-ph"), isAd ? null : s.image_url);
  }

  // Lecteur plein écran
  setText("fp-title", title);
  setText("fp-artist", artist);
  safeImage($("fp-art"), $("fp-art-ph"), isAd ? null : s.image_url);

  // Bannière + badge pub
  $("ad-banner").classList.toggle("hidden", !isAd);
  $("fp-ad-badge").classList.toggle("hidden", !isAd);

  // Stats
  setText("stat-total", s.total_blocked);
  setText("stat-session", s.session_blocked);
  setText("stat-audio", s.muted ? "Muet" : "Actif");
  setText("stats-line", s.total_blocked + " pubs bloquées dont " + s.session_blocked + " cette session");
  $("toggle-blocker").checked = !!s.blocker_enabled;

  // Boutons lecture/pause (icônes SVG)
  for (const btnId of ["btn-playpause", "btn-playpause-big"]) {
    const btn = $(btnId);
    const play = btn.querySelector(".ic-play");
    const pause = btn.querySelector(".ic-pause");
    if (play && pause) {
      play.classList.toggle("hidden", !!s.is_playing);
      pause.classList.toggle("hidden", !s.is_playing);
    }
  }

  setStatus(isAd ? "ad" : "on");
  updateProgress();
}

function updateProgress() {
  if (!lastState) return;
  const dur = lastState.duration_ms || 0;
  const prog = Math.min(lastState.progress_ms || 0, dur || Infinity);
  const pct = dur > 0 ? (prog / dur) * 100 : 0;
  $("mini-progress-fill").style.width = pct + "%";
  $("fp-progress-fill").style.width = pct + "%";
  $("fp-elapsed").textContent = fmtTime(prog);
  $("fp-duration").textContent = fmtTime(dur);
}

// Interpolation locale de la progression entre les polls serveur (3 s)
function startProgressTimer() {
  if (progressTimer) clearInterval(progressTimer);
  progressTimer = setInterval(() => {
    if (lastState && lastState.is_playing && lastState.duration_ms) {
      lastState.progress_ms = Math.min(
        (lastState.progress_ms || 0) + 1000,
        lastState.duration_ms
      );
      updateProgress();
    }
  }, 1000);
}

// ---------- Playlists ----------

async function loadPlaylists() {
  const list = $("playlist-list");
  list.textContent = "";
  const loading = document.createElement("p");
  loading.className = "empty-msg muted";
  loading.textContent = "Chargement de vos playlists…";
  list.appendChild(loading);
  try {
    const playlists = await invoke("get_playlists");
    list.textContent = "";
    if (!playlists || playlists.length === 0) {
      const empty = document.createElement("p");
      empty.className = "empty-msg muted";
      empty.textContent = "Aucune playlist trouvée.";
      list.appendChild(empty);
      return;
    }
    for (const pl of playlists) {
      list.appendChild(buildPlaylistItem(pl));
    }
    playlistsLoaded = true;
  } catch (e) {
    list.textContent = "";
    const err = document.createElement("p");
    err.className = "empty-msg muted";
    err.textContent = "Impossible de charger les playlists.";
    list.appendChild(err);
    console.error(e);
  }
}

function buildPlaylistItem(pl) {
  // Construction DOM 100% sûre : aucun innerHTML avec des données API.
  const item = document.createElement("div");
  item.className = "playlist-item";

  let art;
  const url = pl.image_url;
  if (typeof url === "string" && /^https:\/\//.test(url) && url.length <= 512) {
    art = document.createElement("img");
    art.className = "pl-art";
    art.src = url;
    art.alt = "";
    art.loading = "lazy";
  } else {
    art = document.createElement("div");
    art.className = "pl-art placeholder";
    art.textContent = "♫";
  }

  const info = document.createElement("div");
  info.className = "pl-info";
  const name = document.createElement("span");
  name.className = "pl-name";
  name.textContent = pl.name || "Playlist";
  const meta = document.createElement("span");
  meta.className = "pl-meta";
  meta.textContent = (pl.tracks_total || 0) + " titres" + (pl.owner ? " · " + pl.owner : "");
  info.appendChild(name);
  info.appendChild(meta);

  const playBtn = document.createElement("button");
  playBtn.className = "pl-play";
  // Icône SVG statique (aucune donnée externe -> pas de risque XSS)
  playBtn.innerHTML = '<svg viewBox="0 0 24 24" style="width:55%;height:55%;display:block;margin:auto"><path fill="currentColor" d="M8 5v14l11-7z"/></svg>';
  playBtn.title = "Lire cette playlist";
  playBtn.addEventListener("click", async (ev) => {
    ev.stopPropagation();
    try { await invoke("play_playlist", { uri: pl.uri }); }
    catch (e) { alert(String(e)); }
  });

  item.appendChild(art);
  item.appendChild(info);
  item.appendChild(playBtn);
  item.addEventListener("click", async () => {
    try { await invoke("play_playlist", { uri: pl.uri }); }
    catch (e) { alert(String(e)); }
  });
  return item;
}

// ---------- Contrôles ----------

async function togglePlayPause() {
  if (!lastState) return;
  const action = lastState.is_playing ? "pause" : "play";
  try { await invoke("playback", { action }); }
  catch (e) { alert(String(e)); }
}

async function skip(dir) {
  try { await invoke("playback", { action: dir }); }
  catch (e) { alert(String(e)); }
}

// ---------- Rafraîchissement d'état ----------

async function refresh() {
  if (!invoke) return;
  try {
    const state = await invoke("get_state");
    if (state && state.authenticated) {
      showScreen("main");
      updatePlayer(state);
      if (!playlistsLoaded) loadPlaylists();
    } else {
      showScreen("login");
    }
  } catch (e) {
    console.error("get_state failed", e);
  }
}

// ---------- Configuration Client ID ----------

async function setupLoginView() {
  if (!invoke) return;
  let configured = false;
  try { configured = await invoke("get_client_id_configured"); } catch (e) { console.error(e); }
  showLoginMode(configured);
}

function showLoginMode(configured) {
  $("clientid-box").classList.toggle("hidden", configured);
  $("btn-login").classList.toggle("hidden", !configured);
  $("login-secured").classList.toggle("hidden", !configured);
}

// ---------- Initialisation ----------

async function main() {
  if (!invoke) {
    // Aperçu navigateur (dev hors Tauri) : données factices statiques
    showScreen("main");
    updatePlayer({
      title: "ELA VAI ELA VEM?", artist: "KPHK", album: "Single",
      total_blocked: 12, session_blocked: 3, muted: false, is_ad: false,
      blocker_enabled: true, image_url: null,
      is_playing: true, progress_ms: 81000, duration_ms: 90000,
    });
    startProgressTimer();
    const demo = $("playlist-list");
    demo.textContent = "";
    const msg = document.createElement("p");
    msg.className = "empty-msg muted";
    msg.textContent = "Aperçu navigateur - playlists disponibles dans l'app Android";
    demo.appendChild(msg);
    $("mini-player").addEventListener("click", openFullPlayer);
    $("fp-close").addEventListener("click", closeFullPlayer);
    return;
  }

  $("btn-save-clientid").addEventListener("click", async () => {
    const id = $("input-clientid").value.trim();
    try {
      await invoke("set_client_id", { clientId: id });
      showLoginMode(true);
    } catch (e) { alert(String(e)); }
  });

  $("link-change-clientid").addEventListener("click", (ev) => {
    ev.preventDefault();
    showLoginMode(false);
  });

  await setupLoginView();

  $("btn-login").addEventListener("click", async () => {
    try {
      const url = await invoke("begin_auth");
      // IMPORTANT: ne jamais faire window.open ici — la connexion doit se
      // faire dans le navigateur EXTERNE pour que le retour spotblockad://
      // fonctionne (dans la WebView interne, le redirect échouerait).
      await invoke("plugin:opener|open_url", { url });
    } catch (e) { console.error(e); alert(String(e)); }
  });

  $("btn-logout").addEventListener("click", async () => {
    try { await invoke("logout"); } catch (e) { console.error(e); }
    playlistsLoaded = false;
    showScreen("login");
  });

  $("toggle-blocker").addEventListener("change", async (ev) => {
    try { await invoke("set_blocker_enabled", { enabled: ev.target.checked }); }
    catch (e) { console.error(e); }
  });

  $("mini-player").addEventListener("click", (ev) => {
    if (ev.target.closest("#btn-playpause")) return;
    openFullPlayer();
  });
  $("fp-close").addEventListener("click", closeFullPlayer);
  $("full-player").addEventListener("click", (ev) => {
    if (ev.target === $("full-player")) closeFullPlayer();
  });

  $("btn-playpause").addEventListener("click", togglePlayPause);
  $("btn-playpause-big").addEventListener("click", togglePlayPause);
  $("btn-prev").addEventListener("click", () => skip("previous"));
  $("btn-next").addEventListener("click", () => skip("next"));

  if (listen) {
    await listen("player-state", (event) => {
      if (event.payload) {
        if (event.payload.authenticated) {
          showScreen("main");
          updatePlayer(event.payload);
          if (!playlistsLoaded) loadPlaylists();
        }
      }
    });
    await listen("logged-out", () => {
      playlistsLoaded = false;
      showScreen("login");
    });
  }

  startProgressTimer();
  await refresh();
}

main();
