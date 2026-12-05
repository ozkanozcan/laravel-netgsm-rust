//! The NetGSM REST v2 client (`NetgsmClient`).

use std::fmt;
use std::sync::Once;
use std::time::Duration;

use jiff::civil::DateTime;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::error::{ApiError, ChannelError, Endpoint, Error, Result};
use crate::message::{Encoding, NetgsmMessage, SendOptions};
use crate::phone::PhoneNumber;

/// The public NetGSM API base URL.
pub const DEFAULT_API_URL: &str = "https://api.netgsm.com.tr";

/// Settings of a [`NetgsmClient`]; the equivalent of `config/netgsm.php`.
#[derive(Clone)]
pub struct ClientConfig {
    /// Subscriber number / API user (`NETGSM_USERCODE`).
    pub usercode: String,
    /// API password (`NETGSM_PASSWORD`).
    pub password: String,
    /// Default approved sender name, `msgheader` (`NETGSM_HEADER`).
    pub header: Option<String>,
    /// Default character set (`NETGSM_ENCODING`).
    pub encoding: Encoding,
    /// Optional application name, sent as `appname` (`NETGSM_APPNAME`).
    pub appname: Option<String>,
    /// Raw `iysfilter` value for commercial messages (`NETGSM_IYS_FILTER`).
    pub iys_filter: Option<String>,
    /// Raw `partnercode` value (`NETGSM_PARTNER_CODE`).
    pub partner_code: Option<String>,
    /// API base URL, overridable for proxies and tests (`NETGSM_API_URL`).
    pub api_url: String,
    /// Total request timeout (`NETGSM_TIMEOUT`).
    pub timeout: Duration,
    /// Connect timeout (`NETGSM_CONNECT_TIMEOUT`).
    pub connect_timeout: Duration,
    /// Optional proxy URL (`NETGSM_PROXY`).
    pub proxy: Option<String>,
    /// Emit a `tracing` debug event for every send (`NETGSM_LOGGING`). Message texts are never logged.
    pub logging: bool,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            usercode: String::new(),
            password: String::new(),
            header: None,
            encoding: Encoding::Turkish,
            appname: None,
            iys_filter: None,
            partner_code: None,
            api_url: DEFAULT_API_URL.to_owned(),
            timeout: Duration::from_secs(30),
            connect_timeout: Duration::from_secs(10),
            proxy: None,
            logging: false,
        }
    }
}

impl ClientConfig {
    /// Settings with credentials and defaults for everything else.
    #[must_use]
    pub fn new(usercode: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            usercode: usercode.into(),
            password: password.into(),
            ..Self::default()
        }
    }

    /// Set the default sender name.
    #[must_use]
    pub fn header(mut self, header: impl Into<String>) -> Self {
        self.header = Some(header.into());
        self
    }

    /// Set the API base URL.
    #[must_use]
    pub fn api_url(mut self, url: impl Into<String>) -> Self {
        self.api_url = url.into();
        self
    }
}

impl fmt::Debug for ClientConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientConfig")
            .field("usercode", &self.usercode)
            .field(
                "password",
                &if self.password.is_empty() {
                    "<unset>"
                } else {
                    "<redacted>"
                },
            )
            .field("header", &self.header)
            .field("encoding", &self.encoding)
            .field("api_url", &self.api_url)
            .finish_non_exhaustive()
    }
}

/// NetGSM's answer to a send request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SendReceipt {
    /// Response code: `00`, or `01` / `02` when NetGSM corrected a date.
    pub code: String,
    /// NetGSM's description.
    pub description: Option<String>,
    /// The job id, used to cancel a scheduled send or to query reports.
    pub job_id: Option<String>,
    /// How many messages were submitted.
    pub messages: usize,
}

/// One balance entry from the balance endpoint.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BalanceEntry {
    /// Package or credit name, when NetGSM sends one.
    pub name: Option<String>,
    /// The amount.
    pub amount: f64,
}

/// NetGSM's answer to a balance query.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Balance {
    /// Parsed entries.
    pub entries: Vec<BalanceEntry>,
    /// The full response, in case the shape differs from what is parsed.
    pub raw: Value,
}

