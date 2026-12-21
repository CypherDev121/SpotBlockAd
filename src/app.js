// SpotBlockAd - frontend v1.3 (interface sombre moderne type Spotify, 4 onglets)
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
  // v1.3 : la pastille d'état est gérée dans updatePlayer (status-pill)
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
  setText("stats-line", s.total_blocked + " pubs bloquées · " + s.session_blocked + " cette session");
  $("toggle-blocker").checked = !!s.blocker_enabled;
  $("toggle-blocker-2").checked = !!s.blocker_enabled;
  $("btn-power").classList.toggle("active-power", !!s.blocker_enabled);

  // Pastille d'état Actif / Inactif + waveform + pill protection
  const pill = $("status-pill");
  pill.classList.remove("on", "off", "ad");
  if (isAd) {
    pill.classList.add("ad");
    setText("status-pill-text", "Pub en sourdine");
  } else if (s.blocker_enabled) {
    pill.classList.add("on");
    setText("status-pill-text", "Actif");
  } else {
    pill.classList.add("off");
    setText("status-pill-text", "Inactif");
  }
  $("waveform").classList.toggle("off", !s.blocker_enabled);
  const pp = $("pill-protect");
  pp.classList.toggle("pill-on", !!s.blocker_enabled);
  pp.classList.toggle("pill-off", !s.blocker_enabled);

  // Pastille MUTE du mini-lecteur + masquage propre à l'état inactif
  $("mini-block-pill").classList.toggle("hidden", !isAd);
  if (!s.title && !isAd) {
    $("mini-player").classList.add("hidden");
  }

  // Historique de session : transition vers une pub = nouvelle entrée
  if (isAd && !window._wasAd) {
    addHistoryEntry();
  }
  window._wasAd = isAd;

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
    const box = document.createElement("div");
    box.className = "err-box";
    const err = document.createElement("p");
    err.className = "err-msg";
    // Affiche le VRAI message d'erreur pour le diagnostic (textContent = sûr)
    const rawErr = String(e);
    if (rawErr.includes("403")) {
      err.textContent = "Spotify refuse l'accès (403). Vérifiez dans le Dashboard Spotify : votre compte doit être enregistré dans « User Management » — et le mode Personnel exige désormais un compte Premium.";
    } else {
      err.textContent = "Impossible de charger les playlists. " + rawErr;
    }
    const retry = document.createElement("button");
    retry.className = "retry-btn";
    retry.textContent = "Réessayer";
    retry.addEventListener("click", loadPlaylists);
    box.appendChild(err);
    box.appendChild(retry);
    list.appendChild(box);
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

// ---------- Recherche ----------

let searchDebounce = null;

function buildRow(opt) {
  // opt: {imageUrl, title, sub, onPlay}
  // Construction DOM sûre : textContent uniquement pour les données API
  const row = document.createElement("div");
  row.className = "result-row";

  let art;
  const url = opt.imageUrl;
  if (typeof url === "string" && /^https:\/\//.test(url) && url.length <= 512) {
    art = document.createElement("img");
    art.className = "r-art";
    art.src = url;
    art.alt = "";
    art.loading = "lazy";
  } else {
    art = document.createElement("div");
    art.className = "r-art placeholder";
    art.textContent = "♫";
  }

  const info = document.createElement("div");
  info.className = "r-info";
  const title = document.createElement("span");
  title.className = "r-title";
  title.textContent = opt.title;
  const sub = document.createElement("span");
  sub.className = "r-sub";
  sub.textContent = opt.sub;
  info.appendChild(title);
  info.appendChild(sub);

  const playBtn = document.createElement("button");
  playBtn.className = "r-play";
  playBtn.innerHTML = '<svg viewBox="0 0 24 24"><path fill="currentColor" d="M8 5v14l11-7z"/></svg>';
  playBtn.addEventListener("click", (ev) => {
    ev.stopPropagation();
    opt.onPlay();
  });

  row.appendChild(art);
  row.appendChild(info);
  row.appendChild(playBtn);
  row.addEventListener("click", opt.onPlay);
  return row;
}

