use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("SYNC_DEVICE_ID", "test-relay"),
            ("SYNC_OFFICE_ID", "test-county"),
            ("SYNC_SIGNING_KEY", "XM5gDzdaFXKESwEFX3gei6LAp6DyFkvmJ5t91tCj9kU="),
            ("SYNC_TIER", "state"),
            ("SYNC_UPSTREAM_URL", ""),
            ("SYNC_UPSTREAM_DEVICE_ID", ""),
            ("SYNC_UPSTREAM_PUBLIC_KEY", ""),
            ("FILESYSTEM_DISK", "local"),
            ("DOCUMENTS_BUCKET", ""),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}
