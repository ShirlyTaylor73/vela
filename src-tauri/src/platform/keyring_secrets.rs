//! API keys in the system keyring: Keychain on macOS, Secret Service on Linux.
//! There is no plaintext fallback: if the keyring is unavailable, saving fails
//! with an error and loading reports "no key".
//!
//! `settings::load` runs often and reads every key, so results (including "no
//! key") are cached in memory. Otherwise macOS could ask for permission again
//! and again.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

static CACHE: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

fn cached(id: &str) -> Option<String> {
    CACHE.lock().ok()?.as_ref()?.get(id).cloned()
}

fn remember(id: String, value: String) {
    if let Ok(mut guard) = CACHE.lock() {
        guard.get_or_insert_with(HashMap::new).insert(id, value);
    }
}

pub fn load(dir: &Path, name: &str) -> String {
    let id = backend::id(dir, name);
    if let Some(value) = cached(&id) {
        return value;
    }
    let value = backend::get(&id).unwrap_or_default().trim().to_string();
    remember(id, value.clone());
    value
}

pub fn store(dir: &Path, name: &str, value: &str) -> Result<(), String> {
    let value = value.trim();
    let id = backend::id(dir, name);
    if value.is_empty() {
        backend::remove(&id)?;
    } else {
        backend::set(&id, value)?;
    }
    remember(id, value.to_string());
    Ok(())
}

pub fn discard(dir: &Path, name: &str) -> Result<(), String> {
    store(dir, name, "")
}

#[cfg(not(test))]
mod backend {
    use std::path::Path;

    use keyring::{Entry, Error};

    const SERVICE: &str = "com.vela.desktop";

    pub fn id(_dir: &Path, name: &str) -> String {
        name.to_string()
    }

    /// The Linux backend blocks on D-Bus, which must not happen on an async
    /// runtime thread, so every call gets a plain thread.
    fn with_entry<T: Send + 'static>(
        id: &str,
        f: impl FnOnce(Entry) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        let id = id.to_string();
        std::thread::spawn(move || Entry::new(SERVICE, &id).and_then(f))
            .join()
            .unwrap_or(Err(Error::NoDefaultStore))
    }

    pub fn get(id: &str) -> Option<String> {
        with_entry(id, |entry| entry.get_password()).ok()
    }

    pub fn set(id: &str, value: &str) -> Result<(), String> {
        let value = value.to_string();
        with_entry(id, move |entry| entry.set_password(&value)).map_err(describe)
    }

    pub fn remove(id: &str) -> Result<(), String> {
        match with_entry(id, |entry| entry.delete_credential()) {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(err) => Err(describe(err)),
        }
    }

    fn describe(err: Error) -> String {
        if cfg!(target_os = "macos") {
            format!("无法访问钥匙串，Key 没有保存：{err}")
        } else {
            format!("无法访问系统密钥环（Secret Service），Key 没有保存：{err}")
        }
    }
}

/// Tests must not touch the developer's real keyring.
#[cfg(test)]
mod backend {
    use std::collections::HashMap;
    use std::path::Path;
    use std::sync::Mutex;

    static STORE: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

    pub fn id(dir: &Path, name: &str) -> String {
        format!("{}#{name}", dir.display())
    }

    pub fn get(id: &str) -> Option<String> {
        STORE.lock().unwrap().as_ref()?.get(id).cloned()
    }

    pub fn set(id: &str, value: &str) -> Result<(), String> {
        STORE
            .lock()
            .unwrap()
            .get_or_insert_with(HashMap::new)
            .insert(id.into(), value.into());
        Ok(())
    }

    pub fn remove(id: &str) -> Result<(), String> {
        if let Some(map) = STORE.lock().unwrap().as_mut() {
            map.remove(id);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_keys_are_cached_updated_and_removed() {
        let dir = Path::new("keyring-secrets-test");
        assert_eq!(load(dir, "selftest"), "");
        store(dir, "selftest", " sample-key ").unwrap();
        assert_eq!(load(dir, "selftest"), "sample-key");
        store(dir, "selftest", "second").unwrap();
        assert_eq!(load(dir, "selftest"), "second");
        discard(dir, "selftest").unwrap();
        assert_eq!(load(dir, "selftest"), "");
    }
}
