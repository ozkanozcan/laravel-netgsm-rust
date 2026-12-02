use ::laravel::console::{Console, command};
use ::laravel::container::Inject;

use crate::client::NetgsmClient;
use crate::message::NetgsmMessage;

const DEFAULT_TEST_MESSAGE: &str = "Laravel NetGSM: yapılandırmanız doğru, SMS gönderimi hazır.";

/// Check your NetGSM configuration: query the balance and optionally send a test SMS.
#[command("netgsm:test")]
pub async fn netgsm_test(
    /// Send a test SMS to this number.
    #[arg(long)]
    to: Option<String>,
    /// Custom test message.
    #[arg(long)]
    message: Option<String>,
    console: &mut Console,
    client: Inject<NetgsmClient>,
) -> u8 {
    console.info("Testing NetGSM connection...");

    match client.balance().await {
        Ok(balance) => {
            console.new_line();
            console.line(format!("Usercode: {}", client.config().usercode));
            console.line(format!("Balance: {}", balance.total()));
            console.new_line();
        }
        Err(error) => {
            console.error(format!("Could not connect to NetGSM: {error}"));

            return 1;
        }
    }

    let Some(to) = to.filter(|to| !to.is_empty()) else {
        console.warn("No number provided. Pass --to=05XXXXXXXXX to send a test SMS. Skipping message send.");

        return 0;
    };

    let text = message
        .filter(|message| !message.is_empty())
        .unwrap_or_else(|| DEFAULT_TEST_MESSAGE.to_owned());

    match client.send(&to, NetgsmMessage::create(text)).await {
        Ok(receipt) => {
            console.success(format!(
                "Test SMS sent to [{to}] successfully (job id: {}).",
                receipt.job_id.as_deref().unwrap_or("unknown")
            ));

            0
        }
        Err(error) => {
            console.error(format!("Failed to send test SMS: {error}"));

            1
        }
    }
}
