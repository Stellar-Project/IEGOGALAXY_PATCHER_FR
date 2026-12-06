# IEGO Galaxy Patcher FR — refonte Rust

Version multiplateforme en **Rust + egui**, développée sur la branche `refonte-rust-egui`. L’interface utilise volontairement les contrôles standards d’egui : simple, lisible et sans habillage superflu.

Le projet sépare l’application, ses pages, les préférences et le moteur d’installation pour garder chaque partie compréhensible et testable.

Le moteur prend en charge les téléchargements HTTPS avec certificats vérifiés, reprise HTTP Range, SHA-256 obligatoire, taille d’archive plafonnée, pré-vérification de l’espace disque, extraction ZIP sécurisée, sauvegardes avec rétention configurable et restauration. Le profil SD installe `luma/titles/<TitleID>/Romfs`, tandis que les profils émulateur installent le dossier `Romfs` dans le dossier de mods.

## Prérequis

- Rust stable et Cargo
- Les dépendances natives nécessaires à `eframe` et `rfd` sur la distribution Linux utilisée

## Lancer en développement

```sh
cargo run
```

## Vérifier et compiler

```sh
cargo fmt --check
cargo test --locked
cargo build --release --locked
```

## Utilisation actuelle

1. Choisir Big Bang ou Supernova et un profil Citra, Azahar, carte SD ou dossier personnalisé.
2. Vérifier le dossier proposé et le corriger si nécessaire.
3. Dans « Source et intégrité », vérifier l’URL HTTPS et renseigner le SHA-256 officiel du ZIP — le champ vide ou invalide bloque l’installation.
4. Confirmer l’installation. Le patcher vérifie l’archive avant extraction et conserve une sauvegarde selon la rétention configurée.

Les paramètres sont conservés dans le dossier de configuration utilisateur du système. La sauvegarde la plus récente peut être restaurée depuis l’interface.

## État et limites

- Les URL par défaut reprennent celles publiées sur le site. Les SHA-256 sont publiés dans `https://download.iegogalaxy.fr/latest/patch/manifest.json` et `sha256sums.txt`.
- Le catalogue distant des versions, sa signature Ed25519 et l’auto-update du patcher ne sont pas encore intégrés.
- Les chemins Citra/Azahar sont des propositions selon le système ; vérifie-les avant la première installation.
- La sortie du programme est native à l’OS hôte. Les formats d’installation, signatures et notarisation des releases seront ajoutés ensuite.

La cible d’installation correspond au dossier de mods choisi par l’utilisateur (émulateur ou carte SD préparée pour Luma). Le programme ne modifie pas la ROM du jeu.

Le déploiement des archives et du manifeste est documenté dans [`docs/DEPLOIEMENT.md`](docs/DEPLOIEMENT.md). Les releases multiplateformes et leurs checksums sont générés par GitHub Actions.

## Organisation du code

```text
src/
├── main.rs                 # Entrée minimale
├── lib.rs                  # Démarrage de l’application
├── app/
│   ├── mod.rs              # État, navigation et tâches de fond
│   ├── install_page.rs     # Écran d’installation
│   ├── settings_page.rs   # Préférences
│   ├── about_page.rs      # À propos
│   └── components.rs      # Éléments UI partagés
├── config.rs               # Préférences persistantes
├── logging.rs              # Journaux
├── app/sdcard.rs           # Détection des cartes SD
└── installer/
    ├── mod.rs              # Orchestration de l’installation
    ├── download.rs         # Téléchargement HTTPS et SHA-256
    ├── archive.rs          # Extraction et validation du ZIP
    ├── backup.rs           # Sauvegardes et restauration
    └── tests.rs            # Tests du moteur
```
