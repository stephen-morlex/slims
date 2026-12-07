use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE folios (
            id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
            number text NOT NULL UNIQUE,
            parcel_id uuid NOT NULL REFERENCES parcels (id),
            parent_folio_id uuid REFERENCES folios (id),
            status text NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'closed')),
            opened_at timestamptz NOT NULL DEFAULT now(),
            closed_at timestamptz,
            CHECK ((status = 'closed') = (closed_at IS NOT NULL))
        );
        CREATE UNIQUE INDEX folios_one_open_per_parcel ON folios (parcel_id) WHERE status = 'open';
        CREATE INDEX folios_parent_index ON folios (parent_folio_id);

        ALTER TABLE rights
            ADD COLUMN folio_id uuid REFERENCES folios (id),
            ADD COLUMN priority integer,
            ADD COLUMN ended_at timestamptz;

        -- The number comes from the parcel, not a counter, so every tier that projects the same
        -- registration arrives at the same folio number.
        INSERT INTO folios (number, parcel_id, opened_at)
        SELECT 'F-' || upper(substr(replace(r.parcel_id::text, '-', ''), 1, 10)), r.parcel_id, min(r.created_at)
        FROM rights r GROUP BY r.parcel_id;

        UPDATE rights r SET folio_id = f.id, priority = ranked.priority,
                            ended_at = CASE WHEN r.status = 'live' THEN NULL ELSE r.created_at END
        FROM folios f,
             (SELECT id, row_number() OVER (PARTITION BY parcel_id ORDER BY created_at, id) AS priority
              FROM rights) ranked
        WHERE f.parcel_id = r.parcel_id AND ranked.id = r.id;

        ALTER TABLE rights
            ALTER COLUMN folio_id SET NOT NULL,
            ALTER COLUMN priority SET NOT NULL,
            ADD CONSTRAINT rights_priority_positive CHECK (priority > 0);
        CREATE UNIQUE INDEX rights_priority_per_folio ON rights (folio_id, priority);",
    )
    .unprepared()
    .await?;

    Ok(())
}
