//! A sample survey of Juba for the map viewer (B3.9): payam boundaries, about fifteen thousand parcels laid out
//! in blocks across the city, each with a named holder, and a town plan. Indicative only, not surveyed; parcel and
//! party IDs are derived from their place in the grid, so they stay the same each time the seeder runs.

use laravel::db::{self, seeder};

#[seeder(without_events)]
pub async fn juba() -> laravel::Result<()> {
    let imported = crate::actions::admin_units::import(include_str!("../fixtures/juba.geojson")).await?;
    assert!(
        imported.refused.is_empty(),
        "boundaries refused: {:?}",
        imported.refused
    );
    parcels().await?;
    holders().await?;
    town_plan().await?;

    Ok(())
}

/// Plots of 40 by 30 metres, four to a block, with 15 m streets. Blocks thin out away from the centre, and none
/// are laid on the airport, Jebel Kujur or across the White Nile.
async fn parcels() -> laravel::Result<()> {
    db::query!(
        "WITH grid AS (
             SELECT bx, by, px, py,
                    31.535 + bx * 0.000855 + px * 0.00036 AS x,
                    4.805 + by * 0.000677 + py * 0.000271 AS y,
                    abs(hashtext(bx || ':' || by)) % 100 AS chance
             FROM generate_series(0, 89) AS bx, generate_series(0, 132) AS by,
                  generate_series(0, 1) AS px, generate_series(0, 1) AS py
         ), placed AS (
             SELECT *, sqrt(power((x - 31.603) * 110.9, 2) + power((y - 4.848) * 110.6, 2)) AS km_from_centre
             FROM grid
         ), kept AS (
             SELECT * FROM placed
             WHERE chance < CASE WHEN km_from_centre < 2 THEN 90 WHEN km_from_centre < 4 THEN 60
                                 WHEN km_from_centre < 6 THEN 35 ELSE 15 END
               AND x < 31.611
               AND NOT (x BETWEEN 31.590 AND 31.610 AND y BETWEEN 4.855 AND 4.892)
               AND sqrt(power((x - 31.548) * 110.9, 2) + power((y - 4.835) * 110.6, 2)) > 1.2
         ), shaped AS (
             SELECT md5('juba-parcel:' || bx || ':' || by || ':' || px || ':' || py)::uuid AS id,
                    postgis.ST_MakeEnvelope(x, y, x + 0.00036, y + 0.000271, 4326) AS boundary,
                    CASE WHEN chance % 20 = 0 THEN 'public'
                         WHEN km_from_centre > 6 AND chance % 3 = 0 THEN 'community'
                         ELSE 'private' END AS land_class,
                    CASE WHEN km_from_centre < 2.5 THEN 'precise'
                         WHEN km_from_centre < 6 THEN 'handheld_gps' ELSE 'imagery' END AS survey_method
             FROM kept
         )
         INSERT INTO parcels (id, land_class, survey_method, county, payam, admin_unit_path, boundary, area_m2,
                              accuracy_m, status)
         SELECT shaped.id, shaped.land_class, shaped.survey_method, 'Juba', unit.name, unit.path, shaped.boundary,
                postgis.ST_Area(shaped.boundary::postgis.geography),
                CASE shaped.survey_method WHEN 'precise' THEN 0.1 WHEN 'handheld_gps' THEN 3 ELSE 5 END, 'recorded'
         FROM shaped
         JOIN admin_units AS unit ON unit.level = 'payam' AND unit.parent_path = 'ces.juba'
          AND postgis.ST_Contains(unit.boundary, postgis.ST_Centroid(shaped.boundary))
         ON CONFLICT (id) DO NOTHING;

         INSERT INTO parcel_versions (parcel_id, version, boundary, area_m2, survey_method, accuracy_m, reason)
         SELECT id, 1, boundary, area_m2, survey_method, accuracy_m, 'first registration (Juba sample survey)'
         FROM parcels
         WHERE admin_unit_path LIKE 'ces.juba.%'
           AND NOT EXISTS (SELECT 1 FROM parcel_versions WHERE parcel_versions.parcel_id = parcels.id);",
    )
    .unprepared()
    .await?;

    Ok(())
}

