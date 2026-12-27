//! Where the API keys are kept: the keyring of the desktop (the Secret
//! Service that GNOME Keyring, KWallet and KeePassXC offer), never a file
//! of Auri's.
//!
//! On a desktop without a keyring a key is kept in memory, until Auri
//! ends: the user is told so when they set one.

use crate::provider::Provider;
use futures_util::StreamExt;
use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::Mutex;
use std::time::Duration;
use zbus::{Connection, DBusError, MatchRule, MessageStream, OwnedObjectPath, OwnedVariant, Variant};

const SERVICE: &str = "org.freedesktop.secrets";
const PATH: &str = "/org/freedesktop/secrets";
const DEFAULT_COLLECTION: &str = "/org/freedesktop/secrets/aliases/default";
const IFACE_SERVICE: &str = "org.freedesktop.Secret.Service";
const IFACE_COLLECTION: &str = "org.freedesktop.Secret.Collection";
const IFACE_ITEM: &str = "org.freedesktop.Secret.Item";
const IFACE_PROMPT: &str = "org.freedesktop.Secret.Prompt";

/// How long the keyring may take to answer, and the user to unlock it.
const ANSWER: Duration = Duration::from_secs(10);
const UNLOCK: Duration = Duration::from_secs(120);

/// Why a key was not read or kept.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum KeyringError {
    /// The desktop has no keyring.
    #[error("the desktop has no keyring")]
    Absent,
    /// The keyring stayed locked: the user closed its question.
    #[error("the keyring is locked")]
    Locked,
    #[error("the keyring failed: {0}")]
    Failed(String),
}

/// A secret as the Secret Service passes it: the session, parameters, the value, its type.
type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

/// What marks a key of Auri Agent in the keyring.
fn attributes(provider: Provider) -> HashMap<&'static str, &'static str> {
    HashMap::from([("application", "auri"), ("purpose", "agent-api-key"), ("provider", provider.key())])
}

fn failed(e: impl std::fmt::Display) -> KeyringError {
    KeyringError::Failed(e.to_string())
}

/// The keyring of the desktop, over the session bus.
pub struct Keyring {
    bus: Connection,
    session: OwnedObjectPath,
}

impl Keyring {
    /// Open the keyring; [`KeyringError::Absent`] when the desktop has none.
    pub async fn open() -> Result<Keyring, KeyringError> {
        let bus = Connection::session().await.map_err(|_| KeyringError::Absent)?;
        // "plain": the secret crosses the session bus as it is, which only this user's programs read.
        let opened: Result<(OwnedVariant, OwnedObjectPath), KeyringError> =
            call(&bus, PATH, IFACE_SERVICE, "OpenSession", &("plain", Variant::from("")), ANSWER).await;
        match opened {
            Ok((_, session)) => Ok(Keyring { bus, session }),
            Err(KeyringError::Failed(why)) if why.contains("ServiceUnknown") || why.contains("NameHasNoOwner") || why.contains("NotSupported") => {
                Err(KeyringError::Absent)
            }
            Err(other) => Err(other),
        }
    }

    /// The items that hold the key of `provider`, unlocked.
    async fn items(&self, provider: Provider) -> Result<Vec<OwnedObjectPath>, KeyringError> {
        let (mut open, locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) =
            call(&self.bus, PATH, IFACE_SERVICE, "SearchItems", &(attributes(provider),), ANSWER).await?;
        if !locked.is_empty() {
            open.extend(self.unlock(locked).await?);
        }
        Ok(open)
    }

    async fn unlock(&self, locked: Vec<OwnedObjectPath>) -> Result<Vec<OwnedObjectPath>, KeyringError> {
        let (mut open, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) = call(&self.bus, PATH, IFACE_SERVICE, "Unlock", &(&locked,), ANSWER).await?;
        if prompt.as_str() != "/" {
            self.prompt(&prompt).await?;
            open = locked;
        }
        Ok(open)
    }

    /// Let the keyring ask the user (its password), and wait for the answer.
    async fn prompt(&self, prompt: &OwnedObjectPath) -> Result<(), KeyringError> {
        let rule = MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface(IFACE_PROMPT)
            .member("Completed")
            .path(prompt.as_str())
            .build()
            .map_err(failed)?;
        let mut answers = MessageStream::for_match_rule(rule, &self.bus, NonZeroUsize::new(4)).await.map_err(failed)?;
        let _: () = call(&self.bus, prompt.as_str(), IFACE_PROMPT, "Prompt", &("",), ANSWER).await?;
        match tokio::time::timeout(UNLOCK, answers.next()).await {
            Ok(Some(Ok(answer))) => match answer.body().deserialize::<(bool, OwnedVariant)>() {
                Ok((false, _)) => Ok(()),
                _ => Err(KeyringError::Locked),
            },
            _ => Err(KeyringError::Locked),
        }
    }

