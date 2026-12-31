//! Optional local icon preferences. Only the ring's swatch is public. The
//! private map lives in a separate XGF3 envelope under the open ring's Vault
//! handle, so changing a badge never rewrites a key, catalog or backup.
use crate::{
    envelope::{Envelope, HEADER_ID},
    error::*,
    storage::{self, Store},
};
use gen_cypher::vault::Vault;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io::Read, path::Path};
use zeroize::Zeroize;

pub const MAGIC: &[u8; 8] = b"GCDCLR01";
const MAX_BYTES: u64 = 128 * 1024;

// Stable wire names and on-disk tags. The renderer owns the actual swatches.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[repr(u8)]
pub enum Color {
    #[default]
    Auto = 0,
    Blue = 1,
    Violet = 2,
    Mint = 3,
    Amber = 4,
    Pink = 5,
    Cyan = 6,
    Green = 7,
    Coral = 8,
}

fn palette_path(path: &Path) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".colors");
    name.into()
}

fn hint(bytes: &[u8]) -> Result<Color> {
    use Color::*;
    check(bytes.starts_with(MAGIC), INVALID)?;
    [Auto, Blue, Violet, Mint, Amber, Pink, Cyan, Green, Coral]
        .into_iter()
        .find(|color| Some(&(*color as u8)) == bytes.get(MAGIC.len()))
        .ok_or(INVALID)
}

#[derive(Serialize)]
pub struct RingHint {
    id: String,
    desktop: bool,
    color: Color,
}

pub fn hints(store: &Store, hardware: &[String], desktop: &[String]) -> Vec<RingHint> {
    // Read only the public prefix while locked. It is an untrusted visual
    // hint until the ring is opened and the entire header authenticated.
    let mut hints = Vec::new();
    for (ids, suffix, desktop) in [
        (hardware, ".kdb.colors", false),
        (desktop, ".kds.colors", true),
    ] {
        for id in ids {
            let mut prefix = [0; 9];
            if let Ok(path) = store.object(id, suffix)
                && let Ok(mut file) = storage::private_file(&path)
                && file.read_exact(&mut prefix).is_ok()
                && let Ok(color) = hint(&prefix)
                && color != Color::Auto
            {
                hints.push(RingHint {
                    id: id.clone(),
                    desktop,
                    color,
                });
            }
        }
    }
    hints
}

type KeyColors = BTreeMap<String, Color>;
#[derive(Default)]
pub struct Palette {
    pub ring: Color,
    keys: KeyColors,
    previous: Option<Vec<u8>>,
}

impl Drop for Palette {
    fn drop(&mut self) {
        for mut id in std::mem::take(&mut self.keys).into_keys() {
            id.zeroize();
        }
    }
}

// Borrow the existing handles. A distinct purpose, public color and ring ID
// form the authenticated header. No key material leaves the Vault.
fn envelope(ring: &Envelope, color: Color) -> Envelope {
    Envelope {
        header: [MAGIC.as_slice(), &[color as u8], &ring.header[HEADER_ID]].concat(),
        ..*ring
    }
}

impl Palette {
    pub fn key(&self, id: &str) -> Color {
        self.keys.get(id).copied().unwrap_or_default()
    }

    pub fn load(path: &Path, ring: &Envelope, vault: &Vault) -> Result<Self> {
        let bytes = storage::private_catalog(&palette_path(path), MAX_BYTES)?;
        let color = hint(&bytes)?;
        let env = envelope(ring, color);
        let body = bytes.strip_prefix(env.header.as_slice()).ok_or(INVALID)?;
        let keys: KeyColors = env.read_json(vault, body)?;
        check(
            keys.len() <= crate::keys::MAX_KEYS
                && keys.keys().all(|id| crate::profiles::valid_id(id)),
            INVALID,
        )?;
        Ok(Self {
            ring: color,
            keys,
            previous: Some(bytes),
        })
    }

    pub fn retain(&mut self, catalog: &crate::keys::Catalog) {
        if self.keys.is_empty() {
            return;
        }
        let ids = catalog
            .entries
            .iter()
            .map(|key| key.id.as_str())
            .collect::<std::collections::HashSet<_>>();
        self.keys.retain(|id, _| ids.contains(id.as_str()));
    }

    pub fn set_key(&mut self, id: &str, color: Color) {
        if color == Color::Auto {
            if let Some((mut old, _)) = self.keys.remove_entry(id) {
                old.zeroize();
            }
        } else {
            self.keys.insert(id.to_owned(), color);
        }
    }

    pub fn save(&mut self, path: &Path, ring: &Envelope, vault: &Vault) -> Result<()> {
        let env = envelope(ring, self.ring);
        let bytes = env.encode(vault, &self.keys)?;
        check(bytes.len() as u64 <= MAX_BYTES, LIMIT)?;
        storage::atomic(&palette_path(path), &bytes, self.previous.as_deref())?;
        self.previous = Some(bytes);
        Ok(())
    }
}
