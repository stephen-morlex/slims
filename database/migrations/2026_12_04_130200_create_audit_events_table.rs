use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE audit_events (
            sequence bigint PRIMARY KEY,
            event_id uuid NOT NULL UNIQUE,
            entity_type text NOT NULL,
            entity_id text NOT NULL,
            action text NOT NULL,
            before_hash text,
            after_hash text,
            after jsonb,
            reason text,
            user_id bigint REFERENCES users (id),
            device_id text,
            office_id text NOT NULL,
            ip_address text,
            occurred_at timestamptz NOT NULL,
            prev_hash text NOT NULL,
            hash text NOT NULL,
            signature text NOT NULL
        );
        CREATE INDEX audit_events_entity_index ON audit_events (entity_type, entity_id);

        CREATE FUNCTION audit_events_are_append_only() RETURNS trigger AS $$
        BEGIN
            RAISE EXCEPTION 'audit_events is append-only';
        END;
        $$ LANGUAGE plpgsql;

        CREATE TRIGGER audit_events_no_update_or_delete
            BEFORE UPDATE OR DELETE ON audit_events
            FOR EACH ROW EXECUTE FUNCTION audit_events_are_append_only();

        CREATE TRIGGER audit_events_no_truncate
            BEFORE TRUNCATE ON audit_events
            FOR EACH STATEMENT EXECUTE FUNCTION audit_events_are_append_only();",
    )
    .unprepared()
    .await?;

    Ok(())
}
