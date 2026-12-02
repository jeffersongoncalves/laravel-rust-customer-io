//! Customer.io client for Laravel for Rust: the Track API (identify, events, delete; basic auth
//! with site id + API key) and the App API (customer attributes, campaigns, transactional
//! email; bearer app key).

use std::fmt;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::{Value, json};

/// Package config, read from `CUSTOMERIO_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomerIoConfig {
    /// `CUSTOMERIO_SITE_ID` (Track API).
    pub site_id: String,
    /// `CUSTOMERIO_API_KEY` (Track API).
    pub api_key: String,
    /// `CUSTOMERIO_APP_KEY` (App API).
    pub app_key: String,
    /// `CUSTOMERIO_TRACK_URL`, default `https://track.customer.io/api/v1`.
    pub track_url: String,
    /// `CUSTOMERIO_APP_URL`, default `https://api.customer.io/v1`.
    pub app_url: String,
}

impl Default for CustomerIoConfig {
    fn default() -> Self {
        Self {
            site_id: String::new(),
            api_key: String::new(),
            app_key: String::new(),
            track_url: "https://track.customer.io/api/v1".into(),
            app_url: "https://api.customer.io/v1".into(),
        }
    }
}

/// A failed call: a non-2xx answer (with the decoded body) or a transport failure.
#[derive(Debug)]
pub enum CustomerIoError {
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for CustomerIoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api {
                status, message, ..
            } => write!(f, "Customer.io API error ({status}): {message}"),
            Self::Http(error) => write!(f, "Customer.io request failed: {error}"),
        }
    }
}

impl std::error::Error for CustomerIoError {}

pub type Result<T> = std::result::Result<T, CustomerIoError>;

/// Which Customer.io API a call goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Api {
    Track,
    App,
}

/// Customer.io client.
#[derive(Debug, Clone, Default)]
pub struct CustomerIo {
    config: CustomerIoConfig,
}

#[allow(clippy::missing_errors_doc)]
impl CustomerIo {
    #[must_use]
    pub fn new(config: CustomerIoConfig) -> Self {
        Self { config }
    }

    fn http(&self, api: Api) -> PendingRequest {
        let c = &self.config;
        let request = PendingRequest::new().accept_json();
        match api {
            Api::Track => request
                .base_url(c.track_url.trim_end_matches('/'))
                .basic_auth(&c.site_id, &c.api_key),
            Api::App => request
                .base_url(c.app_url.trim_end_matches('/'))
                .token(&c.app_key),
        }
    }

    async fn send(request: PendingRequest) -> Result<Value> {
        let response = request.send().await.map_err(CustomerIoError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let message = body["meta"]["error"]
                .as_str()
                .or_else(|| body["errors"][0]["message"].as_str())
                .map_or_else(
                    || format!("Customer.io API error (HTTP {status})."),
                    str::to_owned,
                );
            return Err(CustomerIoError::Api {
                status,
                message,
                body,
            });
        }
        Ok(if body.is_null() { json!({}) } else { body })
    }

    pub async fn get(&self, api: Api, path: &str) -> Result<Value> {
        Self::send(self.http(api).get(path)).await
    }

    pub async fn post(&self, api: Api, path: &str, body: Value) -> Result<Value> {
        Self::send(self.http(api).post(path).json(body)).await
    }

    pub async fn put(&self, api: Api, path: &str, body: Value) -> Result<Value> {
        Self::send(self.http(api).put(path).json(body)).await
    }

    pub async fn delete(&self, api: Api, path: &str) -> Result<Value> {
        Self::send(self.http(api).delete(path)).await
    }

    /// Create or update a customer (Track API).
    pub async fn identify(&self, customer_id: &str, attributes: Value) -> Result<Value> {
        self.put(Api::Track, &format!("/customers/{customer_id}"), attributes)
            .await
    }

    /// A customer's attributes (App API).
    pub async fn customer(&self, customer_id: &str) -> Result<Value> {
        self.get(Api::App, &format!("/customers/{customer_id}/attributes"))
            .await
    }

    pub async fn delete_customer(&self, customer_id: &str) -> Result<Value> {
        self.delete(Api::Track, &format!("/customers/{customer_id}"))
            .await
    }

    /// Track an event; `data` is sent only when it is a non-empty object.
    pub async fn track_event(&self, customer_id: &str, name: &str, data: Value) -> Result<Value> {
        let mut body = json!({ "name": name });
        if data.as_object().is_some_and(|d| !d.is_empty()) {
            body["data"] = data;
        }
        self.post(
            Api::Track,
            &format!("/customers/{customer_id}/events"),
            body,
        )
        .await
    }

    pub async fn campaigns(&self) -> Result<Value> {
        self.get(Api::App, "/campaigns").await
    }

    pub async fn campaign(&self, id: &str) -> Result<Value> {
        self.get(Api::App, &format!("/campaigns/{id}")).await
    }

    pub async fn campaign_metrics(&self, id: &str) -> Result<Value> {
        self.get(Api::App, &format!("/campaigns/{id}/metrics"))
            .await
    }

    /// Trigger an API-triggered broadcast.
    pub async fn trigger_campaign(&self, id: &str, payload: Value) -> Result<Value> {
        self.post(Api::App, &format!("/campaigns/{id}/triggers"), payload)
            .await
    }

    /// Send a transactional email.
    pub async fn send_email(&self, payload: Value) -> Result<Value> {
        self.post(Api::App, "/send/email", payload).await
    }
}

/// Reads `CUSTOMERIO_*` env vars and registers a shared [`CustomerIo`] client.
pub struct CustomerIoServiceProvider;

impl ServiceProvider for CustomerIoServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = CustomerIoConfig::default();
        config.set(CustomerIoConfig {
            site_id: env.get("CUSTOMERIO_SITE_ID").unwrap_or_default(),
            api_key: env.get("CUSTOMERIO_API_KEY").unwrap_or_default(),
            app_key: env.get("CUSTOMERIO_APP_KEY").unwrap_or_default(),
            track_url: env
                .get("CUSTOMERIO_TRACK_URL")
                .unwrap_or(defaults.track_url),
            app_url: env.get("CUSTOMERIO_APP_URL").unwrap_or(defaults.app_url),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<CustomerIoConfig>().clone();
        app.instance(CustomerIo::new(config));
    }
}