async function runSearch(query) {
  const box = $("search-results");
  const q = (query || "").trim();
  if (q.length < 2) {
    box.classList.add("hidden");
    box.textContent = "";
    return;
  }
  try {
    const res = await invoke("search", { query: q });
    box.textContent = "";

    const playTrack = (uri) => async () => {
      try { await invoke("play_tracks", { uris: [uri] }); }
      catch (e) { alert(String(e)); }
    };
    const playContext = (uri) => async () => {
      try { await invoke("play_playlist", { uri }); }
      catch (e) { alert(String(e)); }
    };

    let any = false;
    if (res.tracks && res.tracks.length) {
      any = true;
      const h = document.createElement("div");
      h.className = "search-section";
      h.textContent = "Titres";
      box.appendChild(h);
      for (const t of res.tracks) {
        box.appendChild(buildRow({
          imageUrl: t.image_url,
          title: t.name,
          sub: (t.artist || "") + (t.duration_ms ? " · " + fmtTime(t.duration_ms) : ""),
          onPlay: playTrack(t.uri),
        }));
      }
    }
    if (res.playlists && res.playlists.length) {
      any = true;
      const h = document.createElement("div");
      h.className = "search-section";
      h.textContent = "Playlists";
      box.appendChild(h);
      for (const p of res.playlists) {
        box.appendChild(buildRow({
          imageUrl: p.image_url,
          title: p.name,
          sub: (p.tracks_total || 0) + " titres" + (p.owner ? " · " + p.owner : ""),
          onPlay: playContext(p.uri),
        }));
      }
    }
    if (res.albums && res.albums.length) {
      any = true;
      const h = document.createElement("div");
      h.className = "search-section";
      h.textContent = "Albums";
      box.appendChild(h);
      for (const a of res.albums) {
        box.appendChild(buildRow({
          imageUrl: a.image_url,
          title: a.name,
          sub: a.artist || "",
          onPlay: playContext(a.uri),
        }));
      }
    }
    if (!any) {
      const empty = document.createElement("p");
      empty.className = "empty-msg muted";
      empty.textContent = "Aucun résultat pour cette recherche.";
      box.appendChild(empty);
    }
    box.classList.remove("hidden");
  } catch (e) {
    console.error("search error", e);
    box.textContent = "";
    const err = document.createElement("p");
    err.className = "err-msg";
    if (String(e).includes("403")) {
      err.textContent = "Recherche refusée par Spotify (403) — compte non enregistré dans User Management ou Premium requis.";
    } else {
      err.textContent = "Recherche impossible : " + String(e);
    }
    box.appendChild(err);
    box.classList.remove("hidden");
  }
}

// ---------- Navigation par onglets ----------

function switchTab(name) {
  for (const t of ["accueil", "bloqueur", "playlists", "reglages"]) {
    const page = $("tab-" + t);
    if (page) page.classList.toggle("hidden", t !== name);
  }
  document.querySelectorAll(".nav-item").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.tab === name);
  });
}

// ---------- Historique de blocage (session) ----------

const historyEntries = [];

function addHistoryEntry() {
  const now = new Date();
  const hh = String(now.getHours()).padStart(2, "0");
  const mm = String(now.getMinutes()).padStart(2, "0");
  historyEntries.unshift(hh + ":" + mm);
  renderHistory();
}

function renderHistory() {
  const box = $("history-list");
  if (!box) return;
  box.textContent = "";
  if (historyEntries.length === 0) {
    const p = document.createElement("p");
    p.className = "empty-msg muted";
    p.textContent = "Aucune pub bloquée pour le moment. L'historique de la session apparaîtra ici.";
    box.appendChild(p);
    return;
  }
  const ul = document.createElement("div");
  ul.className = "sheet-body";
  for (const h of historyEntries.slice(0, 20)) {
    const row = document.createElement("div");
    row.className = "kv";
    const a = document.createElement("strong");
    a.textContent = "Pub bloquée";
    const b = document.createElement("span");
    b.textContent = h;
    row.appendChild(a);
    row.appendChild(b);
    ul.appendChild(row);
  }
  box.appendChild(ul);
}

