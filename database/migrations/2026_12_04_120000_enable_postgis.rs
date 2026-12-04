use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // PostGIS lives in its own schema, off the search path, because `migrate:fresh` drops every view on the
    // search path and PostGIS owns two; spatial SQL therefore names its functions as `postgis.ST_*`...
    tx.query("CREATE SCHEMA IF NOT EXISTS postgis").statement().await?;
    tx.query("CREATE EXTENSION IF NOT EXISTS postgis SCHEMA postgis").statement().await?;

    Ok(())
}
