use laravel::console::{Console, command};

use crate::actions::{accounts, audit};

/// Disable accounts that have been idle longer than the rule set allows.
#[command("accounts:disable-dormant")]
async fn disable_dormant(console: &mut Console) -> laravel::Result<()> {
    let disabled = accounts::disable_dormant().await?;

    console.info(format!("{disabled} dormant account(s) disabled."));

    Ok(())
}

/// Re-check every hash, link and signature in the audit log.
#[command("audit:verify")]
async fn verify(console: &mut Console) -> laravel::Result<()> {
    let check = audit::verify_chain().await?;

    match check.broken_at {
        None => console.success(format!("{} audit events verified.", check.checked)),
        Some(sequence) => console.error(format!("The audit chain breaks at event {sequence}.")),
    }

    Ok(())
}
