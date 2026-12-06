use laravel::db::AnyTransaction;

/// Parcel versions (B3.3, BR-CAD-07): every geometry a parcel has had, with its survey method,
/// accuracy and the reason it changed. `parcels` keeps the current version; versions never change.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "ALTER TABLE parcels
            ADD COLUMN version integer NOT NULL DEFAULT 1,
            ADD COLUMN accuracy_m double precision CHECK (accuracy_m IS NULL OR accuracy_m >= 0);

        CREATE TABLE parcel_versions (
            parcel_id uuid NOT NULL REFERENCES parcels (id),
            version integer NOT NULL CHECK (version >= 1),
            boundary postgis.geometry(Polygon, 4326) NOT NULL CHECK (postgis.ST_IsValid(boundary)),
            area_m2 double precision NOT NULL,
            survey_method text NOT NULL,
            accuracy_m double precision,
            reason text NOT NULL,
            survey_id uuid UNIQUE,
            surveyor_ref text,
            origin_device_id text,
            created_at timestamptz NOT NULL DEFAULT now(),
            PRIMARY KEY (parcel_id, version)
        );

        INSERT INTO parcel_versions (parcel_id, version, boundary, area_m2, survey_method, reason, origin_device_id, created_at)
        SELECT id, 1, boundary, area_m2, survey_method, 'first registration', origin_device_id, created_at FROM parcels;

        CREATE TRIGGER parcel_versions_no_update_or_delete BEFORE UPDATE OR DELETE ON parcel_versions
            FOR EACH ROW EXECUTE FUNCTION evidence_is_append_only();",
    )
    .unprepared()
    .await?;

    Ok(())
}
