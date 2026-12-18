use laravel::Application;
use laravel::config::Env;
use laravel::http::client;
use laravel_rust_customer_io::{
    CustomerIo, CustomerIoConfig, CustomerIoError, CustomerIoServiceProvider,
};
use serde_json::{Value, json};

fn cio() -> CustomerIo {
    CustomerIo::new(CustomerIoConfig {
        site_id: "site".into(),
        api_key: "key".into(),
        app_key: "app".into(),
        ..CustomerIoConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn track_and_app_apis_use_their_own_auth() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({}));
            let cio = cio();

            cio.identify("42", json!({ "email": "a@b.c" }))
                .await
                .unwrap();
            cio.track_event("42", "signup", json!({})).await.unwrap();
            cio.track_event("42", "paid", json!({ "plan": "pro" }))
                .await
                .unwrap();
            cio.send_email(json!({ "transactional_message_id": 1 }))
                .await
                .unwrap();

            let sent = http.sent();
            assert_eq!(sent[0].method().as_str(), "PUT");
            assert_eq!(
                sent[0].url(),
                "https://track.customer.io/api/v1/customers/42"
            );
            assert_eq!(sent[0].header("authorization"), Some("Basic c2l0ZTprZXk="));
            let plain: Value = sent[1].json().unwrap();
            assert_eq!(plain, json!({ "name": "signup" }));
            let with_data: Value = sent[2].json().unwrap();
            assert_eq!(with_data["data"]["plan"], "pro");
            assert_eq!(sent[3].url(), "https://api.customer.io/v1/send/email");
            assert_eq!(sent[3].header("authorization"), Some("Bearer app"));
        })
        .await;
}

#[tokio::test]
async fn error_message_from_meta_then_errors() {
    app()
        .scope(async || {
            let _http = client::fake()
                .with(
                    "*/campaigns/1",
                    client::response()
                        .status(404)
                        .json(json!({ "meta": { "error": "Not found" } })),
                )
                .with(
                    "*/campaigns/2",
                    client::response()
                        .status(400)
                        .json(json!({ "errors": [{ "message": "Bad" }] })),
                );
            let Err(CustomerIoError::Api {
                status, message, ..
            }) = cio().campaign("1").await
            else {
                panic!("expected an API error");
            };
            assert_eq!((status, message.as_str()), (404, "Not found"));
            let Err(CustomerIoError::Api { message, .. }) = cio().campaign("2").await else {
                panic!("expected an API error");
            };
            assert_eq!(message, "Bad");
        })
        .await;
}

#[tokio::test]
async fn provider_reads_the_environment() {
    let env = Env::from_iter::<Vec<(String, String)>>(vec![(
        "CUSTOMERIO_APP_KEY".into(),
        "env_app".into(),
    )]);
    let app = Application::configure()
        .replace_env(env)
        .with_providers(|providers| {
            providers.add(CustomerIoServiceProvider);
        })
        .create();
    app.scope(async || {
        let http = client::fake().with("*", json!({}));
        let cio = laravel::container::resolve::<CustomerIo>().await.unwrap();
        cio.campaigns().await.unwrap();
        assert_eq!(
            http.sent()[0].header("authorization"),
            Some("Bearer env_app")
        );
    })
    .await;
}
