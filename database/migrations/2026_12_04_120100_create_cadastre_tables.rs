use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE parcels (
            id uuid PRIMARY KEY,
            land_class text NOT NULL CHECK (land_class IN ('public', 'community', 'private')),
            survey_method text NOT NULL,
            county text NOT NULL,
            payam text NOT NULL,
            boundary postgis.geometry(Polygon, 4326) NOT NULL CHECK (postgis.ST_IsValid(boundary)),
            area_m2 double precision NOT NULL,
            status text NOT NULL DEFAULT 'recorded' CHECK (status IN ('recorded', 'in_conflict')),
            origin_device_id text,
            created_at timestamptz NOT NULL DEFAULT now(),
            updated_at timestamptz NOT NULL DEFAULT now()
        );
        CREATE INDEX parcels_boundary_index ON parcels USING gist (boundary);

        CREATE TABLE spatial_conflicts (
            id bigserial PRIMARY KEY,
            parcel_id uuid NOT NULL REFERENCES parcels (id),
            overlapping_parcel_id uuid NOT NULL REFERENCES parcels (id),
            overlap_m2 double precision NOT NULL,
            status text NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'resolved')),
            created_at timestamptz NOT NULL DEFAULT now()
        );
        CREATE INDEX spatial_conflicts_parcel_id_index ON spatial_conflicts (parcel_id);

        CREATE TABLE rights (
            id uuid PRIMARY KEY,
            parcel_id uuid NOT NULL REFERENCES parcels (id),
            party_ref text NOT NULL,
            right_type text NOT NULL,
            is_ownership_class boolean NOT NULL,
            status text NOT NULL DEFAULT 'live' CHECK (status IN ('live', 'ended')),
            created_at timestamptz NOT NULL DEFAULT now()
        );
        CREATE UNIQUE INDEX rights_one_live_owner_per_parcel
            ON rights (parcel_id) WHERE is_ownership_class AND status = 'live';",
    )
    .unprepared()
    .await?;

    Ok(())
}