// ---------- Feuilles modales (chips) ----------

function openSheet(kind) {
  const title = $("sheet-title");
  const body = $("sheet-body");
  body.textContent = "";
  const addKv = (k, v) => {
    const row = document.createElement("div");
    row.className = "kv";
    const a = document.createElement("strong");
    a.textContent = k;
    const b = document.createElement("span");
    b.textContent = v;
    row.appendChild(a);
    row.appendChild(b);
    body.appendChild(row);
  };
  const addP = (txt) => {
    const p = document.createElement("p");
    p.textContent = txt;
    body.appendChild(p);
  };
  if (kind === "stats") {
    title.textContent = "Statistiques";
    if (lastState) {
      addKv("Pubs bloquées (total)", String(lastState.total_blocked || 0));
      addKv("Pubs bloquées (session)", String(lastState.session_blocked || 0));
      addKv("Audio", lastState.muted ? "En sourdine" : "Actif");
      addKv("Protection", lastState.blocker_enabled ? "Activée" : "Désactivée");
    } else {
      addP("En attente de données…");
    }
  } else if (kind === "filtres") {
    title.textContent = "Filtres";
    addP("Le filtrage repose sur la détection des publicités via l'API Spotify officielle (type de lecture « ad »). Aucun filtre réseau n'est requis : votre connexion reste intacte.");
    addKv("Détection", "API Spotify / temps réel");
    addKv("Action", "Sourdine automatique");
  } else if (kind === "historique") {
    title.textContent = "Historique";
    if (historyEntries.length === 0) {
      addP("Aucune pub bloquée cette session.");
    } else {
      for (const h of historyEntries.slice(0, 20)) addKv("Pub bloquée", h);
    }
  } else if (kind === "eco") {
    title.textContent = "Mode Éco";
    addP("Le Mode Éco réduira la fréquence de détection pour économiser la batterie. Préférence disponible dans l'onglet Bloqueur — la prise en charge complète arrive dans une prochaine version.");
    addKv("État", $("toggle-eco").checked ? "Activé (bêta)" : "Désactivé");
  } else if (kind === "dns") {
    title.textContent = "Protection DNS";
    addP("Le DNS privé d'Android (9+) filtre les domaines de pubs et traqueurs dans TOUTES les applications — gratuit, sans VPN, sans root, sans compte développeur.");
    addKv("Étape 1", "Copiez dns.adguard-dns.com");
    addKv("Étape 2", "Ouvrez les paramètres DNS privé");
    addKv("Étape 3", "Choisissez « Nom d'hôte du fournisseur » et collez");
    addP("DNS gratuits filtrant les pubs :");
    const alts = [
      ["dns.adguard-dns.com", "AdGuard — filtrage pubs+traqueurs"],
      ["base.dns.mullvad.net", "Mullvad — pubs+traqueurs, sans logs"],
      ["dns.adguard-dns.com", "Famille : family.adguard-dns.com"],
    ];
    const altBox = document.createElement("div");
    altBox.className = "dns-alt-row";
    for (const [host, desc] of alts) {
      const row = document.createElement("div");
      row.className = "dns-alt";
      const c = document.createElement("code");
      c.textContent = host;
      const s = document.createElement("span");
      s.textContent = desc;
      row.appendChild(c);
      row.appendChild(s);
      altBox.appendChild(row);
    }
    body.appendChild(altBox);
    addP("Limite honnête : les annonces audio de Spotify sont servies depuis les serveurs de Spotify lui-même — aucun DNS ne peut les retirer sans casser la musique. Le DNS complète la protection (régies, traqueurs, autres apps) ; la détection des pubs Spotify reste assurée par SpotBlockAd.");
  } else if (kind === "regles") {
    title.textContent = "Règles";
    addP("Règles de blocage actuellement appliquées :");
    addKv("Publicités audio Spotify", "Bloquées (sourdine)");
    addKv("Musique normale", "Jamais interrompue");
    addKv("Restauration du volume", "Automatique après la pub");
  }
  $("sheet-overlay").classList.remove("hidden");
}

