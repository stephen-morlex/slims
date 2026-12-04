//! Forwarding (B2.8): a scheduled job sends what this tier holds up to the tier above (relay to
//! state, state to national) and pulls the tier above's downstream feed.

use laravel::http::Method;
use serde::Serialize;

use crate::actions::downstream::{self, Applied};
use crate::actions::sync::{self, Receipt};
use crate::config::sync::sync;
use crate::support::signed_request;

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Forwarded {
    /// Chains sent, and how many envelopes the tier above newly accepted from them.
    pub bundles: usize,
    pub accepted: usize,
    /// Envelopes the tier above refused; it pushes each refusal back down the feed.
    pub refused: usize,
    /// Chains the tier above stopped early, such as on a gap it asks to have resent.
    pub stopped: Vec<String>,
    /// Chains the tier above would not take, such as a device it has not enrolled.
    pub failed: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Round {
    pub forwarded: Forwarded,
    pub pulled: Option<Applied>,
}

/// One forwarding round: send everything unforwarded, then pull the feed. `None` at the top tier.
pub async fn run() -> laravel::Result<Option<Round>> {
    if sync().upstream().is_none() {
        return Ok(None);
    }

    let forwarded = forward().await?;
    let pulled = downstream::pull().await?;

    Ok(Some(Round { forwarded, pulled }))
}

/// Sends each unforwarded chain upstream and marks it forwarded up to the head the tier above reports.
pub async fn forward() -> laravel::Result<Forwarded> {
    let mut forwarded = Forwarded::default();
    let Some(upstream) = sync().upstream() else {
        return Ok(forwarded);
    };

    for bundle in sync::pending_bundles().await? {
        let body = bundle.to_courier_bytes();
        let response = signed_request::send(&upstream, Method::POST, "/api/sync/bundles", Some(body)).await?;
        forwarded.bundles += 1;

        let receipt = match response.status().as_u16() {
            200 | 409 => response.json::<Receipt>()?,
            status => {
                forwarded.failed.push(format!("{}: status {status}", bundle.device_id));
                continue;
            }
        };

        sync::mark_chain_forwarded(&bundle.device_id, receipt.head_sequence).await?;
        forwarded.accepted += receipt.accepted;
        forwarded.refused += receipt.rejected.len();
        if let Some(stopped) = receipt.stopped {
            forwarded.stopped.push(format!("{}: {stopped}", bundle.device_id));
        }
    }

    Ok(forwarded)
}
