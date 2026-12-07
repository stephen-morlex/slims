mod accounts;
mod admin_units;
mod deadlines;
mod documents;
mod inspire;
mod protected_layers;
mod sync;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.call(disable_dormant_accounts).daily();
    schedule.command("sync:forward").every_minute().without_overlapping();
    schedule.command("documents:verify").daily();
    schedule.command("deadlines:sweep").hourly().without_overlapping();
}

async fn disable_dormant_accounts() -> laravel::Result<()> {
    crate::actions::accounts::disable_dormant().await?;

    Ok(())
}