function closeSheet() {
  $("sheet-overlay").classList.add("hidden");
}

// ---------- Mode Éco (préférence locale) ----------

function initEco() {
  const saved = localStorage.getItem("eco-mode") === "1";
  $("toggle-eco").checked = saved;
  $("toggle-eco").addEventListener("change", (ev) => {
    localStorage.setItem("eco-mode", ev.target.checked ? "1" : "0");
  });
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
    document.querySelectorAll(".nav-item").forEach((btn) => {
      btn.addEventListener("click", () => switchTab(btn.dataset.tab));
    });
    document.querySelectorAll(".chip").forEach((chip) => {
      chip.addEventListener("click", () => openSheet(chip.dataset.sheet));
    });
    $("sheet-close").addEventListener("click", closeSheet);
    initEco();
    renderHistory();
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
    if (ev.target.closest("#btn-playpause") || ev.target.closest("#btn-next-mini")) return;
    openFullPlayer();
  });
  $("fp-close").addEventListener("click", closeFullPlayer);
  $("full-player").addEventListener("click", (ev) => {
    if (ev.target === $("full-player")) closeFullPlayer();
  });

  $("search-input").addEventListener("input", (ev) => {
    const q = ev.target.value;
    $("search-clear").classList.toggle("hidden", !q);
    if (searchDebounce) clearTimeout(searchDebounce);
    searchDebounce = setTimeout(() => runSearch(q), 350);
  });
  $("search-clear").addEventListener("click", () => {
    $("search-input").value = "";
    $("search-clear").classList.add("hidden");
    $("search-results").classList.add("hidden");
    $("search-results").textContent = "";
  });

  document.querySelectorAll(".nav-item").forEach((btn) => {
    btn.addEventListener("click", () => switchTab(btn.dataset.tab));
  });
  document.querySelectorAll(".chip").forEach((chip) => {
    chip.addEventListener("click", () => openSheet(chip.dataset.sheet));
  });
  $("sheet-close").addEventListener("click", closeSheet);
  $("sheet-overlay").addEventListener("click", (ev) => {
    if (ev.target === $("sheet-overlay")) closeSheet();
  });

  $("btn-power").addEventListener("click", async () => {
    if (!lastState) return;
    const target = !lastState.blocker_enabled;
    try { await invoke("set_blocker_enabled", { enabled: target }); }
    catch (e) { console.error(e); }
  });
  $("toggle-blocker-2").addEventListener("change", async (ev) => {
    try { await invoke("set_blocker_enabled", { enabled: ev.target.checked }); }
    catch (e) { console.error(e); }
  });
  $("btn-next-mini").addEventListener("click", (ev) => {
    ev.stopPropagation();
    skip("next");
  });
  $("btn-copy-dns").addEventListener("click", async () => {
    const host = "dns.adguard-dns.com";
    try {
      await navigator.clipboard.writeText(host);
    } catch (_) {
      const ta = document.createElement("textarea");
      ta.value = host;
      document.body.appendChild(ta);
      ta.select();
      try { document.execCommand("copy"); } catch (_) {}
      ta.remove();
    }
    $("btn-copy-dns").textContent = "Copié !";
    setTimeout(() => { $("btn-copy-dns").textContent = "Copier"; }, 2000);
  });
  $("btn-open-dns").addEventListener("click", async () => {
    try { await invoke("open_private_dns_settings"); }
    catch (e) { alert(String(e)); }
  });

  initEco();
  renderHistory();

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
