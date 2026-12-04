use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{parcel_locks, sync_bundles, sync_feeds};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.post("/sync/bundles", sync_bundles::store);
    route.get("/sync/downstream", sync_feeds::downstream);
    route.get("/sync/log", sync_feeds::log);
    route.post("/parcel-locks", parcel_locks::api_store);
    route.delete("/parcel-locks/{lock}", parcel_locks::api_destroy);

    route.fallback(async || laravel::abort(404));
}
