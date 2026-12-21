#!/usr/bin/env python3
"""
Scan VirusTotal de SpotBlockAd.apk (API v3).

Usage:
    python tools/virustotal-scan.py <chemin-apk> <clé-api>

Affiche le nombre d'antivirus qui détectent le fichier et le rapport détaillé.
"""
import hashlib
import json
import sys
import time
import urllib.request
import urllib.error


def sha256_of(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def api(method, url, key, data=None, headers=None):
    req = urllib.request.Request(url, data=data, method=method)
    req.add_header("x-apikey", key)
    for k, v in (headers or {}).items():
        req.add_header(k, v)
    try:
        with urllib.request.urlopen(req, timeout=120) as resp:
            return json.loads(resp.read().decode())
    except urllib.error.HTTPError as e:
        body = e.read().decode(errors="replace")[:500]
        raise SystemExit(f"Erreur API VirusTotal HTTP {e.code}: {body}")


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    path, key = sys.argv[1], sys.argv[2]

    digest = sha256_of(path)
    print(f"SHA-256: {digest}")

    # 1. Le fichier est-il déjà connu de VirusTotal ?
    try:
        info = api("GET", f"https://www.virustotal.com/api/v3/files/{digest}", key)
    except SystemExit:
        info = None

    if info is None:
        # 2. Upload (les fichiers > 32 Mo nécessitent une URL d'upload spéciale)
        import os
        size = os.path.getsize(path)
        print(f"Fichier inconnu, upload en cours ({size/1048576:.1f} Mo)...")
        if size > 32 * 1024 * 1024:
            up = api("GET", "https://www.virustotal.com/api/v3/files/upload_url", key)
            upload_url = up["data"]
        else:
            upload_url = "https://www.virustotal.com/api/v3/files"

        boundary = "----vtboundary"
        with open(path, "rb") as f:
            content = f.read()
        body = (
            f"--{boundary}\r\n"
            f'Content-Disposition: form-data; name="file"; filename="SpotBlockAd.apk"\r\n'
            f"Content-Type: application/vnd.android.package-archive\r\n\r\n"
        ).encode() + content + f"\r\n--{boundary}--\r\n".encode()
        api("POST", upload_url, key, data=body,
            headers={"Content-Type": f"multipart/form-data; boundary={boundary}"})
        print("Upload terminé, analyse en cours (1-3 min)...")

        # 3. Attendre la fin de l'analyse
        for _ in range(40):
            time.sleep(15)
            try:
                info = api("GET", f"https://www.virustotal.com/api/v3/files/{digest}", key)
                stats = info["data"]["attributes"]["last_analysis_stats"]
                if stats.get("undetected", 0) + stats.get("malicious", 0) > 0:
                    break
            except SystemExit:
                continue

    if info is None:
        raise SystemExit("Analyse indisponible - réessayez plus tard.")

    stats = info["data"]["attributes"]["last_analysis_stats"]
    results = info["data"]["attributes"]["last_analysis_results"]
    total = sum(stats.values())
    print(f"\n=== Résultat: {stats.get('malicious',0)}/{total} détections "
          f"(suspect: {stats.get('suspicious',0)}, sain: {stats.get('undetected',0)}, "
          f"non-analysé: {stats.get('type-unsupported',0)+stats.get('failure',0)}) ===\n")

    flagged = {k: v for k, v in results.items() if v["category"] in ("malicious", "suspicious")}
    if flagged:
        print("Antivirus qui signalent le fichier:")
        for name, r in sorted(flagged.items()):
            print(f"  - {name}: {r['result']} ({r['category']})")
        sys.exit(2)
    print("Aucune détection: le fichier est reconnu sain par tous les antivirus.")
    print(f"Rapport complet: https://www.virustotal.com/gui/file/{digest}")


if __name__ == "__main__":
    main()
