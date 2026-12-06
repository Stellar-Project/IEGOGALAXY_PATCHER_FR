# AGENTS.md

Ce document aide les assistants IA et contributeurs à travailler sur IEGO Galaxy Patcher FR.

## Objectif du projet

Application Rust + egui qui installe la traduction française d’Inazuma Eleven GO Galaxy sur des dossiers de mods Citra/Azahar ou une carte SD Luma3DS.

## Règles prioritaires

1. Ne jamais ajouter de mot de passe, token, clé privée, adresse IP privée ou information d’infrastructure.
2. Ne jamais désactiver HTTPS, la validation TLS ou la vérification SHA-256.
3. Ne jamais extraire un ZIP sans validation des chemins et refus des liens symboliques.
4. Garder les deux contrats d’installation :
   - émulateur/dossier : installer `Romfs` dans le dossier sélectionné ;
   - carte SD : installer sous `luma/titles/<TitleID>/Romfs`.
5. Le manifeste signé Ed25519 est la source officielle des URL, tailles et hashes.
6. Garder le code simple, lisible et proche des contrôles standard d’egui.

## Architecture

- `src/app/` : interface, état et pages.
- `src/installer/` : téléchargement, extraction, sauvegarde et restauration.
- `src/manifest.rs` : téléchargement et vérification du manifeste signé.
- `src/config.rs` : préférences persistantes.
- `src/logging.rs` : journaux locaux.

## Commandes utiles

```sh
cargo run
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

## Développement

- Utiliser Rust stable.
- Ajouter des tests pour toute modification du moteur d’installation.
- Tester les chemins sensibles et les noms de fichiers ZIP.
- Ne pas modifier la structure réelle des archives sans adapter les tests.
- Préserver la compatibilité Windows, Linux et macOS.
- Ne pas introduire de dépendance non maintenue sans justification.

## Checklist avant commit

- `cargo fmt --check` passe.
- `cargo clippy --locked --all-targets -- -D warnings` passe.
- `cargo test --locked` passe.
- Aucun fichier sensible n’est ajouté.
- Le README reste en français.
- Les URL publiques utilisent HTTPS.
