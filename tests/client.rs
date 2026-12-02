//! The framework-independent client against a mock NetGSM server.

use laravel_netgsm::{
    ChannelError, ClientConfig, Encoding, Error, NetgsmClient, NetgsmMessage, PhoneError, SendOptions,
};
use serde_json::{Value, json};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

// base64("8500000000:secret-password")
const BASIC: &str = "Basic ODUwMDAwMDAwMDpzZWNyZXQtcGFzc3dvcmQ=";

fn client(server: &MockServer) -> NetgsmClient {
    let config = ClientConfig::new("8500000000", "secret-password")
        .header("MYBRAND")
        .api_url(server.uri());

    NetgsmClient::new(config).unwrap_or_else(|error| panic!("client: {error}"))
}

async fn body_of(server: &MockServer, index: usize) -> Value {
    let requests = server.received_requests().await.unwrap_or_default();

    requests
        .get(index)
        .and_then(|request| serde_json::from_slice(&request.body).ok())
        .unwrap_or_default()
}

async fn accept(server: &MockServer, endpoint: &str, response: Value) {
    Mock::given(method("POST"))
        .and(path(endpoint))
        .respond_with(ResponseTemplate::new(200).set_body_json(response))
        .mount(server)
        .await;
}

#[tokio::test]
async fn a_single_send_posts_the_documented_v2_body() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/sms/rest/v2/send"))
        .and(header("authorization", BASIC))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "code": "00", "description": "queued", "jobid": "1234567",
        })))
        .expect(1)
        .mount(&server)
        .await;

    let receipt = client(&server)
        .send("0532 123 45 67", "Şifreniz: ğüşiöç")
        .await
        .unwrap_or_else(|error| panic!("send: {error}"));

    assert_eq!(receipt.job_id.as_deref(), Some("1234567"));
    assert_eq!(receipt.messages, 1);

    assert_eq!(
        body_of(&server, 0).await,
        json!({
            "msgheader": "MYBRAND",
            "encoding": "TR",
            "messages": [{ "msg": "Şifreniz: ğüşiöç", "no": "5321234567" }],
        })
    );
}

#[tokio::test]
async fn one_text_to_many_numbers_makes_one_entry_per_number() {
    let server = MockServer::start().await;

    accept(&server, "/sms/rest/v2/send", json!({ "code": "00", "jobid": "1" })).await;

    let receipt = client(&server)
        .send_to_many(["05321234567", "+905441234567"], NetgsmMessage::create("Merhaba"))
        .await
        .unwrap_or_else(|error| panic!("send: {error}"));

    assert_eq!(receipt.messages, 2);

    let body = body_of(&server, 0).await;

    assert_eq!(body["messages"][0]["no"], "5321234567");
    assert_eq!(body["messages"][1]["no"], "5441234567");
    assert_eq!(body["messages"][1]["msg"], "Merhaba");
}

#[tokio::test]
async fn bulk_sends_a_different_text_to_each_number() {
    let server = MockServer::start().await;

    accept(&server, "/sms/rest/v2/send", json!({ "code": "00", "jobid": "1" })).await;

    client(&server)
        .send_bulk(
            [("5321234567", "Ayşe, 10 TL"), ("5441234567", "Mehmet, 20 TL")],
            &SendOptions::new().header("OTHER"),
        )
        .await
        .unwrap_or_else(|error| panic!("send: {error}"));

    let body = body_of(&server, 0).await;

    assert_eq!(body["msgheader"], "OTHER");
    assert_eq!(body["messages"][0]["msg"], "Ayşe, 10 TL");
    assert_eq!(body["messages"][1]["no"], "5441234567");
}

