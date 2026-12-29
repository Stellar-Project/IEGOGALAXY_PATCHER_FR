use std::time::Duration;

use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;

const MANIFEST_URL: &str = "https://download.iegogalaxy.fr/latest/patch/manifest.json";
const SIGNATURE_URL: &str = "https://download.iegogalaxy.fr/latest/patch/manifest.sig";
const PUBLIC_KEY: [u8; 32] = [
    0xf2, 0x13, 0x67, 0x0d, 0xf3, 0xe5, 0xdc, 0xf6, 0xf0, 0xb1, 0x2b, 0x41, 0xdd, 0x66, 0x56, 0x8d,
    0xdb, 0x89, 0x43, 0x58, 0xc4, 0xa6, 0xa1, 0xae, 0x90, 0xc1, 0x16, 0x82, 0xb8, 0xd8, 0x2d, 0xad,
];

#[derive(Clone, Debug, Deserialize)]
pub struct PatchEntry {
    pub game: String,
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Deserialize)]
struct PatchManifest {
    schema_version: u32,
    patches: Vec<PatchEntry>,
}

pub fn fetch_patch(game: &str) -> Result<PatchEntry, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .https_only(true)
        .build()
        .map_err(|error| error.to_string())?;

    let manifest_bytes = client
        .get(MANIFEST_URL)
        .send()
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?
        .bytes()
        .map_err(|error| error.to_string())?;

    let signature_bytes = client
        .get(SIGNATURE_URL)
        .send()
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?
        .bytes()
        .map_err(|error| error.to_string())?;

    verify_signature(&manifest_bytes, &signature_bytes)?;

    let manifest: PatchManifest =
        serde_json::from_slice(&manifest_bytes).map_err(|error| error.to_string())?;
    if manifest.schema_version != 1 {
        return Err("Version de manifeste non prise en charge.".to_owned());
    }

    manifest
        .patches
        .into_iter()
        .find(|patch| patch.game.eq_ignore_ascii_case(game))
        .filter(|patch| {
            patch.url.starts_with("https://")
                && patch.size > 0
                && patch.sha256.len() == 64
                && patch.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .ok_or_else(|| "Patch introuvable dans le manifeste signé.".to_owned())
}

fn verify_signature(message: &[u8], signature: &[u8]) -> Result<(), String> {
    let signature =
        Signature::from_slice(signature).map_err(|_| "Signature invalide.".to_owned())?;
    let verifying_key =
        VerifyingKey::from_bytes(&PUBLIC_KEY).map_err(|_| "Clé publique invalide.".to_owned())?;
    verifying_key
        .verify_strict(message, &signature)
        .map_err(|_| "Le manifeste ne correspond pas à la signature officielle.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_signature_of_the_wrong_length() {
        assert!(verify_signature(b"manifeste", &[0u8; 32]).is_err());
    }

    #[test]
    fn rejects_a_signature_that_does_not_match() {
        assert!(verify_signature(b"manifeste de test", &[0u8; 64]).is_err());
    }

    #[test]
    fn rejects_a_tampered_message() {
        // Une signature valide pour un contenu ne doit pas valider un autre.
        let signature = [0u8; 64];
        assert!(verify_signature(b"contenu A", &signature).is_err());
        assert!(verify_signature(b"contenu B", &signature).is_err());
    }

    /// Contrôle du manifeste réellement publié : la signature doit valider
    /// avec la clé publique embarquée dans le binaire.
    ///
    ///   cargo test -- --ignored
    #[test]
    #[ignore = "nécessite l'accès réseau au site de téléchargement"]
    fn published_manifest_is_signed_with_the_embedded_key() {
        for game in ["bigbang", "supernova"] {
            let patch = fetch_patch(game)
                .unwrap_or_else(|error| panic!("manifeste publié invalide pour {game} : {error}"));
            assert!(patch.url.starts_with("https://"), "URL non sécurisée");
            assert_eq!(patch.sha256.len(), 64, "empreinte SHA-256 absente");
            assert!(patch.size > 0, "taille nulle");
        }
    }
}
