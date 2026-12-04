use laravel::config::filesystems::{Filesystems, LocalDisk, S3Disk};
use laravel::config::{self, Env};

/// The `documents` disk keeps evidence and generated records (B1.11): a MinIO bucket when
/// `DOCUMENTS_BUCKET` is set, otherwise a private local folder for development and tests.
#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);
    let value = |key: &str| env.get::<String>(key).unwrap_or_default();

    match value("DOCUMENTS_BUCKET") {
        bucket if !bucket.trim().is_empty() => {
            let region = Some(value("DOCUMENTS_REGION"))
                .filter(|region| !region.is_empty())
                .unwrap_or_else(|| "us-east-1".to_string());

            filesystems.add_disk(
                "documents",
                S3Disk::new(bucket, region)
                    .endpoint(value("DOCUMENTS_ENDPOINT"))
                    .path_style()
                    .credentials(value("DOCUMENTS_ACCESS_KEY_ID"), value("DOCUMENTS_SECRET_ACCESS_KEY")),
            );
        }
        _ => {
            filesystems.add_disk("documents", LocalDisk::new("storage/app/documents"));
        }
    }

    filesystems
}
