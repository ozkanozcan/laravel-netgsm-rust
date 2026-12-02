use std::fmt;

use ::laravel::config::Section;
use ::laravel::time::ExactDuration;

use crate::client::ClientConfig;
use crate::message::Encoding;

/// The `netgsm` configuration section, read from the environment (`config/netgsm.php`).
///
/// Override single fields in `src/app.rs` with `config.section_mut::<NetgsmConfig>().logging = true`.
#[derive(Clone, Section)]
pub struct NetgsmConfig {
    /// Subscriber number / API user.
    #[env("NETGSM_USERCODE")]
    pub usercode: String,
    /// API password.
    #[env("NETGSM_PASSWORD")]
    pub password: String,
    /// Default approved sender name (`msgheader`).
    #[env("NETGSM_HEADER")]
    pub header: Option<String>,
    /// `TR` (Turkish characters, default) or `DEFAULT` (standard GSM alphabet).
    #[env("NETGSM_ENCODING", default = Encoding::Turkish)]
    pub encoding: Encoding,
    /// Optional application name.
    #[env("NETGSM_APPNAME")]
    pub appname: Option<String>,
    /// Raw `iysfilter` value for commercial messages.
    #[env("NETGSM_IYS_FILTER")]
    pub iys_filter: Option<String>,
    /// Raw `partnercode` value.
    #[env("NETGSM_PARTNER_CODE")]
    pub partner_code: Option<String>,
    /// API base URL, for proxies and tests.
    #[env("NETGSM_API_URL", default = "https://api.netgsm.com.tr")]
    pub api_url: String,
    /// Request timeout.
    #[env("NETGSM_TIMEOUT", seconds, default = 30)]
    pub timeout: ExactDuration,
    /// Connect timeout.
    #[env("NETGSM_CONNECT_TIMEOUT", seconds, default = 10)]
    pub connect_timeout: ExactDuration,
    /// Optional proxy URL.
    #[env("NETGSM_PROXY")]
    pub proxy: Option<String>,
    /// Emit a debug log line for every send (message texts are never logged).
    #[env("NETGSM_LOGGING", default = false)]
    pub logging: bool,
}

impl fmt::Debug for NetgsmConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NetgsmConfig")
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

impl NetgsmConfig {
    /// The framework-independent client settings for this section.
    #[must_use]
    pub fn client_config(&self) -> ClientConfig {
        let non_empty = |value: &Option<String>| value.clone().filter(|value| !value.is_empty());

        ClientConfig {
            usercode: self.usercode.clone(),
            password: self.password.clone(),
            header: non_empty(&self.header),
            encoding: self.encoding,
            appname: non_empty(&self.appname),
            iys_filter: non_empty(&self.iys_filter),
            partner_code: non_empty(&self.partner_code),
            api_url: self.api_url.clone(),
            timeout: self.timeout.into(),
            connect_timeout: self.connect_timeout.into(),
            proxy: non_empty(&self.proxy),
            logging: self.logging,
        }
    }
}
