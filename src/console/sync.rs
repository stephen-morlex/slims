use ladm_domain::Enrolment;
use laravel::console::{Console, command};
use signing::DeviceKey;

use crate::actions::courier::{self, Exported, Import};
use crate::actions::devices::{self, Enrolled, Revoked};
use crate::actions::replay::{self, Replay};
use crate::actions::{downstream, forwarding};
use crate::support::actor::Actor;

/// Generate an Ed25519 key pair for this relay or a field device.
#[command("sync:key")]
async fn key(console: &mut Console) -> laravel::Result<()> {
    let key = DeviceKey::generate().map_err(|error| laravel::Error::msg(error.to_string()))?;

    console.line(format!("SYNC_SIGNING_KEY={}", key.secret_base64()));
    console.line(format!("Public key: {}", key.public_key_base64()));

    Ok(())
}

/// Show this server's tier and what it may do, and fail if its sync settings are wrong (B1.4).
#[command("sync:check")]
async fn check(console: &mut Console) -> laravel::Result<()> {
    let sync = crate::config::sync::sync();
    let authority = sync.authority();
    let yes_no = |allowed: bool| if allowed { "yes" } else { "no" };

    console.line(format!(
        "Tier: {} ({})",
        sync.tier().map(|tier| tier.label()).unwrap_or("unknown"),
        sync.office_id
    ));
    console.line(format!(
        "Upstream: {}",
        sync.upstream()
            .map(|upstream| upstream.url)
            .unwrap_or_else(|| "none (top tier)".into())
    ));
    console.line(format!("Issues parcel locks: {}", yes_no(authority.issues_locks)));
    console.line(format!(
        "Publishes rule sets: {}",
        yes_no(authority.publishes_rule_sets)
    ));
    console.line(format!("Serves relays: {}", yes_no(authority.serves_relays)));
    console.line(format!(
        "Serves field devices: {}",
        yes_no(authority.serves_field_devices)
    ));

    let problems = sync.problems();
    if problems.is_empty() {
        console.info("Sync settings are complete.");
        return Ok(());
    }
    for problem in &problems {
        console.error(problem.clone());
    }

    Err(laravel::Error::msg(format!(
        "{} sync setting problem(s).",
        problems.len()
    )))
}

/// Enroll a device or relay so this tier accepts the bundles it signs.
#[command("sync:enroll")]
async fn enroll(
    /// The device's ID.
    device_id: String,
    /// The office the device belongs to.
    office_id: String,
    /// The device's base64 public key.
    public_key: String,
    /// Enroll a county relay rather than a tablet.
    #[arg(long)]
    relay: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let enrolment = Enrolment {
        device_id: device_id.clone(),
        office_id: office_id.clone(),
        kind: if relay {
            ladm_domain::DeviceKind::Relay
        } else {
            ladm_domain::DeviceKind::Tablet
        },
        public_key,
    };

    match devices::enroll(&Actor::system(), &enrolment).await? {
        Enrolled::Enrolled => console.success(format!("Device `{device_id}` enrolled for `{office_id}`.")),
        Enrolled::AlreadyEnrolled => console.info(format!("Device `{device_id}` is already enrolled.")),
        Enrolled::Refused(reason) => console.error(format!("Device `{device_id}` was not enrolled: {reason}.")),
    }

    Ok(())
}

/// Revoke a lost or compromised device: envelopes it signs after the revocation point are refused.
#[command("sync:revoke")]
async fn revoke(
    /// The device's ID.
    device_id: String,
    /// Why the device is revoked, such as "reported stolen".
    reason: String,
    /// The last sequence to accept from it; defaults to the last one this tier holds.
    #[arg(long)]
    after: Option<u64>,
    console: &mut Console,
) -> laravel::Result<()> {
    match devices::revoke(&Actor::system(), &device_id, &reason, after).await? {
        Revoked::Revoked { after_sequence } => console.success(format!(
            "Device `{device_id}` revoked; envelopes after {after_sequence} will be refused."
        )),
        Revoked::AlreadyRevoked => console.info(format!("Device `{device_id}` was already revoked.")),
        Revoked::UnknownDevice => console.error(format!("There is no device `{device_id}`.")),
    }

    Ok(())
}

