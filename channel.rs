use ::laravel::notification;

use crate::client::NetgsmClient;
use crate::message::NetgsmMessage;

/// NetGSM rejects an order above this many characters in one message (7 SMS parts of 153 for
/// concatenated GSM text is the practical ceiling; the API reports exact limits with code 20).
const MAX_TEXT_CHARS: usize = 1071;

/// The `netgsm` notification channel.
///
/// A notification builds a [`NetgsmMessage`] with `#[via(Netgsm)]`, and the notifiable implements
/// `Receives<Netgsm>` to return its phone number (any Turkish format: `0532...`, `+90532...`,
/// `532...`). The message's own [`to`](NetgsmMessage::to) wins over the route. Return `None` from
/// `route` to skip SMS for that notifiable.
#[derive(Debug, Clone, Copy)]
pub struct Netgsm;

#[notification::channel(name = "netgsm")]
impl Netgsm {
    async fn send(route: String, message: NetgsmMessage) -> ::laravel::Result<()> {
        let client = ::laravel::resolve::<NetgsmClient>().await?;

        client.deliver(Some(&route), message).await?;

        Ok(())
    }

    fn check(message: &NetgsmMessage) -> ::laravel::Result<()> {
        let text = message.get_text().unwrap_or_default();

        if text.is_empty() {
            return Err(::laravel::abort_with(500, "a NetGSM message needs text"));
        }

        if text.chars().count() > MAX_TEXT_CHARS {
            return Err(::laravel::abort_with(
                500,
                "a NetGSM message holds at most 1,071 characters",
            ));
        }

        Ok(())
    }
}
