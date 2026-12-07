use laravel::db::AnyTransaction;

/// Administrative unit boundaries (B3.4): each unit's Arabic name and outline, so a parcel's state, county,
/// payam and boma come from where it lies. `path` is the unit's code (`ces.terekeka.gemmaiza`) and `name`
/// its English name. A unit's parent must sit exactly one level above it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "ALTER TABLE admin_units
            ADD COLUMN name_ar text,
            ADD COLUMN boundary postgis.geometry(MultiPolygon, 4326)
                CHECK (boundary IS NULL OR postgis.ST_IsValid(boundary)),
            ADD COLUMN created_at timestamptz NOT NULL DEFAULT now();
        CREATE INDEX admin_units_boundary_index ON admin_units USING gist (boundary);

        CREATE FUNCTION admin_unit_rank(level text) RETURNS integer LANGUAGE sql IMMUTABLE AS $$
            SELECT CASE level WHEN 'state' THEN 1 WHEN 'county' THEN 2 WHEN 'payam' THEN 3 WHEN 'boma' THEN 4 END
        $$;

        CREATE FUNCTION admin_unit_parent_is_one_level_up() RETURNS trigger LANGUAGE plpgsql AS $$
        DECLARE
            parent_level text;
        BEGIN
            IF NEW.parent_path IS NULL THEN
                IF NEW.level <> 'state' THEN
                    RAISE EXCEPTION 'a % needs a parent unit', NEW.level;
                END IF;
                RETURN NEW;
            END IF;
            SELECT level INTO parent_level FROM admin_units WHERE path = NEW.parent_path;
            IF parent_level IS NOT NULL AND admin_unit_rank(parent_level) <> admin_unit_rank(NEW.level) - 1 THEN
                RAISE EXCEPTION 'a % cannot sit inside a %', NEW.level, parent_level;
            END IF;
            RETURN NEW;
        END
        $$;

        CREATE TRIGGER admin_units_parent_level BEFORE INSERT OR UPDATE ON admin_units
            FOR EACH ROW EXECUTE FUNCTION admin_unit_parent_is_one_level_up();

        ALTER TABLE parcels
            ADD COLUMN boma text,
            ADD COLUMN admin_unit_path text REFERENCES admin_units (path);",
    )
    .unprepared()
    .await?;

    Ok(())
}
