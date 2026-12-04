use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE devices (
            id text PRIMARY KEY,
            office_id text NOT NULL,
            public_key text NOT NULL,
            enrolled_at timestamptz NOT NULL DEFAULT now(),
            revoked_at timestamptz
        );

        CREATE TABLE sync_outbox (
            sequence bigint PRIMARY KEY,
            event_id uuid NOT NULL UNIQUE,
            hash text NOT NULL,
            envelope jsonb NOT NULL,
            forwarded_at timestamptz,
            created_at timestamptz NOT NULL DEFAULT now()
        );

        CREATE TABLE sync_inbox (
            event_id uuid PRIMARY KEY,
            device_id text NOT NULL REFERENCES devices (id),
            sequence bigint NOT NULL,
            hash text NOT NULL,
            envelope jsonb NOT NULL,
            outcome text NOT NULL CHECK (outcome IN ('applied', 'conflict', 'rejected')),
            reason text,
            received_at timestamptz NOT NULL DEFAULT now(),
            UNIQUE (device_id, sequence)
        );

        CREATE TABLE parcel_locks (
            id uuid PRIMARY KEY,
            parcel_id uuid NOT NULL REFERENCES parcels (id),
            office_id text NOT NULL,
            case_ref text NOT NULL,
            acquired_at timestamptz NOT NULL DEFAULT now(),
            expires_at timestamptz NOT NULL,
            released_at timestamptz
        );
        CREATE UNIQUE INDEX parcel_locks_one_active_per_parcel
            ON parcel_locks (parcel_id) WHERE released_at IS NULL;",
    )
    .unprepared()
    .await?;

    Ok(())
}
