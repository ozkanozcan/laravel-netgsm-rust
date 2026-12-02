# laravel-netgsm

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. See [all OzSuite packages](#ozsuite-packages).

[NetGSM](https://www.netgsm.com.tr) SMS notifications for [Laravel Rust](https://laravel.com/rust), with a standalone
REST v2 client you can use without the framework. It is the Rust counterpart of the PHP packages for NetGSM in
Laravel, such as `laravel-notification-channels/netgsm` and `tarfin-labs/netgsm`.

> **Beta notice.** Laravel Rust (`laravel-rust` 0.1.x) is pre-1.0 and its API may change. All framework code in this
> crate lives in the `integration` module behind the `laravel` feature, so a framework change only touches that
> layer. The client, message builder and phone normalization do not depend on the framework.

## Installation

```shell
cargo add laravel-netgsm
```

Use only the client, without Laravel Rust:

```shell
cargo add laravel-netgsm --no-default-features
```

## Register the provider

Laravel Rust has no package auto-discovery. Add the provider in `src/app.rs`:

```rust
use laravel::Application;
use laravel_netgsm::NetgsmServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(NetgsmServiceProvider);
})
```

The provider registers the `netgsm` config section, a `NetgsmClient` singleton, the `netgsm` notification channel and
the `netgsm:test` command.

## Configuration

Put the settings in `.env`:

| Variable | Default | Meaning |
| --- | --- | --- |
| `NETGSM_USERCODE` | empty | Subscriber number (API user). |
| `NETGSM_PASSWORD` | empty | API password. Never logged, redacted from `Debug`. |
| `NETGSM_HEADER` | none | Approved sender name (`msgheader`). Required to send. |
| `NETGSM_ENCODING` | `TR` | `TR` keeps Turkish characters; `DEFAULT` uses the standard GSM alphabet. |
| `NETGSM_APPNAME` | none | Optional `appname`. |
| `NETGSM_IYS_FILTER` | none | Raw `iysfilter` value for commercial messages. |
| `NETGSM_PARTNER_CODE` | none | Raw `partnercode` value. |
| `NETGSM_API_URL` | `https://api.netgsm.com.tr` | API base URL, for proxies and tests. |
| `NETGSM_TIMEOUT` | `30` | Request timeout in seconds. |
| `NETGSM_CONNECT_TIMEOUT` | `10` | Connect timeout in seconds. |
| `NETGSM_PROXY` | none | Proxy URL. |
| `NETGSM_LOGGING` | `false` | Debug log line per send (message texts are never logged). |

## Notifications

```rust
use laravel::notification::{self, Receives};
use laravel_netgsm::{Netgsm, NetgsmMessage};

impl Receives<Netgsm> for User {
    fn route(&self) -> Option<String> {
        self.phone.clone() // 0532 123 45 67, +90 532 123 45 67, 532... all work
    }
}

struct OrderShipped { number: String }

#[notification]
impl OrderShipped {
    #[via(Netgsm)]
    fn netgsm(&self, _user: &User) -> NetgsmMessage {
        NetgsmMessage::create(format!("{} numaralı siparişiniz yola çıktı.", self.number))
            // .header("OTHERBRAND")
            // .start_at(jiff::civil::date(2026, 12, 24).at(9, 30, 0, 0))
    }
}

notification::to(&user).send(OrderShipped { number: "A-1042".into() }).await?;
```

A message's own `.to(..)` wins over the notifiable's route. Return `None` from `route` to skip SMS for that user.

## Plain Rust

```rust
use laravel_netgsm::{ClientConfig, NetgsmClient, SendOptions};

let client = NetgsmClient::new(ClientConfig::new("8500000000", "password").header("MYBRAND"))?;

// One text, one or many numbers.
let receipt = client.send("0532 123 45 67", "Merhaba").await?;
client.send_to_many(["05321234567", "+905441234567"], "Kampanya başladı").await?;

// A different text per number (n:n), in one request.
client.send_bulk([("5321234567", "Ayşe, 10 TL"), ("5441234567", "Mehmet, 20 TL")], &SendOptions::new()).await?;

// OTP endpoint, cancel a scheduled job, balance.
client.send_otp("5321234567", "Kodunuz: 482913", &SendOptions::new()).await?;
client.cancel(receipt.job_id.as_deref().unwrap_or_default()).await?;
let balance = client.balance().await?;
```

`netgsm:test` queries the balance and, with `--to=05XXXXXXXXX`, sends a test SMS.

## Errors

`laravel_netgsm::Error` separates `ApiError` (NetGSM answered with a code), `ChannelError` (missing credentials,
header or recipient, empty text), `PhoneError` (not a Turkish mobile number) and transport errors. Documented codes
map to readable messages: `error.message()` in English, `error.message_tr()` in Turkish, `error.code()` for the raw
code. The Turkish strings are also constants in `laravel_netgsm::messages::tr`. The same code can differ by endpoint
(`50` and `60` differ between send, OTP and cancel), so the error remembers which endpoint produced it.

## Feature flags

- `laravel` (default): config section, service provider, `netgsm` channel and `netgsm:test`.

## Testing

Tests never call NetGSM; they use a local mock server. Use `laravel::notification::fake()` in your own tests to
assert on `NetgsmMessage`s without sending.

## Verification status

Taken from NetGSM's official REST v2 material (the official `@netgsm/sms` SDK's legacy v2 client, which documents
the exact endpoints, JSON body and response code tables):

- `POST https://api.netgsm.com.tr/sms/rest/v2/send` with HTTP Basic auth; JSON `msgheader`, `messages[{msg,no}]`,
  `encoding: "TR"`, `iysfilter`, `partnercode`, `appname`, `startdate` / `stopdate` in `ddMMyyyyHHmm`.
- `POST /sms/rest/v2/otp` (`msgheader`, `msg`, `no`), `POST /sms/rest/v2/cancel` (`jobid`), response codes `00`
  (`01`, `02` for corrected dates), `20`, `30`, `40`, `41`, `50`, `51`, `52`, `60`, `70`, `80`, `85`, `100`, `101`,
  `5000`.

Not verified against live NetGSM, treat with care:

- The recipient format: the official examples use `5XXXXXXXXX`, which this crate sends; the `90...` form is
  available through `PhoneNumber::international()`.
- The balance endpoint (`POST /balance`, `usercode`, `password`, `stip`) and its response shape; `Balance::raw`
  keeps the full answer.
- The values of `iysfilter` (NetGSM has not published a stable mapping, so the crate passes your value through).
- NetGSM also publishes a newer v3 API; this crate implements v2, which the PHP packages use.

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan.

| Crate | What it does |
|---|---|
| [laravel-telegram](https://crates.io/crates/laravel-telegram) | Telegram Bot notification channel |
| [laravel-whatsapp](https://crates.io/crates/laravel-whatsapp) | WhatsApp Business Cloud API notification channel |
| [laravel-twilio](https://crates.io/crates/laravel-twilio) | Twilio SMS, MMS, WhatsApp and voice notifications |
| **laravel-netgsm** | NetGSM SMS notifications (Turkey) |
| [laravel-iletimerkezi](https://crates.io/crates/laravel-iletimerkezi) | İleti Merkezi SMS notifications (Turkey) |
| [laravel-qrcode](https://crates.io/crates/laravel-qrcode) | QR codes as SVG or PNG |
| [laravel-barcode](https://crates.io/crates/laravel-barcode) | 1D barcodes: Code 128, EAN, UPC and more |
| [laravel-sqids](https://crates.io/crates/laravel-sqids) | Short, unique ids with Sqids |
| [laravel-hashids](https://crates.io/crates/laravel-hashids) | Hashids, compatible with PHP vinkla/hashids |
| [laravel-captcha](https://crates.io/crates/laravel-captcha) | reCAPTCHA, Cloudflare Turnstile and hCaptcha |
| [laravel-geoip](https://crates.io/crates/laravel-geoip) | IP geolocation with MaxMind, ipinfo and ip-api |
| [laravel-breadcrumbs](https://crates.io/crates/laravel-breadcrumbs) | Breadcrumbs with HTML and JSON-LD output |
| [laravel-slug](https://crates.io/crates/laravel-slug) | URL slugs for models, Turkish-aware |

## License

MIT. See [LICENSE](LICENSE).

---

# Türkçe

[NetGSM](https://www.netgsm.com.tr) SMS bildirimleri, [Laravel Rust](https://laravel.com/rust) için. Çerçeveden
bağımsız çalışan bir REST v2 istemcisi de içerir. PHP tarafındaki `laravel-notification-channels/netgsm` ve
`tarfin-labs/netgsm` paketlerinin Rust karşılığıdır. Laravel Rust henüz beta aşamasındadır.

## Kurulum

```shell
cargo add laravel-netgsm
```

`src/app.rs` içinde provider'ı ekleyin:

```rust
Application::configure().with_providers(|providers| {
    providers.add(laravel_netgsm::NetgsmServiceProvider);
})
```

`.env` dosyasına ayarları yazın:

```
NETGSM_USERCODE=8500000000
NETGSM_PASSWORD=sifreniz
NETGSM_HEADER=MARKANIZ
```

## Kullanım

`Receives<Netgsm>` ile alıcının telefonunu verin (`0532...`, `+90532...`, `532...` biçimlerinin hepsi kabul edilir)
ve `#[via(Netgsm)]` ile `NetgsmMessage` döndürün. Türkçe karakterler varsayılan olarak `encoding: "TR"` ile
korunur. İleri tarihli gönderim için `.start_at(..)`, farklı başlık için `.header(..)` kullanın. Tek istekte tek
metin birden çok numaraya (`send_to_many`) ya da her numaraya ayrı metin (`send_bulk`, n:n) gönderilebilir;
OTP için `send_otp`, iptal için `cancel`, bakiye için `balance` vardır.

Hatalar NetGSM'in belgelenmiş kodlarına göre okunabilir mesajlara çevrilir: `error.message()` İngilizce,
`error.message_tr()` Türkçe döner. Yapılandırmanızı denemek için `netgsm:test --to=05XXXXXXXXX` komutunu çalıştırın.

Hangi kısımların resmi belgelerden alındığı ve hangilerinin canlı hesapla doğrulanmadığı yukarıdaki "Verification
status" bölümünde listelenmiştir (alıcı numara biçimi, bakiye yanıtı ve `iysfilter` değerleri doğrulanmamıştır).
