//! Requests between tiers signed with the caller's device key, for the endpoints that hand out
//! locks, the downstream feed and the replay log: only an enrolled, unrevoked relay or device gets in.

use laravel::prelude::*;

use crate::actions::devices::{self, Device};
use crate::config::sync::sync;

pub const DEVICE_HEADER: &str = "x-slims-device";
pub const TIMESTAMP_HEADER: &str = "x-slims-timestamp";
pub const SIGNATURE_HEADER: &str = "x-slims-signature";

/// How far apart the caller's and this tier's clocks may be, in seconds.
pub const CLOCK_SKEW: i64 = 300;

/// The headers that sign a request from this tier with its own key.
pub fn headers(method: &str, path_and_query: &str, body: &[u8]) -> laravel::Result<[(&'static str, String); 3]> {
    let sync = sync();

    Ok(sign_with(&sync.key()?, &sync.device_id, method, path_and_query, body))
}

/// The headers that sign a request with any device's key, such as a field tablet's.
pub fn sign_with(
    key: &signing::DeviceKey,
    device_id: &str,
    method: &str,
    path_and_query: &str,
    body: &[u8],
) -> [(&'static str, String); 3] {
    let timestamp = laravel::now().timestamp().as_second();
    let signature = key.sign(message(method, path_and_query, timestamp, body).as_bytes());

    [
        (DEVICE_HEADER, device_id.to_string()),
        (TIMESTAMP_HEADER, timestamp.to_string()),
        (SIGNATURE_HEADER, signature),
    ]
}

/// The enrolled device that signed this request, if its signature, key and clock check out.
pub async fn caller(request: &Request, body: &[u8]) -> laravel::Result<Option<Device>> {
    let (Some(device_id), Some(timestamp), Some(signature)) = (
        request.header(DEVICE_HEADER),
        request
            .header(TIMESTAMP_HEADER)
            .and_then(|value| value.parse::<i64>().ok()),
        request.header(SIGNATURE_HEADER),
    ) else {
        return Ok(None);
    };

    if (laravel::now().timestamp().as_second() - timestamp).abs() > CLOCK_SKEW {
        return Ok(None);
    }

    let Some(device) = devices::find(device_id).await?.filter(|device| !device.is_revoked()) else {
        return Ok(None);
    };

    let path_and_query = request
        .uri()
        .path_and_query()
        .map_or_else(|| request.path().to_string(), |value| value.as_str().to_string());
    let message = message(request.method().as_str(), &path_and_query, timestamp, body);

    Ok(signing::verify(&device.public_key, message.as_bytes(), signature)
        .is_ok()
        .then_some(device))
}

fn message(method: &str, path_and_query: &str, timestamp: i64, body: &[u8]) -> String {
    format!(
        "{}\n{path_and_query}\n{timestamp}\n{}",
        method.to_uppercase(),
        signing::sha256_hex(body)
    )
}

/// Sends a request signed with this tier's key to the tier above.
pub async fn send(
    upstream: &crate::config::sync::Upstream,
    method: laravel::http::Method,
    path_and_query: &str,
    body: Option<Vec<u8>>,
) -> laravel::Result<laravel::http::client::Response> {
    let bytes = body.unwrap_or_default();
    let headers = headers(method.as_str(), path_and_query, &bytes)?;
    let mut request = laravel::http::client::request(method, format!("{}{path_and_query}", upstream.url))
        .headers(headers)
        .accept_json();
    if !bytes.is_empty() {
        request = request.body(bytes, "application/json");
    }

    Ok(request.await?)
}
