use laravel::console::{Console, command};

use crate::actions::admin_units;

/// Add or update administrative units and their boundaries from a GeoJSON FeatureCollection (B3.4).
#[command("admin-units:import")]
async fn import(
    /// The GeoJSON file; each feature carries code, level, name_en, name_ar and parent.
    path: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let geojson = tokio::fs::read_to_string(&path).await?;
    let imported = admin_units::import(&geojson).await?;

    console.success(format!("{} unit(s) saved.", imported.saved));
    for (code, reason) in &imported.refused {
        console.warn(format!("`{code}` was not saved: {reason}."));
    }

    Ok(())
}
