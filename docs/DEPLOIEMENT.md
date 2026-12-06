# Déploiement des patchs et du manifeste

Cette procédure décrit les fichiers à publier sur le serveur qui héberge les archives de patch.

## Fichiers attendus

Pour chaque version de patch :

```text
patch_bigbang_fr.zip
patch_supernova_fr.zip
manifest.json
sha256sums.txt
```

Le manifeste est généré localement avec :

```sh
python tools/generate_patch_manifest.py \
  --bigbang patch_bigbang_fr.zip \
  --supernova patch_supernova_fr.zip \
  --version 1.0 \
  --base-url https://download.iegogalaxy.fr/latest/patch \
  --output manifest.json
```

Le manifeste contient pour chaque archive :

- le jeu ;
- la version ;
- l’URL publique ;
- la taille exacte ;
- le SHA-256.

## Publication

1. Téléverser les deux ZIP.
2. Téléverser `manifest.json` dans le même dossier.
3. Vérifier que les URL du manifeste répondent en HTTPS.
4. Ne jamais publier un hash sans publier l’archive correspondante.

## Sécurité prévue

La version actuelle du patcher demande le SHA-256 à l’utilisateur. L’étape suivante consiste à signer `manifest.json` avec une clé Ed25519 et à embarquer uniquement la clé publique dans le patcher. Le manifeste signé devra être préféré à un fichier `.sha256` isolé.

## Releases du patcher

Les releases GitHub sont générées par `.github/workflows/release.yml` :

- Windows x64 ;
- Linux x64 ;
- macOS Intel ;
- macOS Apple Silicon ;
- archive par plateforme ;
- fichier `SHA256SUMS.txt`.
