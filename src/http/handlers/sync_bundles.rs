use laravel::prelude::*;
use serde_json::json;
use sync_core::Bundle;

use crate::actions::sync::{self, Received};

/// Receives a signed bundle from an enrolled device or a lower tier.
pub async fn store(request: Request) -> laravel::Result<Response> {
    let body = request.content().or_abort(400)?;
    let Ok(bundle) = Bundle::from_courier_bytes(body) else {
        return Ok(Json(json!({ "message": "The body is not a sync bundle." })).with_status(StatusCode::BAD_REQUEST));
    };

    let receipt = match sync::receive(&bundle).await? {
        Received::Receipt(receipt) => receipt,
        Received::UnknownDevice => {
            return Ok(Json(json!({ "message": "The device is not enrolled." })).with_status(StatusCode::FORBIDDEN));
        }
    };

    let status = if receipt.stopped.is_some() {
        StatusCode::CONFLICT
    } else {
        StatusCode::OK
    };

    Ok(Json(receipt).with_status(status))
}
