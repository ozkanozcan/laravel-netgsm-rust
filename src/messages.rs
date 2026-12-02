//! User-facing strings and the NetGSM response code table.
//!
//! Laravel Rust 0.1 has no translation system, so the English set lives at module level and the
//! Turkish set in [`tr`]. [`describe`] maps a documented NetGSM response code to both.
//! Codes come from the official REST v2 response tables (see the README for the sources).

use crate::error::Endpoint;

/// Missing credentials.
pub const MISSING_CREDENTIALS: &str =
    "NetGSM credentials are not configured. Set NETGSM_USERCODE and NETGSM_PASSWORD in your .env file.";
/// Missing sender header.
pub const MISSING_HEADER: &str =
    "No NetGSM message header (sender name). Set NETGSM_HEADER in your .env file or call header() on the message.";
/// Missing recipient.
pub const MISSING_RECIPIENT: &str =
    "No NetGSM recipient. Implement Receives<Netgsm> on your notifiable or call to() on the message.";
/// Empty message text.
pub const EMPTY_MESSAGE: &str = "A NetGSM message needs text.";
/// Nothing to send.
pub const NO_MESSAGES: &str = "There is nothing to send: the message list is empty.";
/// Description used when NetGSM sends an unknown code.
pub const UNKNOWN_API_ERROR: &str = "Unknown NetGSM API error";

/// The Turkish (`tr`) strings.
pub mod tr {
    /// Missing credentials.
    pub const MISSING_CREDENTIALS: &str =
        "NetGSM kimlik bilgileri yapılandırılmamış. .env dosyanıza NETGSM_USERCODE ve NETGSM_PASSWORD ekleyin.";
    /// Missing sender header.
    pub const MISSING_HEADER: &str = "NetGSM mesaj başlığı (gönderici adı) yok. .env dosyanıza NETGSM_HEADER ekleyin veya mesajda header() kullanın.";
    /// Missing recipient.
    pub const MISSING_RECIPIENT: &str =
        "NetGSM alıcısı yok. Bildirim alıcınızda Receives<Netgsm> uygulayın veya mesajda to() kullanın.";
    /// Empty message text.
    pub const EMPTY_MESSAGE: &str = "NetGSM mesajının bir metni olmalı.";
    /// Nothing to send.
    pub const NO_MESSAGES: &str = "Gönderilecek bir şey yok: mesaj listesi boş.";
    /// Description used when NetGSM sends an unknown code.
    pub const UNKNOWN_API_ERROR: &str = "Bilinmeyen NetGSM API hatası";
}

/// A response code described in English and Turkish.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Description {
    /// English text.
    pub en: &'static str,
    /// Turkish text.
    pub tr: &'static str,
}

const fn d(en: &'static str, tr: &'static str) -> Option<Description> {
    Some(Description { en, tr })
}

/// Describe a NetGSM response code for an endpoint, or `None` when it is not documented.
///
/// The same code can mean different things on different endpoints (`50`, `60`), so the endpoint
/// matters.
#[must_use]
pub fn describe(endpoint: Endpoint, code: &str) -> Option<Description> {
    match (endpoint, code) {
        (_, "00") => d("Operation successful.", "İşlem başarılı."),
        (Endpoint::Send, "01") => d(
            "Accepted: the start date was invalid and the system date was used instead.",
            "Kabul edildi: başlangıç tarihi hatalıydı, sistem tarihi kullanıldı.",
        ),
        (Endpoint::Send, "02") => d(
            "Accepted: the stop date was invalid and a system date was used instead.",
            "Kabul edildi: bitiş tarihi hatalıydı, sistem tarihi kullanıldı.",
        ),
        (Endpoint::Send | Endpoint::Otp, "20") => d(
            "The message text has a problem or exceeds the maximum message length.",
            "Mesaj metninde hata var veya azami mesaj uzunluğu aşıldı.",
        ),
        (_, "30") => d(
            "Invalid usercode or password, or no API access. With an IP restriction the request may come from an unauthorized IP.",
            "Kullanıcı kodu veya şifre hatalı ya da API erişimi yok. IP kısıtı varsa istek yetkisiz bir IP'den gelmiş olabilir.",
        ),
        (Endpoint::Send | Endpoint::Otp, "40") => d(
            "The message header (sender name) is not defined for this account.",
            "Mesaj başlığı (gönderici adı) bu hesapta tanımlı değil.",
        ),
        (Endpoint::Otp, "41") => d(
            "The message header (sender name) is not valid.",
            "Mesaj başlığı (gönderici adı) geçerli değil.",
        ),
        (Endpoint::Send, "50") => d(
            "IYS-controlled sending is not available for this account.",
            "Bu abonelik ile İYS kontrollü gönderim yapılamaz.",
        ),
        (Endpoint::Send, "51") => d(
            "No IYS brand information found for this account.",
            "Aboneliğiniz için İYS marka bilgisi bulunamadı.",
        ),
        (Endpoint::Otp, "50" | "51" | "52") => d(
            "The recipient number was rejected. Check the number.",
            "Alıcı numarası reddedildi. Numarayı kontrol edin.",
        ),
        (Endpoint::Otp, "60") => d("No OTP credit left.", "OTP krediniz yok."),
        (Endpoint::Cancel, "60") => d("The job id was not found.", "Belirtilen job id bulunamadı."),
        (Endpoint::Balance, "60") => d("No records to list.", "Listelenecek kayıt yok."),
        (_, "70") => d(
            "Invalid request: a parameter is wrong or a required field is missing.",
            "Hatalı sorgu: bir parametre yanlış veya zorunlu bir alan eksik.",
        ),
        (Endpoint::Send, "80") => d("Sending rate limit exceeded.", "Gönderim sınırı aşıldı."),
        (Endpoint::Send, "85") => d(
            "Duplicate sending limit exceeded: at most 20 jobs for the same number within one minute.",
            "Mükerrer gönderim sınırı aşıldı: aynı numaraya bir dakikada en fazla 20 görev oluşturulabilir.",
        ),
        (_, "100" | "101") => d(
            "NetGSM system error. Try again later.",
            "NetGSM sistem hatası. Daha sonra tekrar deneyin.",
        ),
        (_, "5000") => d("Undefined NetGSM error.", "Tanımsız NetGSM hatası."),
        _ => None,
    }
}