impl Balance {
    /// Sum of all entries.
    #[must_use]
    pub fn total(&self) -> f64 {
        self.entries.iter().map(|entry| entry.amount).sum()
    }
}

/// An async client for the NetGSM REST v2 API.
///
/// Cloning is cheap and shares the connection pool.
#[derive(Clone)]
pub struct NetgsmClient {
    config: ClientConfig,
    client: reqwest::Client,
}

impl fmt::Debug for NetgsmClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NetgsmClient")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl NetgsmClient {
    /// Build a client from the given settings.
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when the HTTP client cannot be built, for example because the proxy URL
    /// is invalid.
    pub fn new(mut config: ClientConfig) -> Result<Self> {
        install_tls_provider();

        config.api_url = config.api_url.trim_end_matches('/').to_owned();

        let mut builder = reqwest::Client::builder()
            .timeout(config.timeout)
            .connect_timeout(config.connect_timeout);

        if let Some(proxy) = config.proxy.as_deref().filter(|proxy| !proxy.is_empty()) {
            let proxy = reqwest::Proxy::all(proxy).map_err(|error| Error::Config(error.without_url().to_string()))?;
            builder = builder.proxy(proxy);
        }

        let client = builder
            .build()
            .map_err(|error| Error::Config(error.without_url().to_string()))?;

        Ok(Self { config, client })
    }

    /// The settings this client was built with.
    #[must_use]
    pub fn config(&self) -> &ClientConfig {
        &self.config
    }

    /// Send one message to one number.
    ///
    /// # Errors
    ///
    /// [`Error::Phone`] for an invalid number, [`ChannelError`] for missing credentials, header or
    /// text, [`Error::Api`] when NetGSM refuses, [`Error::Http`] when it cannot be reached.
    pub async fn send(&self, number: &str, message: impl Into<NetgsmMessage>) -> Result<SendReceipt> {
        self.send_to_many([number], message).await
    }

    /// Send the same text to many numbers in one request (1:n).
    ///
    /// # Errors
    ///
    /// See [`send`](Self::send). Any invalid number fails the whole call before NetGSM is contacted.
    pub async fn send_to_many<I, N>(&self, numbers: I, message: impl Into<NetgsmMessage>) -> Result<SendReceipt>
    where
        I: IntoIterator<Item = N>,
        N: AsRef<str>,
    {
        let message = message.into();
        let text = message
            .get_text()
            .filter(|text| !text.is_empty())
            .ok_or(ChannelError::EmptyMessage)?;
        let entries = numbers.into_iter().map(|number| (number, text)).collect::<Vec<_>>();

        self.send_bulk(entries, message.options()).await
    }

    /// Send a different text to each number in one request (n:n).
    ///
    /// # Errors
    ///
    /// [`ChannelError::NothingToSend`] for an empty list, otherwise see [`send`](Self::send).
    pub async fn send_bulk<I, N, T>(&self, messages: I, options: &SendOptions) -> Result<SendReceipt>
    where
        I: IntoIterator<Item = (N, T)>,
        N: AsRef<str>,
        T: AsRef<str>,
    {
        self.ensure_credentials()?;

        let mut entries = Vec::new();

        for (number, text) in messages {
            if text.as_ref().is_empty() {
                return Err(ChannelError::EmptyMessage.into());
            }

            entries.push(json!({
                "msg": text.as_ref(),
                "no": PhoneNumber::parse(number.as_ref())?.national(),
            }));
        }

        if entries.is_empty() {
            return Err(ChannelError::NothingToSend.into());
        }

        let count = entries.len();
        let header = self.resolve_header(options)?;
        let mut body = Map::new();

        body.insert("msgheader".into(), json!(header));
        body.insert("messages".into(), Value::Array(entries));

        if options.encoding.unwrap_or(self.config.encoding) == Encoding::Turkish {
            body.insert("encoding".into(), json!("TR"));
        }

        if let Some(filter) = options
            .iys_filter
            .as_ref()
            .or(self.config.iys_filter.as_ref())
            .filter(|v| !v.is_empty())
        {
            body.insert("iysfilter".into(), json!(filter));
        }

        if let Some(code) = self.config.partner_code.as_ref().filter(|v| !v.is_empty()) {
            body.insert("partnercode".into(), json!(code));
        }

        self.insert_appname(&mut body);

        if let Some(at) = options.start_at {
            body.insert("startdate".into(), json!(format_date(at)));
        }

        if let Some(at) = options.stop_at {
            body.insert("stopdate".into(), json!(format_date(at)));
        }

        if self.config.logging {
            tracing::debug!(header, messages = count, "[LaravelNetgsm] Sending SMS");
        }

        let response = self
            .post(Endpoint::Send, "/sms/rest/v2/send", Value::Object(body))
            .await?;

        Ok(SendReceipt {
            code: response.code,
            description: response.description,
            job_id: response.job_id,
            messages: count,
        })
    }

    /// Send a one-time-password SMS through the OTP endpoint (`/sms/rest/v2/otp`).
    ///
    /// The OTP endpoint takes a single number and text and does not use `encoding`.
    ///
    /// # Errors
    ///
    /// See [`send`](Self::send).
    pub async fn send_otp(&self, number: &str, text: &str, options: &SendOptions) -> Result<SendReceipt> {
        self.ensure_credentials()?;

        if text.is_empty() {
            return Err(ChannelError::EmptyMessage.into());
        }

        let header = self.resolve_header(options)?;
        let mut body = Map::new();

        body.insert("msgheader".into(), json!(header));
        body.insert("msg".into(), json!(text));
        body.insert("no".into(), json!(PhoneNumber::parse(number)?.national()));
        self.insert_appname(&mut body);

        if self.config.logging {
            tracing::debug!(header, "[LaravelNetgsm] Sending OTP SMS");
        }

        let response = self
            .post(Endpoint::Otp, "/sms/rest/v2/otp", Value::Object(body))
            .await?;

        Ok(SendReceipt {
            code: response.code,
            description: response.description,
            job_id: response.job_id,
            messages: 1,
        })
    }

    /// Resolve the recipient and send, the way the notification channel does.
    ///
    /// The number is the message's own [`to`](NetgsmMessage::to) override, else `route`.
    ///
    /// # Errors
    ///
    /// [`ChannelError::MissingRecipient`] when neither is set, otherwise see [`send`](Self::send).
    pub async fn deliver(&self, route: Option<&str>, message: NetgsmMessage) -> Result<SendReceipt> {
        let number = message
            .get_to()
            .filter(|number| !number.trim().is_empty())
            .or_else(|| route.filter(|number| !number.trim().is_empty()))
            .ok_or(ChannelError::MissingRecipient)?
            .to_owned();

        self.send(&number, message).await
    }

    /// Cancel a scheduled send by its job id.
    ///
    /// # Errors
    ///
    /// [`Error::Api`] with code `60` when the job id is unknown.
    pub async fn cancel(&self, job_id: &str) -> Result<()> {
        self.ensure_credentials()?;

        let mut body = Map::new();

        body.insert("jobid".into(), json!(job_id));
        self.insert_appname(&mut body);
        self.post(Endpoint::Cancel, "/sms/rest/v2/cancel", Value::Object(body))
            .await?;

        Ok(())
    }

    /// Query the credit balance (`stip` 2).
    ///
    /// The balance response shape is not fully specified in NetGSM's public material, so
    /// [`Balance::raw`] keeps the whole answer.
    ///
    /// # Errors
    ///
    /// [`Error::Api`] when NetGSM answers with an error code.
    pub async fn balance(&self) -> Result<Balance> {
        self.query_balance(2).await
    }

    /// Query package and campaign balances (`stip` 1).
    ///
    /// # Errors
    ///
    /// See [`balance`](Self::balance).
    pub async fn packages(&self) -> Result<Balance> {
        self.query_balance(1).await
    }

    async fn query_balance(&self, stip: u8) -> Result<Balance> {
        self.ensure_credentials()?;

        let mut body = Map::new();

        body.insert("usercode".into(), json!(self.config.usercode));
        body.insert("password".into(), json!(self.config.password));
        body.insert("stip".into(), json!(stip));

        let response = self.post(Endpoint::Balance, "/balance", Value::Object(body)).await?;

        Ok(Balance {
            entries: parse_balance(response.raw.get("balance")),
            raw: response.raw,
        })
    }

    fn ensure_credentials(&self) -> Result<()> {
        if self.config.usercode.is_empty() || self.config.password.is_empty() {
            return Err(ChannelError::MissingCredentials.into());
        }

        Ok(())
    }

    fn resolve_header<'a>(&'a self, options: &'a SendOptions) -> Result<&'a str> {
        options
            .header
            .as_deref()
            .or(self.config.header.as_deref())
            .map(str::trim)
            .filter(|header| !header.is_empty())
            .ok_or_else(|| ChannelError::MissingHeader.into())
    }

    fn insert_appname(&self, body: &mut Map<String, Value>) {
        if let Some(appname) = self.config.appname.as_ref().filter(|name| !name.is_empty()) {
            body.insert("appname".into(), json!(appname));
        }
    }

    async fn post(&self, endpoint: Endpoint, path: &str, body: Value) -> Result<Response> {
        let url = format!("{}{path}", self.config.api_url);
        let mut request = self.client.post(url).json(&body);

        // The balance endpoint takes the credentials in its body; every other endpoint uses Basic auth.
        if endpoint != Endpoint::Balance {
            request = request.basic_auth(&self.config.usercode, Some(&self.config.password));
        }

        let response = request.send().await?;
        let status = response.status();
        let bytes = response.bytes().await?;
        let raw: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        let code = raw.get("code").and_then(code_to_string);
        let description = raw.get("description").and_then(Value::as_str).map(str::to_owned);

        let accepted = match endpoint {
            Endpoint::Send => matches!(code.as_deref(), Some("00" | "01" | "02")),
            Endpoint::Balance => code.as_deref().map_or(status.is_success(), |code| code == "00"),
            Endpoint::Otp | Endpoint::Cancel => code.as_deref() == Some("00"),
        };

        if accepted {
            let job_id = ["jobid", "jobId"]
                .iter()
                .find_map(|key| raw.get(key))
                .and_then(code_to_string);

            return Ok(Response {
                code: code.unwrap_or_else(|| "00".to_owned()),
                description,
                job_id,
                raw,
            });
        }

        let code = code.unwrap_or_else(|| "5000".to_owned());

        Err(ApiError::new(endpoint, code, description)
            .with_http_status(status.as_u16())
            .into())
    }
}

