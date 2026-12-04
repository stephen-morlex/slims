use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE rule_sets (
            id bigserial PRIMARY KEY,
            version integer UNIQUE,
            status text NOT NULL CHECK (status IN ('proposed', 'published', 'rejected')),
            effective_from timestamptz NOT NULL,
            gazette_ref text NOT NULL,
            decision_id uuid REFERENCES decisions (id),
            created_at timestamptz NOT NULL,
            CHECK ((status = 'published') = (version IS NOT NULL))
        );

        CREATE TABLE rule_parameters (
            rule_set_id bigint NOT NULL REFERENCES rule_sets (id),
            key text NOT NULL,
            value double precision NOT NULL,
            PRIMARY KEY (rule_set_id, key)
        );

        INSERT INTO rule_sets (version, status, effective_from, gazette_ref, created_at)
            VALUES (1, 'published', '2009-02-18T00:00:00Z', 'Land Act, 2009 (starting values)', now());

        INSERT INTO rule_parameters (rule_set_id, key, value)
            SELECT id, parameter.key, parameter.value
            FROM rule_sets, (VALUES
                ('ministry_approval_feddans', 250),
                ('overlap_tolerance_m2', 5),
                ('parcel_lock_minutes', 60),
                ('dormant_account_days', 60)
            ) AS parameter (key, value)
            WHERE version = 1;",
    )
    .unprepared()
    .await?;

    Ok(())
}
