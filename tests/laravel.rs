//! The Laravel Rust integration: provider, config section, container, channel and `netgsm:test`.
#![cfg(feature = "laravel")]

use std::sync::Arc;

use laravel::foundation::ApplicationBuilder;
use laravel::notification;
use laravel::notification::Receives;
use laravel::testing::prelude::*;
use laravel_netgsm::{Encoding, Netgsm, NetgsmClient, NetgsmConfig, NetgsmMessage, NetgsmServiceProvider};
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const PASSWORD: &str = "secret-password";

struct User {
    name: &'static str,
    phone: Option<&'static str>,
}

impl Receives<Netgsm> for User {
    fn route(&self) -> Option<String> {
        self.phone.map(str::to_owned)
    }
}

struct Shipped {
    order: &'static str,
}

#[notification]
impl Shipped {
    #[via(Netgsm)]
    fn netgsm(&self, user: &User) -> NetgsmMessage {
        NetgsmMessage::create(format!("{}, {} yola çıktı", user.name, self.order))
    }
}

struct Overridden;

#[notification]
impl Overridden {
    #[via(Netgsm)]
    fn netgsm(&self, _user: &User) -> NetgsmMessage {
        NetgsmMessage::create("Hi").to("0544 123 45 67")
    }
}

struct Empty;

#[notification]
impl Empty {
    #[via(Netgsm)]
    fn netgsm(&self, _user: &User) -> NetgsmMessage {
        NetgsmMessage::new()
    }
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(NetgsmServiceProvider);
        })
        .with_envs([
            ("NETGSM_USERCODE", "8500000000"),
            ("NETGSM_PASSWORD", PASSWORD),
            ("NETGSM_HEADER", "MYBRAND"),
        ])
}

fn mocked(server: &MockServer) -> ApplicationBuilder {
    configure().with_env("NETGSM_API_URL", server.uri())
}

fn create() -> Application {
    configure().create()
}

fn accepted() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({ "code": "00", "jobid": "321" }))
}

#[laravel::test(app = create)]
async fn the_client_is_resolved_from_the_container(app: Application) -> laravel::Result<()> {
    let client = app.resolve::<NetgsmClient>().await;

    assert_eq!(client.config().usercode, "8500000000");
    assert_eq!(client.config().header.as_deref(), Some("MYBRAND"));

    Ok(())
}

#[laravel::test(app = create)]
async fn the_client_is_a_singleton(app: Application) -> laravel::Result<()> {
    let first: Arc<NetgsmClient> = app.resolve::<NetgsmClient>().await.into();
    let second: Arc<NetgsmClient> = app.resolve::<NetgsmClient>().await.into();

    assert!(Arc::ptr_eq(&first, &second));

    Ok(())
}

#[laravel::test]
async fn the_config_section_reads_the_environment_variables() {
    let app = configure()
        .with_envs([
            ("NETGSM_ENCODING", "DEFAULT"),
            ("NETGSM_APPNAME", "shop"),
            ("NETGSM_IYS_FILTER", "11"),
            ("NETGSM_PARTNER_CODE", "P1"),
            ("NETGSM_API_URL", "https://mirror.example"),
            ("NETGSM_TIMEOUT", "5"),
            ("NETGSM_CONNECT_TIMEOUT", "2"),
            ("NETGSM_LOGGING", "true"),
        ])
        .create();

    let section = app.config().section::<NetgsmConfig>().clone();
    let settings = section.client_config();

    assert_eq!(settings.usercode, "8500000000");
    assert_eq!(settings.encoding, Encoding::Default);
    assert_eq!(settings.appname.as_deref(), Some("shop"));
    assert_eq!(settings.iys_filter.as_deref(), Some("11"));
    assert_eq!(settings.partner_code.as_deref(), Some("P1"));
    assert_eq!(settings.api_url, "https://mirror.example");
    assert_eq!(settings.timeout.as_secs(), 5);
    assert_eq!(settings.connect_timeout.as_secs(), 2);
    assert!(settings.logging);
    assert!(!format!("{section:?}").contains(PASSWORD));
}

#[laravel::test]
async fn the_config_section_has_defaults() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(NetgsmServiceProvider);
        })
        .create();

    let settings = app.config().section::<NetgsmConfig>().client_config();

    assert_eq!(settings.usercode, "");
    assert_eq!(settings.header, None);
    assert_eq!(settings.encoding, Encoding::Turkish);
    assert_eq!(settings.api_url, "https://api.netgsm.com.tr");
    assert_eq!(settings.timeout.as_secs(), 30);
    assert!(!settings.logging);
}

