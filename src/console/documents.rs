use laravel::console::{Console, command};

use crate::actions::documents::{self, Integrity};

/// Re-read every stored document and check it against the hash taken when it was stored.
#[command("documents:verify")]
async fn verify(console: &mut Console) -> laravel::Result<()> {
    let results = documents::verify_all().await?;
    let mut problems = 0;

    for (document, integrity) in &results {
        match integrity {
            Integrity::Intact => {}
            Integrity::Altered { actual_sha256 } => {
                problems += 1;
                console.error(format!(
                    "Document {} ({}) was altered: stored {}, now {actual_sha256}.",
                    document.id, document.original_name, document.sha256
                ));
            }
            Integrity::Missing => {
                problems += 1;
                console.error(format!(
                    "Document {} ({}) is missing from the store.",
                    document.id, document.original_name
                ));
            }
        }
    }

    if problems == 0 {
        console.success(format!("All {} document(s) match their hashes.", results.len()));
        Ok(())
    } else {
        Err(laravel::Error::msg(format!("{problems} document(s) failed the check")))
    }
}