    /// Whether a key is kept for `provider`. A locked keyring says so without being unlocked: the user is asked nothing.
    pub async fn has(&self, provider: Provider) -> Result<bool, KeyringError> {
        let (open, locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) =
            call(&self.bus, PATH, IFACE_SERVICE, "SearchItems", &(attributes(provider),), ANSWER).await?;
        Ok(!open.is_empty() || !locked.is_empty())
    }

    /// The key kept for `provider`, when there is one.
    pub async fn get(&self, provider: Provider) -> Result<Option<String>, KeyringError> {
        let Some(item) = self.items(provider).await?.into_iter().next() else { return Ok(None) };
        let (secret,): (Secret,) = call(&self.bus, item.as_str(), IFACE_ITEM, "GetSecret", &(&self.session,), ANSWER).await?;
        Ok(String::from_utf8(secret.2).ok().filter(|key| !key.is_empty()))
    }

    /// Keep `key` for `provider`, in place of the one kept before.
    pub async fn set(&self, provider: Provider, key: &str) -> Result<(), KeyringError> {
        let label = format!("Auri Agent: {} API key", provider.name());
        let properties: HashMap<&str, Variant<'_>> = HashMap::from([
            ("org.freedesktop.Secret.Item.Label", Variant::from(label)),
            ("org.freedesktop.Secret.Item.Attributes", Variant::from(attributes(provider))),
        ]);
        let secret = (&self.session, Vec::<u8>::new(), key.as_bytes().to_vec(), "text/plain");
        let created: Result<(OwnedObjectPath, OwnedObjectPath), KeyringError> =
            call(&self.bus, DEFAULT_COLLECTION, IFACE_COLLECTION, "CreateItem", &(&properties, &secret, true), ANSWER).await;
        let prompt = match created {
            Ok((_, prompt)) => prompt,
            // A locked keyring: unlocked by the user, then asked once more.
            Err(KeyringError::Failed(why)) if why.contains("IsLocked") => {
                let collection = OwnedObjectPath::try_from(DEFAULT_COLLECTION).map_err(failed)?;
                self.unlock(vec![collection]).await?;
                let (_, prompt): (OwnedObjectPath, OwnedObjectPath) =
                    call(&self.bus, DEFAULT_COLLECTION, IFACE_COLLECTION, "CreateItem", &(&properties, &secret, true), ANSWER).await?;
                prompt
            }
            // A keyring that has no default collection yet (nobody kept a password in it): one is made, as
            // other programs make it; the keyring asks the user for its password.
            Err(KeyringError::Failed(why)) if ["NoSuchObject", "UnknownObject", "UnknownMethod", "UnknownInterface"].iter().any(|name| why.contains(name)) => {
                let made: HashMap<&str, Variant<'_>> = HashMap::from([("org.freedesktop.Secret.Collection.Label", Variant::from("Default"))]);
                let (_, asked): (OwnedObjectPath, OwnedObjectPath) =
                    call(&self.bus, PATH, IFACE_SERVICE, "CreateCollection", &(&made, "default"), ANSWER).await?;
                if asked.as_str() != "/" {
                    self.prompt(&asked).await?;
                }
                let (_, prompt): (OwnedObjectPath, OwnedObjectPath) =
                    call(&self.bus, DEFAULT_COLLECTION, IFACE_COLLECTION, "CreateItem", &(&properties, &secret, true), ANSWER).await?;
                prompt
            }
            Err(other) => return Err(other),
        };
        if prompt.as_str() != "/" {
            self.prompt(&prompt).await?;
        }
        Ok(())
    }

    /// Forget the key of `provider`.
    pub async fn delete(&self, provider: Provider) -> Result<(), KeyringError> {
        for item in self.items(provider).await? {
            let (prompt,): (OwnedObjectPath,) = call(&self.bus, item.as_str(), IFACE_ITEM, "Delete", &(), ANSWER).await?;
            if prompt.as_str() != "/" {
                self.prompt(&prompt).await?;
            }
        }
        Ok(())
    }
}

async fn call<B, R>(bus: &Connection, path: &str, interface: &str, method: &str, body: &B, within: Duration) -> Result<R, KeyringError>
where
    B: serde::Serialize + zbus::wire::DynamicType,
    R: serde::de::DeserializeOwned + zbus::Type,
{
    match tokio::time::timeout(within, bus.call_method(Some(SERVICE), path, Some(interface), method, body)).await {
        Err(_) => Err(KeyringError::Failed("no answer".into())),
        Ok(Err(e)) => Err(refused(e)),
        Ok(Ok(reply)) => reply.body().deserialize::<R>().map_err(failed),
    }
}

/// What a call was answered with: the name of the error only, never its text, which may hold what was sent.
fn refused(e: zbus::Error) -> KeyringError {
    match e {
        zbus::Error::MethodError(name, _, _) => KeyringError::Failed(name.to_string()),
        // The errors the D-Bus specification names.
        zbus::Error::FDO(e) => KeyringError::Failed(e.name().to_string()),
        e => failed(e),
    }
}