#[laravel::test(app = create)]
async fn the_channel_sends_the_notification_message_to_the_notifiable(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let fake = notification::fake();
    let user = User {
        name: "Ayşe",
        phone: Some("0532 123 45 67"),
    };

    notification::to(&user).send(Shipped { order: "A-1" }).await?;

    fake.assert_sent_to::<Shipped>(&user);
    fake.assert_sent_to_where::<Shipped>(&user, |sent| {
        sent.message::<Netgsm>()
            .is_some_and(|message| message.get_text() == Some("Ayşe, A-1 yola çıktı"))
    });

    Ok(())
}

#[laravel::test(app = create)]
async fn a_notifiable_without_a_route_is_skipped(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let fake = notification::fake();
    let user = User {
        name: "Ayşe",
        phone: None,
    };

    notification::to(&user).send(Shipped { order: "A-1" }).await?;

    fake.assert_nothing_sent();

    Ok(())
}

async fn first_body(server: &MockServer) -> Value {
    let requests = server.received_requests().await.unwrap_or_default();

    requests
        .first()
        .and_then(|request| serde_json::from_slice(&request.body).ok())
        .unwrap_or_default()
}

#[laravel::test]
async fn a_real_send_posts_to_the_normalized_number() -> laravel::Result<()> {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/sms/rest/v2/send"))
        .respond_with(accepted())
        .expect(1)
        .mount(&server)
        .await;

    let app = mocked(&server).create();
    let user = User {
        name: "Ayşe",
        phone: Some("+90 532 123 45 67"),
    };

    app.scope(async || notification::to(&user).send(Shipped { order: "A-1" }).await)
        .await?;

    let body = first_body(&server).await;

    assert_eq!(body["msgheader"], "MYBRAND");
    assert_eq!(body["encoding"], "TR");
    assert_eq!(body["messages"][0]["no"], "5321234567");
    assert_eq!(body["messages"][0]["msg"], "Ayşe, A-1 yola çıktı");

    Ok(())
}

#[laravel::test]
async fn the_message_number_wins_over_the_route() -> laravel::Result<()> {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .respond_with(accepted())
        .mount(&server)
        .await;

    let app = mocked(&server).create();
    let user = User {
        name: "Ayşe",
        phone: Some("5321234567"),
    };

    app.scope(async || notification::to(&user).send(Overridden).await)
        .await?;

    assert_eq!(first_body(&server).await["messages"][0]["no"], "5441234567");

    Ok(())
}

#[laravel::test]
async fn an_invalid_number_fails_before_calling_netgsm() {
    let server = MockServer::start().await;
    let app = mocked(&server).create();
    let user = User {
        name: "Ayşe",
        phone: Some("12345"),
    };

    let result = app
        .scope(async || notification::to(&user).send(Shipped { order: "A-1" }).await)
        .await;

    assert!(result.is_err_and(|error| error.to_string().contains("not a valid Turkish mobile number")));
    assert!(server.received_requests().await.unwrap_or_default().is_empty());
}

#[laravel::test]
async fn a_message_without_text_is_refused_where_it_is_built() {
    let app = configure().create();
    let user = User {
        name: "Ayşe",
        phone: Some("5321234567"),
    };

    let result = app.scope(async || notification::to(&user).send(Empty).await).await;

    assert!(result.is_err_and(|error| error.to_string().contains("needs text")));
}

#[laravel::test]
async fn the_test_command_reports_the_balance_and_sends_a_message() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/balance"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "balance": "42" })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/sms/rest/v2/send"))
        .respond_with(accepted())
        .mount(&server)
        .await;

    let app = mocked(&server).create();

    app.command("netgsm:test --to=05321234567 --message=hello")
        .await
        .assert_successful()
        .assert_output_contains("Balance: 42")
        .assert_error_output_contains("successfully");

    let requests = server.received_requests().await.unwrap_or_default();
    let body: Value = serde_json::from_slice(&requests[1].body).unwrap_or_default();

    assert_eq!(body["messages"][0]["msg"], "hello");
}

#[laravel::test]
async fn the_test_command_skips_sending_without_a_number() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "balance": "1" })))
        .mount(&server)
        .await;

    let app = mocked(&server).create();

    app.command("netgsm:test")
        .await
        .assert_successful()
        .assert_error_output_contains("No number provided");

    assert_eq!(server.received_requests().await.unwrap_or_default().len(), 1);
}

#[laravel::test]
async fn the_test_command_fails_when_netgsm_rejects_the_credentials() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(406).set_body_json(json!({ "code": "30" })))
        .mount(&server)
        .await;

    let app = mocked(&server).create();

    app.command("netgsm:test")
        .await
        .assert_failed()
        .assert_error_output_contains("Could not connect to NetGSM");
}

#[laravel::test]
async fn the_test_command_fails_when_the_message_is_refused() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/balance"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "balance": "1" })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/sms/rest/v2/send"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "code": "40" })))
        .mount(&server)
        .await;

    let app = mocked(&server).create();

    app.command("netgsm:test --to=5321234567")
        .await
        .assert_failed()
        .assert_error_output_contains("Failed to send test SMS");
}
