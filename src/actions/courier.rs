//! The encrypted USB courier (B2.10): when there is no link, a tier writes what it would have sent
//! to a file sealed to the other tier's key, and the other tier imports it.

use laravel::db;
use serde::Serialize;
use sync_core::{CourierPackage, CourierReceipt};

use crate::actions::downstream::{self, Applied};
use crate::actions::sync::{self, Received};
use crate::actions::{audit, devices};
use crate::config::sync::sync;
use crate::support::actor::Actor;

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Imported {
    pub from: String,
    pub bundles: usize,
    pub accepted: usize,
    pub duplicates: usize,
    pub refused: usize,
    pub unknown_devices: Vec<String>,
    pub feed: Option<Applied>,
    pub receipts: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Exported {
    Sealed(Vec<u8>),
    Refused(&'static str),
}

/// A package for the tier above: everything this tier has not yet forwarded.
pub async fn export_up() -> laravel::Result<Exported> {
    let sync = sync();
    let Some(upstream) = sync.upstream() else {
        return Ok(Exported::Refused("this tier has no tier above configured"));
    };

    let package = CourierPackage {
        from: sync.device_id.clone(),
        to: upstream.device_id.clone(),
        created_at: laravel::now().timestamp().to_string(),
        bundles: sync::pending_bundles().await?,
        ..CourierPackage::default()
    };

    seal(&package, &upstream.public_key)
}

/// A package for a relay below: this tier's whole downstream feed, and receipts for what this tier
/// holds from that relay's office so the relay can mark it forwarded.
pub async fn export_down(relay_id: &str) -> laravel::Result<Exported> {
    let Some(relay) = devices::find(relay_id)
        .await?
        .filter(|device| device.is_relay() && !device.is_revoked())
    else {
        return Ok(Exported::Refused("there is no enrolled relay with this ID"));
    };

    let office_id = &relay.office_id;
    let office_devices = db::query!("SELECT id FROM devices WHERE office_id = {office_id}")
        .select_as::<String>()
        .await?;
    let receipts = sync::inbox_heads()
        .await?
        .into_iter()
        .filter(|(device_id, _)| office_devices.contains(device_id))
        .map(|(device_id, head_sequence)| CourierReceipt {
            device_id,
            head_sequence,
        })
        .collect();

    let mut feed = downstream::feed(0).await?;
    while (feed.envelopes.len() as i64) % downstream::PAGE == 0 && !feed.envelopes.is_empty() {
        let after = feed.envelopes.last().map_or(0, |envelope| envelope.sequence);
        let next = downstream::feed(after).await?;
        if next.envelopes.is_empty() {
            break;
        }
        feed.envelopes.extend(next.envelopes);
    }

    let package = CourierPackage {
        from: sync().device_id,
        to: relay.id.clone(),
        created_at: laravel::now().timestamp().to_string(),
        downstream: Some(feed),
        receipts,
        ..CourierPackage::default()
    };

    seal(&package, &relay.public_key)
}

fn seal(package: &CourierPackage, recipient_public_key: &str) -> laravel::Result<Exported> {
    let key = sync().key()?;

    package
        .seal(&key, recipient_public_key)
        .map(Exported::Sealed)
        .map_err(|error| laravel::Error::msg(error.to_string()))
}

#[derive(Debug, Clone, PartialEq)]
pub enum Import {
    Imported(Imported),
    Refused(String),
}

/// Opens a package addressed to this tier and receives it as if it had come over the network.
pub async fn import(sealed: &[u8]) -> laravel::Result<Import> {
    let sync = sync();
    let upstream = sync.upstream();

    let mut keys = std::collections::HashMap::new();
    if let Some(upstream) = &upstream {
        keys.insert(upstream.device_id.clone(), upstream.public_key.clone());
    }
    for device in devices::all().await? {
        if !device.is_revoked() {
            keys.entry(device.id.clone()).or_insert(device.public_key.clone());
        }
    }

    let package = match CourierPackage::open(sealed, &sync.key()?, |from| keys.get(from).cloned()) {
        Ok(package) if package.to == sync.device_id => package,
        Ok(_) => return Ok(Import::Refused("the package is addressed to another tier".into())),
        Err(error) => return Ok(Import::Refused(error.to_string())),
    };
    let from_upstream = upstream
        .as_ref()
        .is_some_and(|upstream| upstream.device_id == package.from);

    let mut imported = Imported {
        from: package.from.clone(),
        ..Imported::default()
    };

    for bundle in &package.bundles {
        imported.bundles += 1;
        match sync::receive(bundle).await? {
            Received::Receipt(receipt) => {
                imported.accepted += receipt.accepted;
                imported.duplicates += receipt.duplicates;
                imported.refused += receipt.rejected.len();
            }
            Received::UnknownDevice => imported.unknown_devices.push(bundle.device_id.clone()),
        }
    }

    if from_upstream && let Some(upstream) = &upstream {
        if let Some(feed) = &package.downstream {
            imported.feed = Some(downstream::apply(feed, upstream).await?);
        }
        for receipt in &package.receipts {
            sync::mark_chain_forwarded(&receipt.device_id, receipt.head_sequence).await?;
            imported.receipts += 1;
        }
    }

    let after = serde_json::to_value(&imported)?;
    audit::record(
        &Actor::device(&package.from, &sync.office_id),
        audit::Change {
            entity_type: "courier_package",
            entity_id: &package.created_at,
            action: "imported",
            before: None,
            after: Some(&after),
            reason: None,
        },
    )
    .await?;

    Ok(Import::Imported(imported))
}
