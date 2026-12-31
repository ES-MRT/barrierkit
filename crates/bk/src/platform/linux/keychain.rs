use std::collections::HashMap;

use zbus::blocking::Connection;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};
use zeroize::{Zeroize, Zeroizing};

use crate::platform::linux::session_bus::Answer;
use crate::secrets::{Error, Item};

const SERVICE: &str = "org.freedesktop.secrets";
const SERVICE_PATH: &str = "/org/freedesktop/secrets";
const SERVICE_INTERFACE: &str = "org.freedesktop.Secret.Service";
const ITEM_INTERFACE: &str = "org.freedesktop.Secret.Item";
// Secret Service API 0.2 §“Collections”: the alias for the user's default collection.
const DEFAULT_COLLECTION: &str = "/org/freedesktop/secrets/aliases/default";
const NO_PROMPT: &str = "/";

pub type ItemPath = OwnedObjectPath;
pub type BusError = zbus::Error;

impl From<zbus::Error> for Error {
    fn from(error: zbus::Error) -> Self {
        Self::Bus(error)
    }
}

impl From<zbus::zvariant::Error> for Error {
    fn from(error: zbus::zvariant::Error) -> Self {
        Self::Bus(error.into())
    }
}

type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

pub struct Secrets {
    connection: Connection,
    session: OwnedObjectPath,
}

impl Secrets {
    // §“Transfer of Secrets”: the plain algorithm; the bus is local to the user.
    pub fn open() -> Result<Self, Error> {
        let connection = crate::platform::linux::blocking_session_bus()?;
        let reply = connection.call_method(
            Some(SERVICE),
            SERVICE_PATH,
            Some(SERVICE_INTERFACE),
            "OpenSession",
            &("plain", Value::from("")),
        )?;
        let (_, session): (OwnedValue, OwnedObjectPath) = reply.body().deserialize()?;
        Ok(Self {
            connection,
            session,
        })
    }

    fn call<B, R>(&self, path: &str, interface: &str, method: &str, body: &B) -> Result<R, Error>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
        R: for<'d> serde::Deserialize<'d> + zbus::zvariant::Type,
    {
        let reply =
            self.connection
                .call_method(Some(SERVICE), path, Some(interface), method, body)?;
        Ok(reply.body().deserialize()?)
    }

    // §“Prompts”: a prompt other than “/” is shown by the service, whose `Completed` tells when the person is done.
    fn prompted(&self, prompt: &OwnedObjectPath) -> Result<Option<OwnedValue>, Error> {
        if prompt.as_str() == NO_PROMPT {
            return Ok(None);
        }
        let completed = async_io::block_on(async {
            let proxy = zbus::Proxy::new_owned(
                self.connection.inner().clone(),
                SERVICE,
                prompt.clone(),
                "org.freedesktop.Secret.Prompt",
            )
            .await?;
            let answer = Answer::of(&proxy, "Completed").await?;
            // The window id of the parent; the specification leaves its form open.
            let _: () = proxy.call("Prompt", &"").await?;
            zbus::Result::Ok(answer.wait().await)
        })?;
        let (dismissed, result) = match completed {
            Some(completed) => completed.body().deserialize::<(bool, OwnedValue)>()?,
            None => return Err(Error::Locked),
        };
        match dismissed {
            true => Err(Error::Locked),
            false => Ok(Some(result)),
        }
    }

    fn property(&self, path: &str, name: &str) -> Result<OwnedValue, Error> {
        self.call(
            path,
            "org.freedesktop.DBus.Properties",
            "Get",
            &(ITEM_INTERFACE, name),
        )
    }

    pub fn search(&self, attributes: &HashMap<&str, &str>) -> Result<Vec<Item>, Error> {
        let (mut unlocked, locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) =
            self.call(SERVICE_PATH, SERVICE_INTERFACE, "SearchItems", attributes)?;
        if !locked.is_empty() {
            let (opened, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) =
                self.call(SERVICE_PATH, SERVICE_INTERFACE, "Unlock", &locked)?;
            let asked = self.prompted(&prompt)?;
            unlocked.extend(opened);
            if let Some(opened) = asked {
                unlocked.extend(Vec::<OwnedObjectPath>::try_from(opened)?);
            }
        }
        unlocked
            .into_iter()
            .map(|path| {
                let label = String::try_from(self.property(path.as_str(), "Label")?)?;
                let attributes = HashMap::<String, String>::try_from(
                    self.property(path.as_str(), "Attributes")?,
                )?;
                Ok(Item {
                    path,
                    label,
                    attributes,
                })
            })
            .collect()
    }

    pub fn secret(&self, item: &Item) -> Result<Zeroizing<Vec<u8>>, Error> {
        let (_, _, value, _): Secret = self.call(
            item.path.as_str(),
            ITEM_INTERFACE,
            "GetSecret",
            &self.session,
        )?;
        Ok(Zeroizing::new(value))
    }

    fn wrapped(&self, secret: &[u8]) -> Secret {
        (
            self.session.clone(),
            Vec::new(),
            secret.to_vec(),
            "text/plain".to_string(),
        )
    }

    pub fn create(
        &self,
        label: &str,
        attributes: &HashMap<&str, &str>,
        secret: &[u8],
    ) -> Result<(), Error> {
        let mut properties: HashMap<&str, Value> = HashMap::new();
        properties.insert("org.freedesktop.Secret.Item.Label", Value::from(label));
        properties.insert(
            "org.freedesktop.Secret.Item.Attributes",
            Value::from(attributes.clone()),
        );
        let mut wrapped = self.wrapped(secret);
        let created: Result<(OwnedObjectPath, OwnedObjectPath), Error> = self.call(
            DEFAULT_COLLECTION,
            "org.freedesktop.Secret.Collection",
            "CreateItem",
            &(properties, &wrapped, true),
        );
        wrapped.2.zeroize();
        self.prompted(&created?.1).map(|_| ())
    }

    pub fn set_secret(&self, item: &Item, secret: &[u8]) -> Result<(), Error> {
        let mut wrapped = self.wrapped(secret);
        let set: Result<(), Error> = self.call(
            item.path.as_str(),
            ITEM_INTERFACE,
            "SetSecret",
            &(&wrapped,),
        );
        wrapped.2.zeroize();
        set
    }

    pub fn delete(&self, item: &Item) -> Result<(), Error> {
        let prompt: OwnedObjectPath =
            self.call(item.path.as_str(), ITEM_INTERFACE, "Delete", &())?;
        self.prompted(&prompt).map(|_| ())
    }
}

impl Drop for Secrets {
    fn drop(&mut self) {
        let path = ObjectPath::from(&self.session);
        let _ = self.connection.call_method(
            Some(SERVICE),
            path,
            Some("org.freedesktop.Secret.Session"),
            "Close",
            &(),
        );
    }
}
