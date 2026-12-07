use laravel::db::AnyTransaction;

/// Protected layers (B3.7, BR-CAD-05): stock routes, water points, grazing areas, forests and shrines.
/// `geometry` is the feature as surveyed (a line, a point or an area); `zone` is the area no parcel may take,
/// the geometry widened by `buffer_m`. A layer's `rule` says whether an overlapping parcel is refused (`block`)
/// or recorded but held for the Payam Land Council (`escalate`, s.66 to s.68).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE protected_layers (
            id bigserial PRIMARY KEY,
            code text NOT NULL UNIQUE,
            kind text NOT NULL
                CHECK (kind IN ('stock_route', 'water_point', 'grazing_area', 'forest', 'shrine')),
            name text NOT NULL,
            name_ar text,
            rule text NOT NULL CHECK (rule IN ('block', 'escalate')),
            buffer_m double precision NOT NULL DEFAULT 0 CHECK (buffer_m >= 0),
            geometry postgis.geometry(Geometry, 4326) NOT NULL CHECK (postgis.ST_IsValid(geometry)),
            zone postgis.geometry(MultiPolygon, 4326) NOT NULL
                CHECK (postgis.ST_IsValid(zone) AND NOT postgis.ST_IsEmpty(zone)),
            created_at timestamptz NOT NULL DEFAULT now()
        );
        CREATE INDEX protected_layers_zone_index ON protected_layers USING gist (zone);

        CREATE TABLE protected_layer_conflicts (
            id bigserial PRIMARY KEY,
            parcel_id uuid NOT NULL REFERENCES parcels (id),
            protected_layer_id bigint NOT NULL REFERENCES protected_layers (id),
            overlap_m2 double precision NOT NULL,
            escalated_to text NOT NULL DEFAULT 'PLC',
            status text NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'resolved')),
            created_at timestamptz NOT NULL DEFAULT now()
        );
        CREATE INDEX protected_layer_conflicts_parcel_id_index ON protected_layer_conflicts (parcel_id);
        CREATE UNIQUE INDEX protected_layer_conflicts_one_open
            ON protected_layer_conflicts (parcel_id, protected_layer_id) WHERE status = 'open';",
    )
    .unprepared()
    .await?;

    Ok(())
}
