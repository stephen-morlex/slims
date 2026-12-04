//! Replay (B2.11): a lost county relay is rebuilt from the state hub. The hub's feed restores
//! devices, rule sets, decisions and locks; its log restores every envelope the relay's office
//! sent, with the outcome the hub recorded.

use laravel::db;
use laravel::http::Method;
use serde::Serialize;
use sync_core::Envelope;

use crate::actions::downstream;
use crate::actions::sync::{self, LogEntry, Restored};
use crate::config::sync::sync;
use crate::support::signed_request;

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Replayed {
    pub feed_applied: usize,
    pub restored: usize,
    pub already_held: usize,
    pub unknown_devices: Vec<String>,
    pub broken: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Replay {
    Replayed(Replayed),
    Refused(&'static str),
}

/// Rebuilds this relay from the tier above. It runs only on an empty relay, so a mistaken run
/// cannot mix two histories.
pub async fn run() -> laravel::Result<Replay> {
    let Some(upstream) = sync().upstream() else {
        return Ok(Replay::Refused("this tier has no tier above to replay from"));
    };

    let held = db::query!("SELECT (SELECT count(*) FROM sync_inbox) + (SELECT count(*) FROM sync_outbox)")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if held > 0 {
        return Ok(Replay::Refused(
            "this relay already holds events; replay runs only on an empty relay",
        ));
    }

    // The feed first: it carries the devices whose envelopes the log holds.
    let mut replayed = Replayed {
        feed_applied: downstream::pull().await?.map_or(0, |pulled| pulled.applied),
        ..Replayed::default()
    };
    let mut after = 0;

    loop {
        let path = format!("/api/sync/log?after={after}");
        let response = signed_request::send(&upstream, Method::GET, &path, None).await?;
        if !response.successful() {
            return Err(laravel::Error::msg(format!(
                "the tier above refused the replay log with status {}",
                response.status()
            )));
        }
        let page: Vec<LogEntry> = response.json()?;

        for entry in &page {
            let envelope: Envelope = serde_json::from_str(&entry.envelope)?;
            match sync::restore(&envelope, &entry.outcome, entry.reason.as_deref()).await? {
                Restored::Restored => replayed.restored += 1,
                Restored::AlreadyHeld => replayed.already_held += 1,
                Restored::UnknownDevice => {
                    if !replayed.unknown_devices.contains(&envelope.device_id) {
                        replayed.unknown_devices.push(envelope.device_id.clone());
                    }
                }
                Restored::Broken(error) => replayed.broken.push(format!("{}: {error}", envelope.device_id)),
            }
            after = entry.position;
        }

        if (page.len() as i64) < sync::BUNDLE_LIMIT {
            break;
        }
    }

    Ok(Replay::Replayed(replayed))
}
