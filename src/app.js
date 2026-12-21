// SpotBlockAd - frontend logic
// Sécurité XSS : toutes les données venant de l'API Spotify (titres, artistes,
// URLs) sont insérées exclusivement via textContent / propriétés DOM sûres.
// Aucune donnée externe ne transite par innerHTML.

"use strict";

const $ = (id) => document.getElementById(id);

const tauri = window.__TAURI__ || null;
const invoke = tauri ? tauri.core.invoke : null;
const listen = tauri ? tauri.event.listen : null;

function setText(id, value) {
  // textContent échappe automatiquement tout HTML -> pas d'injection possible
  $(id).textContent = value == null ? "—" : String(value);
}

function showView(name) {
  $("view-login").classList.toggle("hidden", name !== "login");
  $("view-player").classList.toggle("hidden", name !== "player");
}

function setStatus(state) {
  const dot = $("status-dot");
  dot.classList.remove("on", "off", "ad");
  dot.classList.add(state);
  dot.setAttribute("title",
    state === "on" ? "Connecté - musique" :
    state === "ad" ? "Publicité détectée - mute actif" : "Déconnecté");
}

function updatePlayer(s) {
  // s = PlayerState venant du backend Rust (données non fiables -> sanitisation DOM)
  setText("track-title", s.is_ad ? "Publicité en cours" : (s.title || "En attente de lecture…"));
  setText("track-artist", s.is_ad ? "Le son est coupé automatiquement" : s.artist);
  setText("track-album", s.is_ad ? "" : s.album);
  setText("stat-blocked", s.total_blocked);
  setText("stat-session", s.session_blocked);
  setText("stat-state", s.muted ? "Muet" : "Actif");
  $("toggle-blocker").checked = !!s.blocker_enabled;

  const art = $("album-art");
  const ph = $("art-placeholder");
  const url = s.is_ad ? null : s.image_url;
  // Validation stricte : seules les URLs HTTPS du CDN Spotify sont acceptées
  if (typeof url === "string" && /^https:\/\/i\.scdn\.co\//.test(url)) {
    art.src = url;
    art.classList.remove("hidden");
    ph.classList.add("hidden");
  } else {
    art.removeAttribute("src");
    art.classList.add("hidden");
    ph.classList.remove("hidden");
  }
  $("ad-badge").classList.toggle("hidden", !s.is_ad);
  setStatus(s.is_ad ? "ad" : "on");
}

async function refresh() {
  if (!invoke) return;
  try {
    const state = await invoke("get_state");
    if (state && state.authenticated) {
      showView("player");
      updatePlayer(state);
    } else {
      showView("login");
      setStatus("off");
    }
  } catch (e) {
    console.error("get_state failed", e);
  }
}

async function main() {
  if (!invoke) {
    // Aperçu navigateur (dev hors Tauri) : données factices, statiques
    showView("player");
    updatePlayer({
      title: "Exemple de titre", artist: "Artiste", album: "Album",
      total_blocked: 12, session_blocked: 3, muted: false, is_ad: false,
      blocker_enabled: true, image_url: null,
    });
    return;
  }

  $("btn-login").addEventListener("click", async () => {
    try {
      const url = await invoke("begin_auth");
      // Ouverture dans le navigateur système via le plugin opener Tauri
      // (canal IPC natif, pas de dépendance npm côté frontend).
      try {
        await invoke("plugin:opener|open_url", { url });
      } catch (err) {
        window.open(url, "_blank");
      }
    } catch (e) { console.error(e); alert(String(e)); }
  });
  $("btn-logout").addEventListener("click", async () => {
    try { await invoke("logout"); } catch (e) { console.error(e); }
    showView("login"); setStatus("off");
  });
  $("toggle-blocker").addEventListener("change", async (ev) => {
    try { await invoke("set_blocker_enabled", { enabled: ev.target.checked }); }
    catch (e) { console.error(e); }
  });

  if (listen) {
    await listen("player-state", (event) => {
      if (event.payload) { showView("player"); updatePlayer(event.payload); }
    });
    await listen("logged-out", () => { showView("login"); setStatus("off"); });
  }
  await refresh();
}

main();
