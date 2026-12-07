use laravel::config::Section;

/// The map viewer's optional base map (B3.9): a raster tile URL such as a county's own imagery server.
/// Without one the map shows only the register's layers, so a relay needs no outside connection.
#[derive(Debug, Clone, Section)]
pub struct Maps {
    /// A `{z}/{x}/{y}` raster tile template.
    #[env("MAP_BASEMAP_URL")]
    pub basemap_url: Option<String>,
    #[env("MAP_BASEMAP_ATTRIBUTION")]
    pub basemap_attribution: Option<String>,
}

pub fn maps() -> Maps {
    laravel::config().section::<Maps>().clone()
}
