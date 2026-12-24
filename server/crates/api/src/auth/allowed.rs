//! Who can log in on a server that is not open to everybody.

use std::{collections::HashSet, str::FromStr, sync::Arc};

/// Email addresses that get login codes. Upper and lower case are the same,
/// as for accounts.
#[derive(Clone)]
pub struct AllowedEmails(Arc<HashSet<String>>);

impl AllowedEmails {
    pub(super) fn contains(&self, email: &str) -> bool {
        self.0.contains(&email.to_lowercase())
    }
}

impl FromStr for AllowedEmails {
    type Err = anyhow::Error;

    /// Reads addresses separated by commas.
    fn from_str(list: &str) -> anyhow::Result<Self> {
        let mut emails = HashSet::new();
        for (i, email) in list.split(',').map(str::trim).enumerate() {
            if email.is_empty() {
                continue;
            }
            // Without the address: the message ends up in the log.
            anyhow::ensure!(
                email.parse::<lettre::Address>().is_ok(),
                "entry {} is not an email address",
                i + 1
            );
            emails.insert(email.to_lowercase());
        }
        anyhow::ensure!(!emails.is_empty(), "the list is empty");
        Ok(Self(Arc::new(emails)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_list_of_addresses() {
        let allowed: AllowedEmails = " Rider@Example.com, b@example.com,".parse().unwrap();
        assert!(allowed.contains("rider@example.com"));
        assert!(allowed.contains("B@example.com"));
        assert!(!allowed.contains("c@example.com"));
        for list in ["", ",", "a@example.com b@example.com", "rider"] {
            assert!(list.parse::<AllowedEmails>().is_err(), "{list:?}");
        }
    }
}
