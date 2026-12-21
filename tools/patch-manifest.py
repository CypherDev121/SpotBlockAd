#!/usr/bin/env python3
"""Patch du AndroidManifest.xml généré par `tauri android init` (CI uniquement).

Correctifs anti-doublon :
1. Retire la catégorie LEANBACK_LAUNCHER (Android TV) — certains launchers
   indexent alors l'application en double (deux icônes).
2. Force android:launchMode="singleTask" sur la MainActivity — le retour OAuth
   spotblockad://auth rouvre l'instance existante au lieu d'en créer une seconde.
"""

import re
import sys

MANIFEST = 'src-tauri/gen/android/app/src/main/AndroidManifest.xml'

try:
    xml = open(MANIFEST, encoding='utf-8').read()
except FileNotFoundError:
    print(f'ERREUR: {MANIFEST} introuvable — scaffold non généré ?', file=sys.stderr)
    sys.exit(1)

original = xml

# 1. Supprime la catégorie LEANBACK_LAUNCHER
xml, n = re.subn(
    r'\s*<category\s+android:name="android\.intent\.category\.LEANBACK_LAUNCHER"\s*/>',
    '',
    xml,
)
print(f'LEANBACK_LAUNCHER retirées : {n}')

# 2. launchMode singleTask sur l'activité principale
if 'android:launchMode' not in xml:
    # Le nom généré par Tauri est ".MainActivity" (relatif au package)
    xml, n = re.subn(
        r'(<activity\b[^>]*?android:name="\.MainActivity")',
        lambda m: m.group(1) + '\n            android:launchMode="singleTask"',
        xml,
        count=1,
    )
    if n == 0:
        # Fallback : première balise <activity> quel que soit le format du nom
        xml, n = re.subn(
            r'(<activity\b)',
            lambda m: m.group(1) + '\n            android:launchMode="singleTask"',
            xml,
            count=1,
        )
    print(f'launchMode singleTask ajouté : {n}')
    if n == 0:
        print('ERREUR: aucune <activity> trouvée dans le manifeste', file=sys.stderr)
        sys.exit(1)
else:
    print('launchMode déjà présent, inchangé')

if xml != original:
    open(MANIFEST, 'w', encoding='utf-8').write(xml)
    print('--- manifeste patché ---')
    print(xml)
else:
    print('Aucune modification nécessaire')