#[tokio::test]
async fn schedule_encoding_and_optional_fields_are_sent() {
    let server = MockServer::start().await;

    accept(&server, "/sms/rest/v2/send", json!({ "code": "00" })).await;

    let mut config = ClientConfig::new("8500000000", "secret-password")
        .header("MYBRAND")
        .api_url(format!("{}/", server.uri()));

    config.appname = Some("shop".into());
    config.iys_filter = Some("11".into());
    config.partner_code = Some("P1".into());

    let message = NetgsmMessage::create("hi")
        .encoding(Encoding::Default)
        .start_at(jiff::civil::date(2026, 12, 24).at(9, 5, 0, 0))
        .stop_at(jiff::civil::date(2026, 12, 24).at(18, 0, 0, 0));

    NetgsmClient::new(config)
        .unwrap_or_else(|error| panic!("client: {error}"))
        .send("5321234567", message)
        .await
        .unwrap_or_else(|error| panic!("send: {error}"));

    let body = body_of(&server, 0).await;

    assert_eq!(body["startdate"], "241220260905");
    assert_eq!(body["stopdate"], "241220261800");
    assert_eq!(body["appname"], "shop");
    assert_eq!(body["iysfilter"], "11");
    assert_eq!(body["partnercode"], "P1");
    assert!(body.get("encoding").is_none());
}

#[tokio::test]
async fn a_corrected_date_is_still_a_success() {
    let server = MockServer::start().await;

    accept(&server, "/sms/rest/v2/send", json!({ "code": "01", "jobid": "9" })).await;

    let receipt = client(&server)
        .send("5321234567", "hi")
        .await
        .unwrap_or_else(|error| panic!("send: {error}"));

    assert_eq!(receipt.code, "01");
}

#[tokio::test]
async fn documented_error_codes_become_readable_errors() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(406).set_body_json(json!({ "code": 30, "description": "raw" })))
        .mount(&server)
        .await;

    let error = client(&server).send("5321234567", "hi").await.err();

    let Some(Error::Api(error)) = error else {
        panic!("expected an API error");
    };

    assert_eq!(error.code(), "30");
    assert_eq!(error.http_status(), Some(406));
    assert!(error.is_auth_error());
    assert!(error.message().contains("Invalid usercode or password"));
    assert!(error.message_tr().contains("şifre"));
    assert!(error.to_string().starts_with("NetGSM API Error [30]"));
    assert!(!error.to_string().contains("secret-password"));
}

#[tokio::test]
async fn an_unparseable_answer_is_an_undefined_error() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(502).set_body_string("<html>bad gateway</html>"))
        .mount(&server)
        .await;

    let error = client(&server).send("5321234567", "hi").await.err();

    assert_eq!(
        error
            .and_then(|error| error.netgsm_code().map(str::to_owned))
            .as_deref(),
        Some("5000")
    );
}

#[tokio::test]
async fn invalid_input_fails_before_any_request() {
    let server = MockServer::start().await;
    let client = client(&server);

    assert!(matches!(
        client.send("2121234567", "hi").await,
        Err(Error::Phone(PhoneError::Invalid(_)))
    ));
    assert!(matches!(
        client.send("5321234567", "").await,
        Err(Error::Channel(ChannelError::EmptyMessage))
    ));
    assert!(matches!(
        client.send_bulk(Vec::<(&str, &str)>::new(), &SendOptions::new()).await,
        Err(Error::Channel(ChannelError::NothingToSend))
    ));

    let no_header = NetgsmClient::new(ClientConfig::new("u", "p").api_url(server.uri()))
        .unwrap_or_else(|error| panic!("client: {error}"));

    assert!(matches!(
        no_header.send("5321234567", "hi").await,
        Err(Error::Channel(ChannelError::MissingHeader))
    ));

    let no_credentials = NetgsmClient::new(ClientConfig::default().header("H").api_url(server.uri()))
        .unwrap_or_else(|error| panic!("client: {error}"));

    assert!(matches!(
        no_credentials.send("5321234567", "hi").await,
        Err(Error::Channel(ChannelError::MissingCredentials))
    ));
    assert!(server.received_requests().await.unwrap_or_default().is_empty());
}