/// A holder for every parcel: a person for private plots, a family for community land, a government body for
/// public land.
async fn holders() -> laravel::Result<()> {
    db::query!(
        "INSERT INTO parties (id, party_type, name, office_id, created_at) VALUES
             (md5('juba-party:city-council')::uuid, 'government_body', 'Juba City Council', 'juba-county', now()),
             (md5('juba-party:physical-infrastructure')::uuid, 'government_body',
              'CES Ministry of Physical Infrastructure', 'juba-county', now()),
             (md5('juba-party:education')::uuid, 'government_body', 'CES Ministry of Education', 'juba-county', now()),
             (md5('juba-party:health')::uuid, 'government_body', 'CES Ministry of Health', 'juba-county', now())
         ON CONFLICT (id) DO NOTHING;

         WITH numbered AS (
             SELECT id, land_class, row_number() OVER (ORDER BY id) AS n
             FROM parcels WHERE admin_unit_path LIKE 'ces.juba.%' AND land_class <> 'public'
         ), names AS (
             SELECT ARRAY['Deng', 'Garang', 'Lado', 'Wani', 'Pitia', 'Kenyi', 'Lokuji', 'Modi', 'Tombe', 'Taban',
                          'Jok', 'Majok', 'Atem', 'Akol', 'Ladu', 'Malual', 'Gune', 'Lemi', 'Juma', 'Emmanuel',
                          'Joseph', 'Peter', 'Simon', 'James', 'Samuel', 'David', 'John', 'Paul'] AS men,
                    ARRAY['Nyandeng', 'Achol', 'Ayen', 'Nyibol', 'Abuk', 'Kiden', 'Poni', 'Yar', 'Awut', 'Akech',
                          'Keji', 'Jore', 'Sadia', 'Viola', 'Mary', 'Rebecca', 'Grace', 'Rose', 'Agnes', 'Esther',
                          'Elizabeth', 'Martha', 'Sarah', 'Hellen'] AS women,
                    ARRAY['Deng', 'Garang', 'Lado', 'Wani', 'Pitia', 'Kenyi', 'Lokuji', 'Modi', 'Tombe', 'Taban',
                          'Lomoro', 'Lodu', 'Jada', 'Swaka', 'Loboka', 'Mogga', 'Lako', 'Soro', 'Yugu', 'Duku',
                          'Mayen', 'Kuol', 'Bol', 'Akuei', 'Machar', 'Makuei', 'Chol', 'Ajak', 'Nyok', 'Ring',
                          'Dut', 'Thon', 'Kur', 'Mabior', 'Alier', 'Wol'] AS surnames
         )
         INSERT INTO parties (id, party_type, name, gender, office_id, created_at)
         SELECT md5('juba-party:' || numbered.id)::uuid,
                CASE WHEN land_class = 'community' THEN 'family' ELSE 'person' END,
                CASE WHEN land_class = 'community'
                     THEN surnames[1 + abs(hashtext(numbered.id || ':father')) % array_length(surnames, 1)] || ' family'
                     WHEN n % 2 = 0
                     THEN men[1 + abs(hashtext(numbered.id || ':first')) % array_length(men, 1)] || ' ' || surnames[1 + abs(hashtext(numbered.id || ':father')) % array_length(surnames, 1)]
                          || ' ' || surnames[1 + abs(hashtext(numbered.id || ':grandfather')) % array_length(surnames, 1)]
                     ELSE women[1 + abs(hashtext(numbered.id || ':first')) % array_length(women, 1)] || ' ' || surnames[1 + abs(hashtext(numbered.id || ':father')) % array_length(surnames, 1)]
                          || ' ' || surnames[1 + abs(hashtext(numbered.id || ':grandfather')) % array_length(surnames, 1)] END,
                CASE WHEN land_class = 'community' THEN NULL WHEN n % 2 = 0 THEN 'male' ELSE 'female' END,
                'juba-county', now()
         FROM numbered, names
         ON CONFLICT (id) DO NOTHING;

         INSERT INTO folios (number, parcel_id)
         SELECT 'F-' || upper(substr(replace(p.id::text, '-', ''), 1, 10)), p.id
         FROM parcels p
         WHERE p.admin_unit_path LIKE 'ces.juba.%'
           AND NOT EXISTS (SELECT 1 FROM folios f WHERE f.parcel_id = p.id AND f.status = 'open')
         ON CONFLICT DO NOTHING;

         INSERT INTO rights (id, parcel_id, party_ref, right_type, is_ownership_class, folio_id, priority)
         SELECT md5('juba-right:' || p.id)::uuid, p.id,
                CASE WHEN p.land_class <> 'public' THEN md5('juba-party:' || p.id)::uuid::text
                     ELSE md5('juba-party:' || (ARRAY['city-council', 'physical-infrastructure', 'education', 'health'])
                              [1 + abs(hashtext(p.id::text)) % 4])::uuid::text END,
                CASE p.land_class WHEN 'community' THEN 'customary_ownership' ELSE 'freehold' END,
                true, f.id, 1
         FROM parcels p
         JOIN folios f ON f.parcel_id = p.id AND f.status = 'open'
         WHERE p.admin_unit_path LIKE 'ces.juba.%'
         ON CONFLICT DO NOTHING;",
    )
    .unprepared()
    .await?;

    Ok(())
}

