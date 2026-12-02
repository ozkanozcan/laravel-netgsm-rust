//! Typed errors for the NetGSM client and the notification channel.

use std::fmt;

use crate::messages;
use crate::phone::PhoneError;

/// Result type used across the crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Which NetGSM REST v2 endpoint produced a response code; the same code can differ by endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Endpoint {
    /// `/sms/rest/v2/send`
    Send,
    /// `/sms/rest/v2/otp`
    Otp,
    /// `/sms/rest/v2/cancel`
    Cancel,
    /// `/balance`
    Balance,
}

impl fmt::Display for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Send => "send",
            Self::Otp => "otp",
            Self::Cancel => "cancel",
            Self::Balance => "balance",
        })
    }
}

/// Everything that can go wrong while sending through NetGSM.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// NetGSM answered with an error code.
    #[error(transparent)]
    Api(#[from] ApiError),
    /// The channel or client is not configured correctly.
    #[error(transparent)]
    Channel(#[from] ChannelError),
    /// A phone number is not a Turkish mobile number.
    #[error(transparent)]
    Phone(#[from] PhoneError),
    /// The request never produced a NetGSM answer (connection, timeout, TLS, invalid body).
    #[error("NetGSM request failed: {0}")]
    Http(#[source] reqwest::Error),
    /// The HTTP client could not be built, for example because of an invalid proxy URL.
    #[error("Invalid NetGSM client configuration: {0}")]
    Config(String),
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        Self::Http(error.without_url())
    }
}

impl Error {
    /// The NetGSM response code when this is an [`ApiError`].
    #[must_use]
    pub fn netgsm_code(&self) -> Option<&str> {
        match self {
            Self::Api(error) => Some(error.code()),
            _ => None,
        }
    }
}

/// An error code answered by NetGSM.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("NetGSM API Error [{code}]: {}", self.message())]
pub struct ApiError {
    endpoint: Endpoint,
    code: String,
    description: Option<String>,
    http_status: Option<u16>,
}

impl ApiError {
    /// Create an error from a response code and the description NetGSM sent with it.
    #[must_use]
    pub fn new(endpoint: Endpoint, code: impl Into<String>, description: Option<String>) -> Self {
        Self {
            endpoint,
            code: code.into(),
            description: description.filter(|text| !text.is_empty()),
            http_status: None,
        }
    }

    /// Attach the HTTP status of the response.
    #[must_use]
    pub fn with_http_status(mut self, status: u16) -> Self {
        self.http_status = Some(status);
        self
    }

    /// The NetGSM response code, for example `"30"`.
    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }

    /// The endpoint that answered.
    #[must_use]
    pub fn endpoint(&self) -> Endpoint {
        self.endpoint
    }

    /// The HTTP status of the response, when known.
    #[must_use]
    pub fn http_status(&self) -> Option<u16> {
        self.http_status
    }

    /// The description NetGSM sent, when it sent one.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// A readable English message: the documented text for the code, else NetGSM's own description.
    #[must_use]
    pub fn message(&self) -> &str {
        messages::describe(self.endpoint, &self.code)
            .map(|known| known.en)
            .or(self.description.as_deref())
            .unwrap_or(messages::UNKNOWN_API_ERROR)
    }

    /// A readable Turkish message: the documented text for the code, else NetGSM's own description.
    #[must_use]
    pub fn message_tr(&self) -> &str {
        messages::describe(self.endpoint, &self.code)
            .map(|known| known.tr)
            .or(self.description.as_deref())
            .unwrap_or(messages::tr::UNKNOWN_API_ERROR)
    }

    /// Code `30`: wrong credentials, no API access or an unauthorized IP.
    #[must_use]
    pub fn is_auth_error(&self) -> bool {
        self.code == "30"
    }

    /// Codes `40` and `41`: the message header is not defined or not valid.
    #[must_use]
    pub fn is_invalid_header(&self) -> bool {
        matches!(self.code.as_str(), "40" | "41") && matches!(self.endpoint, Endpoint::Send | Endpoint::Otp)
    }

    /// Codes `80` and `85` on send: a sending rate limit was hit.
    #[must_use]
    pub fn is_rate_limit(&self) -> bool {
        self.endpoint == Endpoint::Send && matches!(self.code.as_str(), "80" | "85")
    }

    /// Code `70`: a parameter is wrong or missing.
    #[must_use]
    pub fn is_parameter_error(&self) -> bool {
        self.code == "70"
    }
}

/// A configuration or routing error raised before NetGSM is called.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChannelError {
    /// The notifiable type cannot receive NetGSM notifications.
    #[error("Notifiable [{0}] does not implement Receives<Netgsm>.")]
    InvalidNotifiable(String),
    /// `NETGSM_USERCODE` or `NETGSM_PASSWORD` is empty.
    #[error("{}", messages::MISSING_CREDENTIALS)]
    MissingCredentials,
    /// No message header on the message or in the configuration.
    #[error("{}", messages::MISSING_HEADER)]
    MissingHeader,
    /// No recipient on the message or from the notifiable.
    #[error("{}", messages::MISSING_RECIPIENT)]
    MissingRecipient,
    /// The message has no text.
    #[error("{}", messages::EMPTY_MESSAGE)]
    EmptyMessage,
    /// A bulk send was given no messages.
    #[error("{}", messages::NO_MESSAGES)]
    NothingToSend,
}

