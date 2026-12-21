# AGENT.md — Notes de maintenance SpotBlockAd

## Cartographie des couches (audit v1.3.0)

| Couche | Rôle réel dans ce dépôt | Fichiers |
| :--- | :--- | :--- |
| **HTML/CSS/JS** | **Toute l'UI** — Tauri 2 utilise une WebView Android (pas de Jetpack Compose/XML natif pour les écrans) | `src/index.html`, `src/style.css`, `src/app.js` |
| **Rust** | Core/moteur : OAuth PKCE, polling API Spotify, détection pubs, état sérialisé vers la WebView, commandes Tauri | `src-tauri/src/lib.rs`, `src-tauri/src/spotify.rs` |
| **Kotlin** | **Uniquement** le plugin natif de volume (pas d'écrans) — injecté dans le scaffold CI | `android-plugin/VolumePlugin.kt` |
| **Python** | Outillage hors-runtime : scan VirusTotal en CI | `tools/virustotal-scan.py` |

> ⚠️ Toute modification d'écran se fait dans `src/` (WebView). Il n'existe **pas** d'écrans Kotlin/Compose dans ce projet — ne pas en créer sans migration documentée.

## Tokens de thème centralisés (v1.3.0)

Définis dans `:root` de `src/style.css` — **source unique de vérité** :

| Token | Valeur | Usage |
| :--- | :--- | :--- |
| `--bg` | `#0A0A0C` | obsidian, arrière-plan |
| `--surface` | `#16181D` | cartes / surfaces surélevées |
| `--surface-2` | `#1C1F26` | surface secondaire (mini-lecteur, search) |
| `--accent` | `#1DB954` | vert Spotify (halo uniquement à l'état actif) |
| `--text` | `#F2F3F5` | texte principal |
| `--text-2` | `#9EA3AE` | texte secondaire |
| `--danger` | `#E91429` | pubs / erreurs |
| `--nav-h` | `64px` | hauteur barre de navigation |
| `--mini-h` | `62px` | hauteur mini-lecteur flottant |

La gestion des insets système est assurée par `env(safe-area-inset-bottom)` / `env(safe-area-inset-top)` (équivalent WebView de `navigationBarsPadding()`), avec `viewport-fit=cover` dans le HTML.

## Structure UI v1.3.0

- **4 onglets** (`.bottom-nav` + `.tab-page`) : `Accueil`, `Bloqueur`, `Playlists`, `Réglages` — bascule via `switchTab()` dans `app.js`.
- **Accueil** : carte héros `Blocage des pubs` (interrupteur, compteurs temps réel, waveform animé `.waveform`, pastilles `Protection en temps réel` / `Filtres à jour`) + chips défilantes (`Statistiques`, `Filtres`, `Historique`, `Mode Éco`, `Règles`) ouvrant des feuilles modales (`#sheet-overlay`).
- **Bloqueur** : grille de stats, interrupteur Mode Éco (préférence `localStorage` — bêta visuelle, pas encore câblée au polling Rust), historique de session (`historyEntries` en mémoire).
- **Playlists** : recherche Spotify + grille `.playlist-grid` + carte d'erreur `.err-box` avec bouton **Réessayer** (appel idempotent `loadPlaylists`).
- **Réglages** : compte, déconnexion (`#btn-logout`), interrupteur bloqueur dupliqué (`#toggle-blocker-2`, synchronisé), infos version.
- **Mini-lecteur flottant** : positionné au-dessus de la bottom-nav (`bottom: calc(nav-h + safe-area)`), masqué proprement quand rien ne joue (`hidden` si ni titre ni pub), pastille `MUTE` pendant les pubs, contrôles lecture/pause + suivant.
- **Pastille d'état** `#status-pill` dans la topbar : `Actif` / `Inactif` / `Pub en sourdine` (synchronisée avec le halo vert et le bouton power `#btn-power` qui bascule le bloqueur).

## Contrats à ne pas casser

- **État Rust → JS** : événement `player-state` (payload : `title`, `artist`, `image_url`, `is_ad`, `is_playing`, `progress_ms`, `duration_ms`, `total_blocked`, `session_blocked`, `muted`, `blocker_enabled`, `authenticated`) + commandes `get_state`, `set_blocker_enabled`, `playback`, `get_playlists`, `play_playlist`, `play_tracks`, `search`, `begin_auth`, `set_client_id`, `logout`, `get_client_id_configured`.
- **XSS** : toute donnée API passe par `textContent` ; jamais d'`innerHTML` avec des données externes. URLs d'images validées par regex HTTPS/CDN Spotify + CSP `img-src` restreint dans `tauri.conf.json`.
- **Ne pas modifier** : la logique de mute/restauration du volume (`VolumePlugin.kt` + Rust), le flow OAuth/deep-link `spotblockad://auth`, les compteurs persistés.

## Workflow de contribution

1. Branche dédiée depuis `main`.
2. Éditer `src/` pour l'UI ; `src-tauri/` uniquement si le contrat d'état évolue (migration documentée dans la PR).
3. Vérifications locales : `node --check src/app.js`, `cargo check --manifest-path src-tauri/Cargo.toml`.
4. Le build APK complet passe par la CI (tag `vX.Y.Z`) : compilation Rust×4 ABIs, Gradle signé, scan VirusTotal automatique, publication dans Releases.
5. Documenter les changements ici et dans la PR.

## Dépannage rapide

- **Playlists en erreur** : le message exact de l'erreur API s'affiche dans la carte d'erreur — lire ce texte avant tout diagnostic.
- **Chevauchement barre inférieure** : vérifier `env(safe-area-inset-bottom)` dans `.bottom-nav` et le padding-bottom des `.tab-page` (`nav-h + mini-h + 34px`).
- **Compteurs désynchronisés** : la source unique de vérité est l'état Rust (`total_blocked`/`session_blocked`) propagé par `player-state` — ne jamais compter côté JS.

## Anti-doublon APK (v1.3.0)

- `tools/patch-manifest.py` patché en CI après `tauri android init` :
  - retire `LEANBACK_LAUNCHER` (double icône sur certains launchers indexant la catégorie TV)
  - force `android:launchMode="singleTask"` sur `MainActivity` (le retour OAuth rouvre l'instance existante au lieu d'une 2e copie)
- Package stable `com.cypherdev.spotblockad` + même keystore = les mises à jour remplacent toujours l'ancienne version, jamais de seconde app.
