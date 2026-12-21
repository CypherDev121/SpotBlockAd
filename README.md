# SpotBlockAd

**By CypherDev — v1.0.0**

Application Android open source écrite en **Rust** (Tauri 2) qui détecte automatiquement les publicités Spotify et coupe le son pendant leur diffusion, puis le réactive dès que votre musique reprend.

Interface **Modern Glass** (glassmorphism) inspirée de Spotify, connexion sécurisée à l'**API Spotify** via OAuth 2.0 PKCE.

## Fonctionnalités

- **Interface type Spotify** adaptée à Android : bibliothèque, playlists, mini-lecteur et lecteur plein écran
- **Contrôle de lecture** : play/pause, suivant/précédent, lancement de playlists (via Spotify Connect — nécessite Premium pour le contrôle)
- Détection en temps réel des publicités via l'API Spotify (`/me/player/currently-playing`)
- Mute / unmute automatique du volume média Android (restauration exacte du volume)
- Interface Modern Glass dynamique (blobs animés, verre dépoli, accent vert Spotify)
- Barre de progression en temps réel, pochette d'album, titre, artiste
- Statistiques : nombre de pubs bloquées (total + session)
- Toggle pour activer/désactiver le blocage

## Sécurité

- **OAuth 2.0 PKCE** : aucun client secret embarqué dans l'APK, verifier généré aléatoirement à chaque connexion
- **Protection CSRF** sur le callback OAuth (paramètre `state` vérifié)
- **Anti-XSS** : toutes les données de l'API Spotify sont insérées via `textContent` uniquement — jamais d'`innerHTML` avec des données externes
- **CSP stricte** : `script-src 'self'`, images limitées au CDN officiel `i.scdn.co`, connexions limitées à `api.spotify.com` et `accounts.spotify.com`
- Validation stricte des URLs d'images (regex HTTPS CDN Spotify) et limitation de la taille des chaînes
- TLS via rustls, scopes Spotify minimaux (`user-read-currently-playing`, `user-read-playback-state`)

## Configuration requise (2 minutes, gratuit)

1. Créez une app sur le [Dashboard Spotify Developers](https://developer.spotify.com/dashboard) — cochez **Web API**
2. Ajoutez le redirect URI : `spotblockad://auth`
3. Copiez le **Client ID** (32 caractères)
4. **Collez-le directement dans l'app SpotBlockAd** sur la page de connexion — il est enregistré localement sur votre appareil, rien à recompiler

> Le Client ID n'est pas un secret : c'est un identifiant public d'application (flux PKCE sans client secret).

## Build de l'APK

L'APK est compilé automatiquement par **GitHub Actions** à chaque tag `v*` et publié dans les [Releases](https://github.com/CypherDev121/SpotBlockAd/releases).

Build local (nécessite Android SDK + NDK) :

```bash
npm install
npx tauri android init   # première fois seulement
npx tauri android build --apk
```

## Structure

```
src/                Frontend glass (HTML/CSS/JS vanilla, anti-XSS)
src-tauri/          Backend Rust (OAuth PKCE, polling, détection pubs)
  src/spotify.rs    Client API Spotify + PKCE
  src/lib.rs        État, commandes Tauri, tâche de fond
.github/workflows/  CI : build APK + release automatique
```

## Licence

MIT — open source, contributions bienvenues.