/// Send unforwarded events to the tier above and pull its downstream feed.
#[command("sync:forward")]
async fn forward(console: &mut Console) -> laravel::Result<()> {
    let Some(round) = forwarding::run().await? else {
        console.info("This is the top tier; there is nothing to forward to.");
        return Ok(());
    };

    let forwarded = &round.forwarded;
    console.line(format!(
        "Sent {} chain(s): {} event(s) accepted, {} refused.",
        forwarded.bundles, forwarded.accepted, forwarded.refused
    ));
    for line in forwarded.stopped.iter().chain(forwarded.failed.iter()) {
        console.warn(line);
    }
    if let Some(pulled) = &round.pulled {
        console.line(format!(
            "Pulled {} feed event(s); now at {}.",
            pulled.applied, pulled.head_sequence
        ));
    }

    Ok(())
}

/// Pull the tier above's downstream feed only.
#[command("sync:pull")]
async fn pull(console: &mut Console) -> laravel::Result<()> {
    match downstream::pull().await? {
        Some(pulled) => console.line(format!(
            "Pulled {} feed event(s); now at {}.",
            pulled.applied, pulled.head_sequence
        )),
        None => console.info("This is the top tier; there is no feed to pull."),
    }

    Ok(())
}

/// Write an encrypted courier package for a USB stick.
#[command("sync:courier-export")]
async fn courier_export(
    /// Where to write the package, such as /media/usb/juba.slims.
    path: String,
    /// A relay below to send the feed and receipts to; without it, the package goes to the tier above.
    #[arg(long)]
    to: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let exported = match &to {
        Some(relay) => courier::export_down(relay).await?,
        None => courier::export_up().await?,
    };

    match exported {
        Exported::Sealed(bytes) => {
            tokio::fs::write(&path, &bytes).await?;
            console.success(format!("Wrote {} bytes to {path}.", bytes.len()));
        }
        Exported::Refused(reason) => console.error(format!("No package written: {reason}.")),
    }

    Ok(())
}

/// Import an encrypted courier package from a USB stick.
#[command("sync:courier-import")]
async fn courier_import(
    /// The package file.
    path: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let bytes = tokio::fs::read(&path).await?;

    match courier::import(&bytes).await? {
        Import::Imported(imported) => {
            console.success(format!(
                "Imported from `{}`: {} event(s) accepted, {} duplicate(s), {} refused, {} receipt(s).",
                imported.from, imported.accepted, imported.duplicates, imported.refused, imported.receipts
            ));
            for device in &imported.unknown_devices {
                console.warn(format!(
                    "Device `{device}` is not enrolled here; its bundle was skipped."
                ));
            }
            if let Some(feed) = &imported.feed {
                console.line(format!("Applied {} feed event(s).", feed.applied));
            }
        }
        Import::Refused(reason) => console.error(format!("The package was not imported: {reason}.")),
    }

    Ok(())
}

/// Rebuild this empty relay from the tier above's feed and replay log.
#[command("sync:replay")]
async fn replay_relay(console: &mut Console) -> laravel::Result<()> {
    match replay::run().await? {
        Replay::Replayed(replayed) => {
            console.success(format!(
                "Restored {} event(s) and {} feed event(s).",
                replayed.restored, replayed.feed_applied
            ));
            for device in &replayed.unknown_devices {
                console.warn(format!("Device `{device}` is unknown here; its events were skipped."));
            }
            for line in &replayed.broken {
                console.error(line);
            }
        }
        Replay::Refused(reason) => console.error(format!("Nothing was replayed: {reason}.")),
    }

    Ok(())
}
