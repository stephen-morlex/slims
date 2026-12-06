use laravel::console::{Console, command};

use crate::actions::protected_layers;

/// Add or update protected layers (stock routes, water points, grazing areas, forests, shrines) from GeoJSON (B3.7).
#[command("protected-layers:import")]
async fn import(
    /// The GeoJSON file; each feature carries code, kind, name_en, name_ar, and optionally rule and buffer_m.
    path: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let geojson = tokio::fs::read_to_string(&path).await?;
    let imported = protected_layers::import(&geojson).await?;

    console.success(format!("{} layer(s) saved.", imported.saved));
    for (code, reason) in &imported.refused {
        console.warn(format!("`{code}` was not saved: {reason}."));
    }

    Ok(())
}