/// The keys, wherever they are kept: the keyring where the desktop has
/// one, memory where it has none.
pub struct Keys {
    keyring: Option<Keyring>,
    /// What is known of each provider's key: the key, or that none is kept.
    memory: Mutex<HashMap<Provider, Option<String>>>,
}

impl Keys {
    /// The keyring of the desktop, or memory when there is none.
    pub async fn open() -> Keys {
        let keyring = match Keyring::open().await {
            Ok(keyring) => Some(keyring),
            Err(e) => {
                tracing::info!("auri agent: API keys are kept in memory only: {e}");
                None
            }
        };
        Keys { keyring, memory: Mutex::default() }
    }

    /// Keys in memory only: for tests, and where no bus is wanted.
    pub fn in_memory() -> Keys {
        Keys { keyring: None, memory: Mutex::default() }
    }

    /// Whether keys outlive this run of Auri.
    pub fn lasting(&self) -> bool {
        self.keyring.is_some()
    }

    fn remembered(&self, provider: Provider) -> Option<Option<String>> {
        self.memory.lock().ok()?.get(&provider).cloned()
    }

    /// Whether a key is kept for the provider, for what only shows it (the
    /// chat's status, the settings): the keyring is not unlocked for that,
    /// so the user is asked for no password, and that it holds none is remembered.
    pub async fn has(&self, provider: Provider) -> bool {
        if let Some(known) = self.remembered(provider) {
            return known.is_some();
        }
        let Some(keyring) = &self.keyring else { return false };
        let has = keyring.has(provider).await;
        if let (Ok(false), Ok(mut memory)) = (&has, self.memory.lock()) {
            memory.insert(provider, None);
        }
        has.unwrap_or(false)
    }

    /// The key kept for the provider. The keyring is asked once: what it
    /// answered is remembered, a key or none (every request of a task
    /// needs the key, and a window that shows the chat asks every few
    /// seconds; a locked keyring asks the user each time it is asked).
    /// With `again`, a keyring that had no key is asked anew.
    pub async fn get(&self, provider: Provider, again: bool) -> Result<Option<String>, KeyringError> {
        match self.remembered(provider) {
            Some(Some(key)) => return Ok(Some(key)),
            Some(None) if !again => return Ok(None),
            _ => {}
        }
        let Some(keyring) = &self.keyring else { return Ok(None) };
        let key = keyring.get(provider).await;
        if let Ok(mut memory) = self.memory.lock() {
            memory.insert(provider, key.clone().ok().flatten());
        }
        key
    }

    /// Keep `key`; an empty one forgets the key kept. True when the key
    /// outlives this run of Auri: a keyring that could not keep it (it
    /// stayed locked, it failed) leaves the key in memory until Auri ends.
    pub async fn set(&self, provider: Provider, key: &str) -> Result<bool, KeyringError> {
        let key = key.trim();
        let mut lasting = self.keyring.is_some();
        if let Some(keyring) = &self.keyring {
            if key.is_empty() {
                keyring.delete(provider).await?;
            } else if let Err(error) = keyring.set(provider, key).await {
                // The name of what failed only: never the key.
                tracing::warn!(%error, "the keyring did not keep the key: it is kept until Auri ends");
                lasting = false;
            }
        }
        if let Ok(mut memory) = self.memory.lock() {
            memory.insert(provider, (!key.is_empty()).then(|| key.to_string()));
        }
        Ok(lasting)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn without_a_keyring_a_key_is_kept_until_auri_ends() {
        let keys = Keys::in_memory();
        assert!(!keys.lasting());
        assert_eq!(keys.get(Provider::Anthropic, false).await, Ok(None));
        assert!(!keys.has(Provider::Anthropic).await);
        keys.set(Provider::Anthropic, "  sk-one \n").await.unwrap();
        assert!(keys.has(Provider::Anthropic).await && !keys.has(Provider::Gemini).await);
        assert_eq!(keys.get(Provider::Anthropic, false).await, Ok(Some("sk-one".into())));
        assert_eq!(keys.get(Provider::OpenAi, true).await, Ok(None), "each provider has its own");
        keys.set(Provider::Anthropic, "").await.unwrap();
        assert_eq!(keys.get(Provider::Anthropic, false).await, Ok(None));
    }

    #[test]
    fn an_error_of_the_keyring_is_told_by_its_name_and_never_by_its_text() {
        let e = zbus::Error::FDO(Box::new(zbus::fdo::Error::InvalidArgs("sk-secret".into())));
        assert_eq!(refused(e), KeyringError::Failed("org.freedesktop.DBus.Error.InvalidArgs".into()));
    }

    #[test]
    fn a_key_is_marked_by_its_provider_in_the_keyring() {
        let marks = attributes(Provider::Gemini);
        assert_eq!((marks["application"], marks["purpose"], marks["provider"]), ("auri", "agent-api-key", "gemini"));
        assert_ne!(attributes(Provider::OpenAi), marks);
    }
}
