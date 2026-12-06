use crate::actions::{downstream, sync};
use crate::support::signed_request;
use laravel::prelude::*;

#[laravel::query]
pub struct After {
    #[default]
    #[validate(min_value(0))]
    after: i64,
}

/// This tier's downstream feed after a sequence, for a relay or device that signs the request (B2.9).
pub async fn downstream(Query(query): Query<After>, request: Request) -> laravel::Result<Response> {
    if signed_request::caller(&request, b"").await?.is_none() {
        return Err(laravel::abort(401));
    }

    Ok(Json(downstream::feed(query.after as u64).await?).into_response())
}

/// The replay log for the calling relay's office (B2.11).
pub async fn log(Query(query): Query<After>, request: Request) -> laravel::Result<Response> {
    let Some(relay) = signed_request::caller(&request, b"")
        .await?
        .filter(|device| device.is_relay())
    else {
        return Err(laravel::abort(401));
    };
    if !crate::config::sync::sync().authority().serves_relays {
        return Ok(
            Json(serde_json::json!({ "message": "Only a state hub or the national tier serves relays." }))
                .with_status(StatusCode::MISDIRECTED_REQUEST),
        );
    }

    Ok(Json(sync::log(&relay.office_id, query.after).await?).into_response())
}
