use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE zoning_plans (
            id uuid PRIMARY KEY,
            name text NOT NULL,
            jurisdiction_path text NOT NULL,
            status text NOT NULL CHECK (status IN ('proposed', 'adopted', 'rejected')),
            effective_from date NOT NULL,
            gazette_ref text NOT NULL,
            decision_id uuid REFERENCES decisions (id),
            received_from_upstream boolean NOT NULL DEFAULT false,
            created_at timestamptz NOT NULL
        );
        CREATE UNIQUE INDEX zoning_plans_one_adopted_per_day
            ON zoning_plans (jurisdiction_path, effective_from) WHERE status = 'adopted';

        CREATE TABLE zones (
            id bigserial PRIMARY KEY,
            plan_id uuid NOT NULL REFERENCES zoning_plans (id),
            land_use text NOT NULL,
            label text NOT NULL,
            boundary postgis.geometry(MultiPolygon, 4326) NOT NULL CHECK (postgis.ST_IsValid(boundary)),
            area_m2 double precision NOT NULL
        );
        CREATE INDEX zones_plan_id_index ON zones (plan_id);
        CREATE INDEX zones_boundary_index ON zones USING gist (boundary);",
    )
    .unprepared()
    .await?;

    Ok(())
}
