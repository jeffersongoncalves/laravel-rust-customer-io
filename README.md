![Laravel Rust Customer.io](banners/laravel-rust-customer-io.png)

# Laravel Rust Customer.io

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-customer-io?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-customer-io/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-customer-io/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-customer-io/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-customer-io?style=flat-square)](LICENSE.md)

[Customer.io](https://customer.io) client for [Laravel for Rust](https://laravel.com/rust): the Track API (identify, events, delete) and the App API (customer attributes, campaigns, transactional email). Built on the framework's HTTP client — `laravel::http::client::fake()` works in your tests.

Rust port of [jeffersongoncalves/laravel-customer-io](https://github.com/jeffersongoncalves/laravel-customer-io).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-customer-io = { git = "https://github.com/jeffersongoncalves/laravel-rust-customer-io" }
```

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_rust_customer_io::CustomerIoServiceProvider);
    })
```

## Configuration

| Env | Default | Meaning |
|---|---|---|
| `CUSTOMERIO_SITE_ID` | — | Track API (basic auth user) |
| `CUSTOMERIO_API_KEY` | — | Track API (basic auth password) |
| `CUSTOMERIO_APP_KEY` | — | App API bearer key |
| `CUSTOMERIO_TRACK_URL` | `https://track.customer.io/api/v1` | Use `track-eu.customer.io` for EU accounts |
| `CUSTOMERIO_APP_URL` | `https://api.customer.io/v1` | Use `api-eu.customer.io` for EU accounts |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_customer_io::{CustomerIo, CustomerIoError};
use serde_json::json;

async fn example(cio: Inject<CustomerIo>) -> Result<(), CustomerIoError> {
    cio.identify("42", json!({ "email": "ada@acme.com", "plan": "pro" })).await?;
    cio.track_event("42", "purchased", json!({ "amount": 49 })).await?;
    cio.customer("42").await?;
    cio.trigger_campaign("7", json!({ "data": { "headline": "Hi" } })).await?;
    cio.campaign_metrics("7").await?;
    cio.send_email(json!({
        "transactional_message_id": 3,
        "to": "ada@acme.com",
        "identifiers": { "id": "42" },
    })).await?;
    cio.delete_customer("42").await?;
    Ok(())
}
```

Raw calls: `cio.get(Api::App, "/segments")`, `post/put/delete(Api::Track, ...)`. Every call returns `serde_json::Value`; `CustomerIoError` is `Api { status, message, body }` or `Http`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
