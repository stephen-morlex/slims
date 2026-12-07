use serde::{Deserialize, Serialize};

/// The land uses a zone may allow (s.43): one per zone, so a place has one zoning on a given date.
pub const LAND_USES: [&str; 10] = [
    "residential",
    "commercial",
    "industrial",
    "mixed_use",
    "agricultural",
    "pastoral",
    "forest",
    "conservation",
    "public_facilities",
    "open_space",
];

/// A land-use plan the State adopted, pushed down so county offices check applications against it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoningPlanAdoption {
    pub plan_id: String,
    pub name: String,
    pub jurisdiction_path: String,
    /// The first day the plan is in force, as `YYYY-MM-DD`.
    pub effective_from: String,
    pub gazette_ref: String,
    pub zones: Vec<Zone>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub land_use: String,
    pub label: String,
    pub boundary_wkt: String,
}
