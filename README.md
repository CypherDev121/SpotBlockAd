# SpotBlockAd

**By CypherDev — v1.1.2**

[![Release](https://img.shields.io/github/v/release/CypherDev121/SpotBlockAd?display_name=tag&label=version&color=1db954)](https://github.com/CypherDev121/SpotBlockAd/releases)
[![VirusTotal](https://img.shields.io/badge/VirusTotal-0%2F73%20sain-success)](https://github.com/CypherDev121/SpotBlockAd/wiki/S%C3%A9curit%C3%A9)
[![License](https://img.shields.io/badge/licence-MIT-blue)](LICENSE)
[![CI](https://github.com/CypherDev121/SpotBlockAd/actions/workflows/android-release.yml/badge.svg)](https://github.com/CypherDev121/SpotBlockAd/actions)
[![Wiki](https://img.shields.io/badge/documentation-wiki-orange)](https://github.com/CypherDev121/SpotBlockAd/wiki)

Application Android open source écrite en **Rust** (Tauri 2) qui détecte automatiquement les publicités Spotify et **coupe le son pendant leur diffusion**, puis restaure votre volume exact dès que la musique reprend.

Interface **type Spotify** pour Android — vos playlists, lecteur plein écran, contrôles de lecture — dans un design **Modern Glass** animé.

---

## 📥 Téléchargement

> ### [⬇️ Télécharger SpotBlockAd.apk — dernière version](https://github.com/CypherDev121/SpotBlockAd/releases/latest)

- **APK universel** : arm64, armv7, x86, x86_64 — tous les appareils Android actuels
- **Android 7.0+** (API 24)
- Signé en release, **0/73 sur VirusTotal** (rapport joint à chaque release)

## 📖 Guide complet — Wiki

**Toute la documentation pas à pas est dans le [Wiki](https://github.com/CypherDev121/SpotBlockAd/wiki) :**

| Page | Contenu |
|------|---------|
| 📥 **[Installation](https://github.com/CypherDev121/SpotBlockAd/wiki/Installation)** | Installer l'APK étape par étape |
| 🔑 **[Configuration Spotify](https://github.com/CypherDev121/SpotBlockAd/wiki/Configuration-Spotify)** | Créer votre Client ID (**obligatoire, 2 min, gratuit**) |
| 🎵 **[Utilisation](https://github.com/CypherDev121/SpotBlockAd/wiki/Utilisation)** | Interface, lecture, blocage des pubs |
| 🛡️ **[Sécurité](https://github.com/CypherDev121/SpotBlockAd/wiki/S%C3%A9curit%C3%A9)** | PKCE, anti-XSS, preuves VirusTotal |
| 🔧 **[Dépannage](https://github.com/CypherDev121/SpotBlockAd/wiki/D%C3%A9pannage)** | Solutions aux problèmes fréquents |
| 🦀 **[Compilation](https://github.com/CypherDev121/SpotBlockAd/wiki/Compilation)** | Compiler l'APK vous-même |

## ⚡ Démarrage rapide

1. **Installez** `SpotBlockAd.apk` depuis [Releases](https://github.com/CypherDev121/SpotBlockAd/releases/latest)
2. **Créez votre Client ID Spotify** sur le [Dashboard Spotify](https://developer.spotify.com/dashboard) avec le redirect URI `spotblockad://auth` → [guide détaillé](https://github.com/CypherDev121/SpotBlockAd/wiki/Configuration-Spotify)
3. **Collez-le dans l'app** et connectez-vous — c'est parti !

## ✨ Fonctionnalités

- **Interface type Spotify** adaptée à Android : bibliothèque, playlists, mini-lecteur et lecteur plein écran
- **Blocage automatique des pubs** : détection en temps réel via l'API Spotify, sourdine pendant la pub, restauration exacte du volume ensuite
- **Contrôle de lecture** : play/pause, suivant/précédent, lancement de playlists (via Spotify Connect — Premium requis pour le contrôle, pas pour le blocage des pubs)
- **Barre de progression** en temps réel, pochettes d'album, titres, artistes
- **Statistiques** : pubs bloquées (total + session)
- Session persistante — connexion une seule fois

## 🛡️ Sécurité

- **VirusTotal : 0/73 détections** — scan automatique à chaque release, rapport public joint
- **OAuth 2.0 PKCE** : aucun client secret, vérification CSRF, verifier jamais exposé au JS
- **Anti-XSS strict** : données API insérées uniquement via `textContent`, CSP `script-src 'self'`
- **Aucune permission Android sensible** — uniquement `INTERNET`
- Build **reproductible en CI publique** — l'APK publié correspond exactement à ce code source

## 🏗️ Architecture

```
src/                    Frontend vanilla JS — UI glass type Spotify, anti-XSS
src-tauri/              Backend Rust
  src/lib.rs            État, commandes Tauri, polling, persistance chiffrée locale
  src/spotify.rs        Client API Spotify + OAuth PKCE
android-plugin/
  VolumePlugin.kt       Plugin Android — sourdine intelligente du volume
.github/workflows/      CI : build APK universel → zipalign → signature → scan VirusTotal → release
tools/                  Scan VirusTotal local
```

## 🤝 Contribution

Les contributions sont bienvenues ! Ouvrez une issue ou une pull request. La compilation se fait automatiquement en CI à chaque tag `v*`.

## ⚠️ Avertissement

Projet indépendant non affilié à Spotify AB. L'utilisation peut enfreindre les conditions d'utilisation de Spotify — utilisez sous votre propre responsabilité. L'app nécessite l'application Spotify officielle pour la lecture.

## Licence

[MIT](LICENSE) — © 2026 CypherDev
