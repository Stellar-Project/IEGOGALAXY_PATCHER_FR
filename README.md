# IEGO Galaxy Patcher FR

Patcher multiplateforme en Rust et egui pour installer la traduction française d’Inazuma Eleven GO Galaxy sur les émulateurs Citra/Azahar ou une carte SD préparée avec Luma3DS.

## Fonctionnalités

- installation pour Big Bang et Supernova ;
- profils Citra, Azahar, carte SD 3DS et dossier personnalisé ;
- téléchargement HTTPS avec reprise HTTP Range ;
- manifeste officiel signé Ed25519 ;
- SHA-256 obligatoire avant extraction ;
- extraction ZIP sécurisée ;
- sauvegardes avec rétention configurable ;
- restauration de la dernière sauvegarde ;
- thème système, sombre ou clair ;
- journaux locaux ;
- releases Windows, Linux et macOS via GitHub Actions.

## Prérequis

- Rust stable et Cargo ;
- sous Linux, les bibliothèques GTK/X11/Wayland nécessaires à `eframe` et `rfd`.

## Lancer en développement

```sh
cargo run
```

`cargo run` garde le terminal ouvert tant que l’application tourne. Pour lancer le patcher sans terminal sous Windows :

```powershell
cargo build --release
Start-Process .\target\release\iego-galaxy-patcher.exe
```

## Vérifier et compiler

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

## Utilisation

1. Choisir Big Bang ou Supernova.
2. Choisir la destination : Citra, Azahar, carte SD ou dossier personnalisé.
3. Vérifier l’URL et le SHA-256. Le manifeste officiel signé les remplit automatiquement quand il est disponible.
4. Confirmer l’installation.

Le patcher installe uniquement le dossier `Romfs` du jeu :

- émulateur : `<dossier de mods>/Romfs` ;
- carte SD : `<racine SD>/luma/titles/<TitleID>/Romfs`.

Il ne modifie pas la ROM du jeu.

## Manifeste de patch

Le manifeste officiel est publié sur le site de téléchargement et contient :

- la version du patch ;
- l’URL publique de l’archive ;
- sa taille ;
- son SHA-256.

Il est signé Ed25519. Le patcher embarque uniquement la clé publique et refuse les métadonnées dont la signature est invalide.

## Thèmes

Dans les paramètres :

- **Système** suit le thème clair ou sombre de Windows, Linux ou macOS ;
- **Sombre** force le thème sombre ;
- **Clair** force le thème clair.

Le choix est conservé entre les lancements.

## Organisation du code

```text
src/
├── main.rs
├── lib.rs
├── manifest.rs             # Manifeste signé Ed25519
├── config.rs               # Préférences et thème
├── logging.rs              # Journaux
├── app/
│   ├── mod.rs              # État et tâches de fond
│   ├── install_page.rs     # Installation
│   ├── settings_page.rs    # Paramètres
│   ├── about_page.rs       # À propos
│   ├── sdcard.rs           # Détection des cartes SD
│   └── components.rs       # Composants UI
└── installer/
    ├── mod.rs              # Orchestration
    ├── download.rs         # Téléchargement et SHA-256
    ├── archive.rs          # Extraction ZIP
    ├── backup.rs           # Sauvegardes
    └── tests.rs            # Tests
```

## Limites actuelles

- les chemins proposés pour Citra et Azahar doivent être vérifiés selon la version de l’émulateur ;
- les signatures des exécutables et la notarisation macOS restent à configurer ;
- les anciens fichiers installés hors du dossier `Romfs` ne sont pas automatiquement nettoyés.

## Licence

Le projet est distribué sous licence GPL-3.0. Le patch de traduction reste la propriété de l’équipe IEGO Galaxy FR. Inazuma Eleven GO Galaxy appartient à Level-5.
