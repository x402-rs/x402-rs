//! Live Base Mainnet (eip155:8453) x402 v2 client binary using `x402-reqwest`
//! and `V2Eip155ExactClient`.
//!
//! Targets live pay-per-call endpoints on https://x402apis.dev (USDC on Base Mainnet):
//!   - domain  : GET  /v1/domain-trust?domain=stripe.com  ($0.01)
//!   - sec     : GET  /v1/sec-snapshot?ticker=AAPL        ($0.02)
//!   - dossier : POST /v1/company-dossier                 ($0.025)
//!
//! Remote Streamable HTTP MCP is also available at https://x402apis.dev/mcp
//! (for agents with an x402-capable client or wallet): verify_domain_trust,
//! get_sec_filings, get_company_dossier.
//!
//! Usage:
//!   # Zero-cost discovery + 402 preflight (no wallet required):
//!   cargo run -p x402-reqwest-exact --bin x402apis_base_mainnet -- domain stripe.com
//!
//!   # Live Base Mainnet USDC call ($0.01 - $0.025):
//!   EVM_PRIVATE_KEY=0x... cargo run -p x402-reqwest-exact --bin x402apis_base_mainnet -- domain stripe.com
//!   EVM_PRIVATE_KEY=0x... cargo run -p x402-reqwest-exact --bin x402apis_base_mainnet -- sec AAPL
//!   EVM_PRIVATE_KEY=0x... cargo run -p x402-reqwest-exact --bin x402apis_base_mainnet -- dossier stripe.com

use std::env;
use std::error::Error;
use std::sync::Arc;

use alloy_signer_local::PrivateKeySigner;
use reqwest::Client;
use x402_chain_eip155::V2Eip155ExactClient;
use x402_reqwest::{ReqwestWithPayments, ReqwestWithPaymentsBuild, X402Client};

const BASE_URL: &str = "https://x402apis.dev";

enum TargetRequest {
    Get(String),
    PostJson { url: String, body: String },
}

fn json_escape(input: &str) -> String {
    input.replace('\\', "\\\\").replace('"', "\\\"")
}

fn build_request(mode: &str, target: &str, ticker: Option<&str>) -> Result<TargetRequest, String> {
    match mode {
        "domain" => Ok(TargetRequest::Get(format!(
            "{BASE_URL}/v1/domain-trust?domain={target}"
        ))),
        "sec" => Ok(TargetRequest::Get(format!(
            "{BASE_URL}/v1/sec-snapshot?ticker={target}"
        ))),
        "dossier" => {
            let escaped_domain = json_escape(target);
            let body = match ticker {
                Some(t) => format!(
                    r#"{{"domain":"{}","ticker":"{}"}}"#,
                    escaped_domain,
                    json_escape(t)
                ),
                None => format!(r#"{{"domain":"{}"}}"#, escaped_domain),
            };
            Ok(TargetRequest::PostJson {
                url: format!("{BASE_URL}/v1/company-dossier"),
                body,
            })
        }
        other => Err(format!(
            "Unsupported mode '{other}'. Use: domain | sec | dossier"
        )),
    }
}

async fn run_preflight(req: &TargetRequest) -> Result<(), Box<dyn Error>> {
    println!("EVM_PRIVATE_KEY not set — running zero-cost x402 discovery & 402 preflight.\n");
    let client = Client::new();

    let discovery = client
        .get(format!("{BASE_URL}/.well-known/x402"))
        .send()
        .await?;
    println!(
        "Discovery ({BASE_URL}/.well-known/x402): HTTP {}",
        discovery.status()
    );

    let (label, probe) = match req {
        TargetRequest::Get(url) => (format!("GET {url}"), client.get(url).send().await?),
        TargetRequest::PostJson { url, body } => (
            format!("POST {url}"),
            client
                .post(url)
                .header("Content-Type", "application/json")
                .body(body.clone())
                .send()
                .await?,
        ),
    };

    let has_header = probe.headers().contains_key("payment-required");
    println!(
        "Probe ({label}): HTTP {} | PAYMENT-REQUIRED: {has_header}",
        probe.status()
    );
    println!("{}", probe.text().await?);
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("domain");
    let default_target = if mode == "sec" { "AAPL" } else { "stripe.com" };
    let target = args.get(1).map(String::as_str).unwrap_or(default_target);
    let ticker = args.get(2).map(String::as_str);

    let req = build_request(mode, target, ticker)?;

    let private_key = env::var("EVM_PRIVATE_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let Some(private_key) = private_key else {
        return run_preflight(&req).await;
    };

    let signer: Arc<PrivateKeySigner> = Arc::new(private_key.parse()?);
    let x402_client = X402Client::new().register(V2Eip155ExactClient::new(signer));
    let http_client = Client::new().with_payments(x402_client).build();

    let (label, response) = match req {
        TargetRequest::Get(url) => (format!("GET {url}"), http_client.get(&url).send().await?),
        TargetRequest::PostJson { url, body } => (
            format!("POST {url}"),
            http_client
                .post(&url)
                .header("Content-Type", "application/json")
                .body(body)
                .send()
                .await?,
        ),
    };

    let receipt = response
        .headers()
        .get("x-delivery-receipt-sha256")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("n/a")
        .to_string();

    println!("Endpoint: {label}");
    println!("Status: {}", response.status());
    println!("X-Delivery-Receipt-SHA256: {receipt}");
    println!("{}", response.text().await?);
    Ok(())
}
