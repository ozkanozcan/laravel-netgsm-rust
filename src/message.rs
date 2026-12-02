//! The message builder (`NetgsmMessage`) and the small value types it uses.

use std::fmt;
use std::str::FromStr;

use jiff::civil::DateTime;
use serde::{Deserialize, Serialize};

/// Character set of the message, NetGSM's `encoding` field.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Encoding {
    /// Send `encoding: "TR"` so Turkish characters (ç, ğ, ı, ö, ş, ü) arrive intact. This is the
    /// default, and it changes how NetGSM counts SMS length and price.
    #[default]
    Turkish,
    /// Send no `encoding` field: the standard GSM alphabet, where Turkish characters are replaced.
    Default,
}

impl fmt::Display for Encoding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Turkish => "TR",
            Self::Default => "DEFAULT",
        })
    }
}

/// The value of `NETGSM_ENCODING` was not `TR` or `DEFAULT`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Unknown encoding [{0}]. Use TR or DEFAULT.")]
pub struct UnknownEncoding(pub String);

impl FromStr for Encoding {
    type Err = UnknownEncoding;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "tr" | "turkish" => Ok(Self::Turkish),
            "default" | "gsm" | "ascii" | "" => Ok(Self::Default),
            _ => Err(UnknownEncoding(value.to_owned())),
        }
    }
}

/// Options shared by every message of one send request.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendOptions {
    /// Sender name (`msgheader`), overriding `NETGSM_HEADER`.
    pub header: Option<String>,
    /// Character set, overriding `NETGSM_ENCODING`.
    pub encoding: Option<Encoding>,
    /// Scheduled send time (`startdate`), Turkey local time.
    pub start_at: Option<DateTime>,
    /// Latest delivery time (`stopdate`), Turkey local time.
    pub stop_at: Option<DateTime>,
    /// Raw `iysfilter` value, overriding `NETGSM_IYS_FILTER`.
    pub iys_filter: Option<String>,
}

impl SendOptions {
    /// Empty options: everything comes from the configuration.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Override the sender name.
    #[must_use]
    pub fn header(mut self, header: impl Into<String>) -> Self {
        self.header = Some(header.into());
        self
    }

    /// Override the encoding.
    #[must_use]
    pub fn encoding(mut self, encoding: Encoding) -> Self {
        self.encoding = Some(encoding);
        self
    }

    /// Send at a later time (Turkey local time).
    #[must_use]
    pub fn start_at(mut self, at: DateTime) -> Self {
        self.start_at = Some(at);
        self
    }

    /// Do not deliver after this time (Turkey local time).
    #[must_use]
    pub fn stop_at(mut self, at: DateTime) -> Self {
        self.stop_at = Some(at);
        self
    }

    /// Override the raw `iysfilter` value.
    #[must_use]
    pub fn iys_filter(mut self, value: impl Into<String>) -> Self {
        self.iys_filter = Some(value.into());
        self
    }
}

/// One SMS: text plus optional recipient and [`SendOptions`].
///
/// ```
/// use laravel_netgsm::NetgsmMessage;
///
/// let message = NetgsmMessage::create("Siparişiniz yola çıktı").header("MYBRAND");
/// assert_eq!(message.get_text(), Some("Siparişiniz yola çıktı"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetgsmMessage {
    text: Option<String>,
    to: Option<String>,
    options: SendOptions,
}

impl NetgsmMessage {
    /// An empty message (text unset).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A message with the given text.
    #[must_use]
    pub fn create(text: impl Into<String>) -> Self {
        Self::new().text(text)
    }

    /// Set the text.
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Send to this number instead of the notifiable's route.
    #[must_use]
    pub fn to(mut self, number: impl Into<String>) -> Self {
        self.to = Some(number.into());
        self
    }

    /// Override the sender name.
    #[must_use]
    pub fn header(mut self, header: impl Into<String>) -> Self {
        self.options.header = Some(header.into());
        self
    }

    /// Override the encoding.
    #[must_use]
    pub fn encoding(mut self, encoding: Encoding) -> Self {
        self.options.encoding = Some(encoding);
        self
    }

    /// Schedule the message (Turkey local time).
    #[must_use]
    pub fn start_at(mut self, at: DateTime) -> Self {
        self.options.start_at = Some(at);
        self
    }

    /// Do not deliver after this time (Turkey local time).
    #[must_use]
    pub fn stop_at(mut self, at: DateTime) -> Self {
        self.options.stop_at = Some(at);
        self
    }

    /// Override the raw `iysfilter` value.
    #[must_use]
    pub fn iys_filter(mut self, value: impl Into<String>) -> Self {
        self.options.iys_filter = Some(value.into());
        self
    }

    /// The text, when set.
    #[must_use]
    pub fn get_text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// The recipient override, when set.
    #[must_use]
    pub fn get_to(&self) -> Option<&str> {
        self.to.as_deref()
    }

    /// The send options.
    #[must_use]
    pub fn options(&self) -> &SendOptions {
        &self.options
    }
}

impl From<&str> for NetgsmMessage {
    fn from(text: &str) -> Self {
        Self::create(text)
    }
}

impl From<String> for NetgsmMessage {
    fn from(text: String) -> Self {
        Self::create(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoding_parses_like_the_env_variable() {
        assert_eq!("TR".parse(), Ok(Encoding::Turkish));
        assert_eq!("turkish".parse(), Ok(Encoding::Turkish));
        assert_eq!("default".parse(), Ok(Encoding::Default));
        assert!("utf-16".parse::<Encoding>().is_err());
    }

    #[test]
    fn the_builder_sets_everything() {
        let at = jiff::civil::date(2026, 12, 24).at(9, 30, 0, 0);
        let message = NetgsmMessage::create("hi")
            .to("0532 123 45 67")
            .header("BRAND")
            .encoding(Encoding::Default)
            .start_at(at);

        assert_eq!(message.get_to(), Some("0532 123 45 67"));
        assert_eq!(message.options().header.as_deref(), Some("BRAND"));
        assert_eq!(message.options().start_at, Some(at));
    }
}