#[tokio::test]
async fn deliver_prefers_the_message_number_over_the_route() {
    let server = MockServer::start().await;

    accept(&server, "/sms/rest/v2/send", json!({ "code": "00" })).await;

    let client = client(&server);

    client
        .deliver(Some("5321234567"), NetgsmMessage::create("a").to("5441234567"))
        .await
        .unwrap_or_else(|error| panic!("deliver: {error}"));
    client
        .deliver(Some("5321234567"), NetgsmMessage::create("b"))
        .await
        .unwrap_or_else(|error| panic!("deliver: {error}"));

    assert_eq!(body_of(&server, 0).await["messages"][0]["no"], "5441234567");
    assert_eq!(body_of(&server, 1).await["messages"][0]["no"], "5321234567");
    assert!(matches!(
        client.deliver(Some("  "), NetgsmMessage::create("c")).await,
        Err(Error::Channel(ChannelError::MissingRecipient))
    ));
}

#[tokio::test]
async fn otp_uses_its_own_endpoint_and_shape() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/sms/rest/v2/otp"))
        .and(header("authorization", BASIC))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "code": "00", "jobId": "77" })))
        .expect(1)
        .mount(&server)
        .await;

    let receipt = client(&server)
        .send_otp("05321234567", "Kodunuz: 123456", &SendOptions::new())
        .await
        .unwrap_or_else(|error| panic!("otp: {error}"));

    assert_eq!(receipt.job_id.as_deref(), Some("77"));
    assert_eq!(
        body_of(&server, 0).await,
        json!({ "msgheader": "MYBRAND", "msg": "Kodunuz: 123456", "no": "5321234567" })
    );
}

#[tokio::test]
async fn otp_errors_use_the_otp_table() {
    let server = MockServer::start().await;

    accept(&server, "/sms/rest/v2/otp", json!({ "code": "60", "description": "x" })).await;

    let error = client(&server)
        .send_otp("5321234567", "1", &SendOptions::new())
        .await
        .err();

    assert!(matches!(error, Some(Error::Api(ref api)) if api.message() == "No OTP credit left."));
}

#[tokio::test]
async fn cancel_posts_the_job_id() {
    let server = MockServer::start().await;

    accept(&server, "/sms/rest/v2/cancel", json!({ "code": "00", "jobid": "5" })).await;

    client(&server)
        .cancel("5")
        .await
        .unwrap_or_else(|error| panic!("cancel: {error}"));

    assert_eq!(body_of(&server, 0).await["jobid"], "5");

    server.reset().await;
    accept(&server, "/sms/rest/v2/cancel", json!({ "code": "60" })).await;

    let error = client(&server).cancel("404").await.err();

    assert!(matches!(error, Some(Error::Api(ref api)) if api.message().contains("job id")));
}

#[tokio::test]
async fn balance_sends_the_credentials_in_the_body() {
    let server = MockServer::start().await;

    accept(&server, "/balance", json!({ "balance": "123.50" })).await;

    let balance = client(&server)
        .balance()
        .await
        .unwrap_or_else(|error| panic!("balance: {error}"));

    assert!((balance.total() - 123.5).abs() < f64::EPSILON);
    assert_eq!(
        body_of(&server, 0).await,
        json!({ "usercode": "8500000000", "password": "secret-password", "stip": 2 })
    );

    server.reset().await;
    accept(
        &server,
        "/balance",
        json!({ "balance": [{ "amount": 10, "balance_name": "SMS" }] }),
    )
    .await;

    let packages = client(&server)
        .packages()
        .await
        .unwrap_or_else(|error| panic!("packages: {error}"));

    assert_eq!(packages.entries[0].name.as_deref(), Some("SMS"));
    assert_eq!(body_of(&server, 0).await["stip"], 1);
}

#[tokio::test]
async fn balance_errors_are_api_errors() {
    let server = MockServer::start().await;

    accept(&server, "/balance", json!({ "code": "30" })).await;

    assert!(matches!(
        client(&server).balance().await,
        Err(Error::Api(ref api)) if api.is_auth_error()
    ));
}
