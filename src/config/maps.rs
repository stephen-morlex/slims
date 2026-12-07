use laravel::config::Section;
use serde::Serialize;

/// The map viewer's satellite background (B3.9). It defaults to Esri World Imagery with Esri's place and road
/// labels for the hybrid view; a county can point it at its own imagery server, or set the URL to empty so the
/// map shows only the register's layers and needs no outside connection.
#[derive(Debug, Clone, Section)]
pub struct Maps {
    /// A raster tile template with `{z}`, `{x}` and `{y}`.
    #[env(
        "MAP_SATELLITE_URL",
        default = "https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{z}/{y}/{x}"
    )]
    pub satellite_url: String,
    /// Transparent label tiles drawn over the imagery in the hybrid view, separated by spaces.
    #[env(
        "MAP_LABELS_URLS",
        default = "https://server.arcgisonline.com/ArcGIS/rest/services/Reference/World_Boundaries_and_Places/MapServer/tile/{z}/{y}/{x} https://server.arcgisonline.com/ArcGIS/rest/services/Reference/World_Transportation/MapServer/tile/{z}/{y}/{x}"
    )]
    pub labels_urls: String,
    #[env(
        "MAP_SATELLITE_ATTRIBUTION",
        default = "Imagery © Esri, Maxar, Earthstar Geographics and the GIS User Community"
    )]
    pub attribution: String,
}

/// The background tiles the map pages offer, or `None` when no satellite source is set.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Imagery {
    pub satellite: String,
    pub labels: Vec<String>,
    pub attribution: String,
}

pub fn imagery() -> Option<Imagery> {
    let maps = laravel::config().section::<Maps>().clone();
    if maps.satellite_url.trim().is_empty() {
        return None;
    }

    Some(Imagery {
        satellite: maps.satellite_url.trim().to_string(),
        labels: maps.labels_urls.split_whitespace().map(str::to_string).collect(),
        attribution: maps.attribution,
    })
}