impl ChannelError {
    /// The Turkish version of this error's message.
    #[must_use]
    pub fn message_tr(&self) -> String {
        match self {
            Self::InvalidNotifiable(name) => format!("Alıcı [{name}] Receives<Netgsm> uygulamıyor."),
            Self::MissingCredentials => messages::tr::MISSING_CREDENTIALS.to_owned(),
            Self::MissingHeader => messages::tr::MISSING_HEADER.to_owned(),
            Self::MissingRecipient => messages::tr::MISSING_RECIPIENT.to_owned(),
            Self::EmptyMessage => messages::tr::EMPTY_MESSAGE.to_owned(),
            Self::NothingToSend => messages::tr::NO_MESSAGES.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documented_codes_have_readable_english_and_turkish_messages() {
        let error = ApiError::new(Endpoint::Send, "40", Some("raw".into()));

        assert!(error.message().contains("header"));
        assert!(error.message_tr().contains("başlığı"));
        assert!(error.is_invalid_header());
        assert_eq!(error.to_string(), format!("NetGSM API Error [40]: {}", error.message()));
    }

    #[test]
    fn the_same_code_differs_by_endpoint() {
        let send = ApiError::new(Endpoint::Send, "50", None);
        let otp = ApiError::new(Endpoint::Otp, "50", None);
        let cancel = ApiError::new(Endpoint::Cancel, "60", None);

        assert!(send.message().contains("IYS"));
        assert!(otp.message().contains("number"));
        assert!(cancel.message().contains("job id"));
    }

    #[test]
    fn unknown_codes_fall_back_to_the_server_description() {
        assert_eq!(
            ApiError::new(Endpoint::Send, "999", Some("odd".into())).message(),
            "odd"
        );
        assert_eq!(
            ApiError::new(Endpoint::Send, "999", None).message(),
            messages::UNKNOWN_API_ERROR
        );
    }

    #[test]
    fn predicates_follow_the_documented_codes() {
        assert!(ApiError::new(Endpoint::Send, "30", None).is_auth_error());
        assert!(ApiError::new(Endpoint::Send, "80", None).is_rate_limit());
        assert!(ApiError::new(Endpoint::Send, "85", None).is_rate_limit());
        assert!(!ApiError::new(Endpoint::Otp, "80", None).is_rate_limit());
        assert!(ApiError::new(Endpoint::Otp, "70", None).is_parameter_error());
    }
}
