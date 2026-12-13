//! Secrets in the OS keychain, one JSON entry per account under the app's identifier. No command returns them, so the
//! webview can't read them, unlike a store file.

use keyring::{Entry, Error};
use serde::de::DeserializeOwned;
use serde::Serialize;

/// `account`'s entry under the app's identifier.
fn entry(account: &str) -> Result<Entry, String> {
    Entry::new("com.idleberg.rinse-m8", account).map_err(|e| e.to_string())
}

/// The value saved for `account`, or none if there's no entry.
pub fn load<T: DeserializeOwned>(account: &str) -> Result<Option<T>, String> {
    match entry(account)?.get_password() {
        Ok(json) => serde_json::from_str(&json)
            .map(Some)
            .map_err(|e| e.to_string()),
        Err(Error::NoEntry) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Saves `value` as `account`'s entry, replacing any earlier one.
pub fn save<T: Serialize>(account: &str, value: &T) -> Result<(), String> {
    let json = serde_json::to_string(value).map_err(|e| e.to_string())?;

    entry(account)?
        .set_password(&json)
        .map_err(|e| e.to_string())
}

/// An entry that's already gone counts as deleted.
pub fn delete(account: &str) -> Result<(), String> {
    match entry(account)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Once;

    /// Swaps the OS keychain for an in-memory one. The native store is set up first, or it would replace the mock later.
    fn mock_keychain() {
        static MOCK: Once = Once::new();

        MOCK.call_once(|| {
            let _ = keyring::Entry::store_status();

            keyring_core::set_default_store(keyring_core::mock::Store::new().unwrap());
        });
    }

    #[test]
    fn a_saved_value_loads_back() {
        mock_keychain();
        save("round-trip", &vec!["hutch".to_owned()]).unwrap();

        assert_eq!(
            load::<Vec<String>>("round-trip"),
            Ok(Some(vec!["hutch".to_owned()]))
        );
    }

    #[test]
    fn an_account_without_an_entry_loads_nothing() {
        mock_keychain();

        assert_eq!(load::<String>("never-saved"), Ok(None));
    }

    #[test]
    fn a_deleted_value_is_gone() {
        mock_keychain();
        save("deleted", &"key").unwrap();
        delete("deleted").unwrap();

        assert_eq!(load::<String>("deleted"), Ok(None));
    }

    #[test]
    fn deleting_without_an_entry_succeeds() {
        mock_keychain();

        assert_eq!(delete("never-saved-either"), Ok(()));
    }
}