struct Response {
    code: String,
    description: Option<String>,
    job_id: Option<String>,
    raw: Value,
}

fn code_to_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn format_date(at: DateTime) -> String {
    at.strftime("%d%m%Y%H%M").to_string()
}

fn parse_balance(value: Option<&Value>) -> Vec<BalanceEntry> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| {
                Some(BalanceEntry {
                    name: item.get("balance_name").and_then(Value::as_str).map(str::to_owned),
                    amount: amount_of(item.get("amount")?)?,
                })
            })
            .collect(),
        Some(other) => amount_of(other)
            .map(|amount| BalanceEntry { name: None, amount })
            .into_iter()
            .collect(),
        None => Vec::new(),
    }
}

fn amount_of(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().replace(',', ".").parse().ok(),
        _ => None,
    }
}

fn install_tls_provider() {
    static INSTALL: Once = Once::new();

    // reqwest is built without a crypto provider and panics building any client without one, so
    // install ring unless the application already chose a provider.
    INSTALL.call_once(|| {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            // rustls deprecates the ring provider (no post-quantum key exchange), but the
            // alternative compiles aws-lc's C sources, which laravel-rust avoids too.
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_use_the_netgsm_format() {
        assert_eq!(
            format_date(jiff::civil::date(2026, 12, 4).at(9, 5, 0, 0)),
            "041220260905"
        );
    }

    #[test]
    fn balance_shapes_are_parsed() {
        let list = json!([{ "amount": 12.5, "balance_name": "SMS" }, { "amount": "3,5" }]);
        let entries = parse_balance(Some(&list));

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name.as_deref(), Some("SMS"));
        assert!((entries[1].amount - 3.5).abs() < f64::EPSILON);
        assert_eq!(parse_balance(Some(&json!("42.25")))[0].amount.to_string(), "42.25");
        assert!(parse_balance(None).is_empty());
    }

    #[test]
    fn the_password_is_not_in_debug_output() {
        let config = ClientConfig::new("8500000000", "s3cret-password");

        assert!(!format!("{config:?}").contains("s3cret-password"));
    }
}
