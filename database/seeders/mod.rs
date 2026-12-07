mod juba;

pub use juba::juba;
use laravel::db::{self, seeder};
use laravel::model::create;

use crate::models::User;

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    admin_units().await?;
    crate::actions::admin_units::import(include_str!("../fixtures/terekeka.geojson")).await?;
    juba().await?;

    let admin = create!(User::factory() {
        name: "Test Administrator",
        email: "test@example.com",
        phone: "+211920000001",
    })
    .await?;

    let (admin_id, now) = (admin.id as i64, laravel::now().timestamp());
    db::query!(
        "INSERT INTO role_assignments (user_id, role_code, granted_by, granted_at)
         VALUES ({admin_id}, 'ADM', {admin_id}, {now})"
    )
    .insert()
    .await?;

    Ok(())
}

/// A sample of the pilot's administrative units; the full gazetteer comes from the LADM country profile (B0.3).
async fn admin_units() -> laravel::Result<()> {
    db::query!(
        "INSERT INTO admin_units (path, level, name, parent_path) VALUES
            ('ces', 'state', 'Central Equatoria', NULL),
            ('ces.juba', 'county', 'Juba', 'ces'),
            ('ces.juba.kator', 'payam', 'Kator', 'ces.juba'),
            ('ces.terekeka', 'county', 'Terekeka', 'ces'),
            ('ces.terekeka.gemmaiza', 'payam', 'Gemmaiza', 'ces.terekeka')
         ON CONFLICT (path) DO NOTHING"
    )
    .insert()
    .await?;

    Ok(())
}
