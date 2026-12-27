use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateCheck {
    pub is_duplicate: bool,
    pub seconds_since_last: Option<u64>,
}

pub struct SafetyGuard {
    recent_prints: HashMap<String, Instant>,
}

impl Default for SafetyGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl SafetyGuard {
    pub fn new() -> Self {
        Self {
            recent_prints: HashMap::new(),
        }
    }

    pub fn check_duplicate(&mut self, sha256: &str, window_secs: u64) -> DuplicateCheck {
        let now = Instant::now();
        self.recent_prints
            .retain(|_, ts| now.duration_since(*ts) < Duration::from_secs(300));

        if let Some(prev) = self.recent_prints.get(sha256) {
            let elapsed = now.duration_since(*prev).as_secs();
            if elapsed <= window_secs {
                return DuplicateCheck {
                    is_duplicate: true,
                    seconds_since_last: Some(elapsed),
                };
            }
        }
        DuplicateCheck {
            is_duplicate: false,
            seconds_since_last: None,
        }
    }

    pub fn record_print(&mut self, sha256: String) {
        self.recent_prints.insert(sha256, Instant::now());
    }
}

pub fn compute_file_sha256(path: &Path) -> anyhow::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 16384];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn compute_bytes_sha256(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}
