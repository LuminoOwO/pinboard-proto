//! Device tokens: one per device or browser, made with `pinboard-server token add <name>`.
//! Only a SHA-256 hash of each token is stored (`<data>/.server/tokens.json`).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Token {
    pub name: String,
    /// SHA-256 of the token, hex.
    pub hash: String,
    pub created: u64,
    #[serde(default)]
    pub last_used: u64,
}

pub struct Tokens {
    file: PathBuf,
    list: Mutex<Vec<Token>>,
}

pub fn hash(token: &str) -> String {
    Sha256::digest(token.trim().as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// A new random token: "pb_" + 40 characters from the system's random source.
fn new_token() -> std::io::Result<String> {
    let mut bytes = [0u8; 30];
    fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    Ok(format!("pb_{}", bytes.iter().map(|b| ALPHABET[*b as usize % ALPHABET.len()] as char).collect::<String>()))
}

impl Tokens {
    pub fn open(data: &Path) -> Tokens {
        let file = data.join(".server").join("tokens.json");
        let list = fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Tokens { file, list: Mutex::new(list) }
    }

    fn save(&self, list: &[Token]) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(list).map_err(|e| e.to_string())?;
        pinboard_core::write_atomic(&self.file, &bytes).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.file, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    /// Makes a token for `name` and returns it (shown once; only its hash is kept).
    pub fn add(&self, name: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("give the token a name, e.g. the device it's for".into());
        }
        let mut list = self.list.lock().unwrap();
        if list.iter().any(|t| t.name.eq_ignore_ascii_case(name)) {
            return Err(format!("there is already a token called '{name}' (remove it first)"));
        }
        let token = new_token().map_err(|e| format!("no random numbers: {e}"))?;
        list.push(Token { name: name.into(), hash: hash(&token), created: pinboard_core::now_ms(), last_used: 0 });
        self.save(&list)?;
        Ok(token)
    }

    pub fn remove(&self, name: &str) -> Result<(), String> {
        let mut list = self.list.lock().unwrap();
        let before = list.len();
        list.retain(|t| !t.name.eq_ignore_ascii_case(name.trim()));
        if list.len() == before {
            return Err(format!("no token called '{name}'"));
        }
        self.save(&list)
    }

    pub fn list(&self) -> Vec<Token> {
        self.list.lock().unwrap().clone()
    }

    /// The name of the device this token belongs to, if it's valid (and notes when it was used).
    pub fn check(&self, token: &str) -> Option<String> {
        if token.trim().is_empty() {
            return None;
        }
        let h = hash(token);
        let mut list = self.list.lock().unwrap();
        let t = list.iter_mut().find(|t| t.hash == h)?;
        let name = t.name.clone();
        let now = pinboard_core::now_ms();
        // Saving on every request would be wasteful; once an hour is enough for "last used".
        if now.saturating_sub(t.last_used) > 3_600_000 {
            t.last_used = now;
            let copy = list.clone();
            drop(list);
            let _ = self.save(&copy);
        }
        Some(name)
    }

    /// Re-reads the file (tokens added with the CLI while the server runs).
    pub fn reload(&self) {
        if let Some(l) = fs::read(&self.file).ok().and_then(|b| serde_json::from_slice::<Vec<Token>>(&b).ok()) {
            *self.list.lock().unwrap() = l;
        }
    }
}
