# SpotBlockAd

**By CypherDev — v1.3.3**  
**⚠️ Version BETA — projet en cours de développement**

[![Release](https://img.shields.io/github/v/release/CypherDev121/SpotBlockAd?display_name=tag&label=version&color=1db954)](https://github.com/CypherDev121/SpotBlockAd/releases)
[![VirusTotal](https://img.shields.io/badge/VirusTotal-0%2F73%20sain-success)](https://github.com/CypherDev121/SpotBlockAd/wiki/S%C3%A9curit%C3%A9)
[![License](https://img.shields.io/badge/licence-MIT-blue)](LICENSE)
[![CI](https://github.com/CypherDev121/SpotBlockAd/actions/workflows/android-release.yml/badge.svg)](https://github.com/CypherDev121/SpotBlockAd/actions)
[![Wiki](https://img.shields.io/badge/documentation-wiki-orange)](https://github.com/CypherDev121/SpotBlockAd/wiki)

> [!WARNING]
> **Projet en cours de développement actif (BETA).** Des bugs peuvent survenir — signalez-les dans les [Issues](https://github.com/CypherDev121/SpotBlockAd/issues). L'interface et les fonctionnalités évoluent rapidement d'une version à l'autre.

Application Android open source écrite en **Rust** (Tauri 2) qui détecte automatiquement les publicités Spotify et **coupe le son pendant leur diffusion**, puis restaure votre volume exact dès que la musique reprend.

Interface sombre moderne **style Spotify** — navigation 4 onglets, mini-lecteur flottant, recherche de musiques, waveform animé — avec les tokens officiels `#0A0A0C` / `#16181D` / `#1DB954`.

---

## 📥 Téléchargement

> ### [⬇️ Télécharger SpotBlockAd.apk — dernière version](https://github.com/CypherDev121/SpotBlockAd/releases/latest)

- **APK universel** : arm64, armv7, x86, x86_64 — tous les appareils Android actuels
- **Android 7.0+** (API 24)
- Signé en release, **0/73 sur VirusTotal** (rapport joint à chaque release)
- **Mise à jour propre** : chaque nouvelle version remplace l'ancienne — jamais de doublon (v1.3.0+)

## 📖 Guide complet — Wiki

**Toute la documentation pas à pas est dans le [Wiki](https://github.com/CypherDev121/SpotBlockAd/wiki) :**

| Page | Contenu |
|------|---------|
| 📥 **[Installation](https://github.com/CypherDev121/SpotBlockAd/wiki/Installation)** | Installer l'APK étape par étape |
| 🔑 **[Configuration Spotify](https://github.com/CypherDev121/SpotBlockAd/wiki/Configuration-Spotify)** | Créer votre Client ID (**obligatoire, 2 min, gratuit**) |
| 🎵 **[Utilisation](https://github.com/CypherDev121/SpotBlockAd/wiki/Utilisation)** | Interface 4 onglets, recherche, blocage des pubs |
| 🏗️ **[Architecture](https://github.com/CypherDev121/SpotBlockAd/wiki/Architecture)** | Couches techniques, tokens de thème, pipeline CI |
| 🛡️ **[Sécurité](https://github.com/CypherDev121/SpotBlockAd/wiki/S%C3%A9curit%C3%A9)** | PKCE, anti-XSS, preuves VirusTotal |
| 🔧 **[Dépannage](https://github.com/CypherDev121/SpotBlockAd/wiki/D%C3%A9pannage)** | Solutions aux problèmes fréquents |
| 🦀 **[Compilation](https://github.com/CypherDev121/SpotBlockAd/wiki/Compilation)** | Compiler l'APK vous-même |

## ⚡ Démarrage rapide

1. **Installez** `SpotBlockAd.apk` depuis [Releases](https://github.com/CypherDev121/SpotBlockAd/releases/latest)
2. **Créez votre Client ID Spotify** sur le [Dashboard Spotify](https://developer.spotify.com/dashboard) avec le redirect URI `spotblockad://auth` → [guide détaillé](https://github.com/CypherDev121/SpotBlockAd/wiki/Configuration-Spotify)
3. **Collez-le dans l'app** et connectez-vous — c'est parti !

## ✨ Fonctionnalités (v1.3.0)

### Interface moderne style Spotify
- **Navigation 4 onglets** : Accueil, Bloqueur, Playlists, Réglages — avec gestion des barres système Android
- **Mini-lecteur flottant** au-dessus de la navigation : titre, artiste, progression, contrôles, pastille MUTE pendant les pubs
- **Lecteur plein écran** : pochette, progression détaillée, play/pause/suivant/précédent
- **Waveform animé** et pastilles d'état `Protection en temps réel` / `Filtres à jour` sur la carte principale
- **Chips d'action rapide** : Statistiques, Filtres, Historique, Mode Éco, Règles
- Pastille `Actif` / `Inactif` dans la barre du haut + bouton power

### Musique
- **Recherche Spotify intégrée** : titres, playlists, albums — lecture directe au toucher
- **Vos playlists** avec pochettes et lancement en un tap
- Contrôle de lecture complet via Spotify Connect

### Blocage des pubs
- **Détection en temps réel** via l'API Spotify (toutes les 3 secondes)
- **Sourdine instantanée** pendant la pub, **restauration exacte** de votre volume ensuite
- Compteurs total + session, **historique de blocage** avec horodatage
- Fonctionne avec **Spotify gratuit** — aucune permission sensible, aucune modification de votre app Spotify

## 🛡️ Sécurité

- **VirusTotal : 0/73 détections** — scan automatique à chaque release, rapport public joint
- **OAuth 2.0 PKCE** : aucun client secret, vérification CSRF, verifier jamais exposé au JS
- **Anti-XSS strict** : données API insérées uniquement via `textContent`, CSP `script-src 'self'`
- **Aucune permission Android sensible** — uniquement `INTERNET`
- Build **reproductible en CI publique** — l'APK publié correspond exactement à ce code source

## 🏗️ Architecture

| Couche | Rôle |
|--------|------|
| **Rust** | Moteur : OAuth PKCE, polling API Spotify, détection pubs, orchestration du mute |
| **WebView (HTML/CSS/JS)** | Toute l'interface — tokens de thème centralisés |
| **Kotlin** | Plugin volume Android uniquement (`VolumePlugin.kt`) |
| **Python** | Outillage CI : scan VirusTotal, patch anti-doublon du manifeste |

Détails complets : [AGENT.md](AGENT.md) et [[Architecture]](https://github.com/CypherDev121/SpotBlockAd/wiki/Architecture).

## ⚖️ Avertissement

Projet open source à but éducatif. Non affilié à Spotify AB. L'utilisation doit respecter les [conditions d'utilisation de Spotify](https://www.spotify.com/legal/end-user-agreement/). L'auteur n'est pas responsable d'éventuelles restrictions de compte.

## 📜 Licence

MIT — voir [LICENSE](LICENSE). Contributions bienvenues !
