use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "ALTER TABLE devices
            ADD COLUMN kind text NOT NULL DEFAULT 'tablet' CHECK (kind IN ('tablet', 'relay')),
            ADD COLUMN revoked_after_sequence bigint,
            ADD COLUMN revoked_reason text,
            ADD CHECK ((revoked_at IS NULL) = (revoked_after_sequence IS NULL));

        CREATE TABLE device_keys (
            device_id text NOT NULL REFERENCES devices (id),
            from_sequence bigint NOT NULL,
            public_key text NOT NULL,
            created_at timestamptz NOT NULL DEFAULT now(),
            PRIMARY KEY (device_id, from_sequence)
        );

        ALTER TABLE sync_inbox
            ADD COLUMN position bigserial UNIQUE,
            ADD COLUMN forwarded_at timestamptz,
            ADD COLUMN upstream_outcome text CHECK (upstream_outcome IN ('refused')),
            ADD COLUMN upstream_reason text;
        ALTER TABLE sync_outbox
            ADD COLUMN upstream_outcome text CHECK (upstream_outcome IN ('refused')),
            ADD COLUMN upstream_reason text;

        CREATE INDEX sync_inbox_unforwarded_index ON sync_inbox (device_id, sequence) WHERE forwarded_at IS NULL;

        CREATE TABLE sync_downstream (
            sequence bigint PRIMARY KEY,
            event_id uuid NOT NULL UNIQUE,
            hash text NOT NULL,
            envelope jsonb NOT NULL,
            created_at timestamptz NOT NULL DEFAULT now()
        );

        CREATE TABLE sync_heads (
            chain text PRIMARY KEY,
            sequence bigint NOT NULL,
            hash text NOT NULL,
            updated_at timestamptz NOT NULL DEFAULT now()
        );

        CREATE TABLE upstream_decisions (
            decision_id uuid PRIMARY KEY,
            kind text NOT NULL,
            subject_type text NOT NULL,
            subject_id text NOT NULL,
            outcome text NOT NULL,
            decided_at timestamptz NOT NULL
        );

        ALTER TABLE rule_sets ADD COLUMN received_from_upstream boolean NOT NULL DEFAULT false;

        ALTER TABLE rights DROP CONSTRAINT rights_status_check;
        ALTER TABLE rights ADD CONSTRAINT rights_status_check
            CHECK (status IN ('live', 'ended', 'refused_upstream'));",
    )
    .unprepared()
    .await?;

    Ok(())
}
