use laravel::console::{Console, command};

use crate::actions::deadlines;

/// Send deadline reminders, close windows that have run out, and alert on breached and escalated deadlines (B5.6).
#[command("deadlines:sweep")]
async fn sweep(console: &mut Console) -> laravel::Result<()> {
    let swept = deadlines::sweep().await?;

    console.info(format!(
        "{} reminder(s), {} window(s) closed, {} breach(es), {} escalation(s).",
        swept.reminders, swept.closings, swept.breaches, swept.escalations
    ));

    Ok(())
}