/// The State's plan for the city: the Konyo Konyo market and the ministries, an industrial strip by the airport,
/// Jebel Kujur kept open, farms towards Rejaf, and housing everywhere else.
async fn town_plan() -> laravel::Result<()> {
    db::query!(
        "INSERT INTO zoning_plans (id, name, jurisdiction_path, status, effective_from, gazette_ref, created_at)
         VALUES (md5('juba-plan:2025')::uuid, 'Juba town plan 2025', 'ces', 'adopted', '2025-07-01',
                 'CES/JUBA/2025/7', now())
         ON CONFLICT (id) DO NOTHING;

         WITH special (land_use, label, boundary) AS (VALUES
             ('commercial', 'Konyo Konyo market', postgis.ST_MakeEnvelope(31.598, 4.840, 31.612, 4.855, 4326)),
             ('public_facilities', 'Ministries', postgis.ST_MakeEnvelope(31.585, 4.855, 31.590, 4.866, 4326)),
             ('industrial', 'Airport industrial area', postgis.ST_MakeEnvelope(31.575, 4.880, 31.590, 4.895, 4326)),
             ('open_space', 'Jebel Kujur', postgis.ST_Buffer(postgis.ST_SetSRID(postgis.ST_MakePoint(31.548, 4.835), 4326)::postgis.geography,
                                                              1200)::postgis.geometry),
             ('agricultural', 'Rejaf farms', postgis.ST_MakeEnvelope(31.535, 4.780, 31.611, 4.805, 4326))
         ), zones_all AS (
             SELECT land_use, label, postgis.ST_SetSRID(boundary, 4326) AS boundary FROM special
             UNION ALL
             SELECT 'residential', 'Juba residential',
                    postgis.ST_Difference(postgis.ST_MakeEnvelope(31.535, 4.805, 31.611, 4.895, 4326),
                                          postgis.ST_Union(postgis.ST_SetSRID(boundary, 4326)))
             FROM special
         )
         INSERT INTO zones (plan_id, land_use, label, boundary, area_m2)
         SELECT md5('juba-plan:2025')::uuid, land_use, label, postgis.ST_Multi(boundary),
                postgis.ST_Area(boundary::postgis.geography)
         FROM zones_all
         WHERE NOT EXISTS (SELECT 1 FROM zones WHERE plan_id = md5('juba-plan:2025')::uuid);",
    )
    .unprepared()
    .await?;

    Ok(())
}
