mod support;

use app::actions::{parcel_locks, parcels};
use app::support::actor::Actor;
use laravel::testing::prelude::*;
use support::{officer, parcel, square};

#[laravel::test]
async fn an_officer_requests_and_releases_a_lock(app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let officer = officer("CLA", None).await?;

    app.post("/parcel-locks")
        .acting_as(&officer)
        .form([("parcel_id", land.parcel_id.as_str()), ("case_ref", "ALLOC-3")])
        .await
        .assert_redirect();
    assert!(parcel_locks::is_held_by(&land.parcel_id, "test-county").await?);

    app.get("/parcel-locks")
        .acting_as(&officer)
        .await
        .assert_inertia()
        .component("Locks/Index")
        .equals("issuesLocks", true)
        .equals("locks.0.case_ref", "ALLOC-3")
        .equals("locks.0.minutes_left", 59);
    let lock_id = parcel_locks::held_by("test-county").await?[0].id.clone();

    app.delete(format!("/parcel-locks/{lock_id}"))
        .acting_as(&officer)
        .await
        .assert_redirect();
    assert!(!parcel_locks::is_held_by(&land.parcel_id, "test-county").await?);

    Ok(())
}

#[laravel::test]
async fn a_lock_close_to_expiry_shows_as_expiring(app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let officer = officer("REG", None).await?;
    parcel_locks::acquire(&Actor::system(), &land.parcel_id, "test-county", "REG-1").await?;

    app.travel(52.minutes());

    app.get("/parcel-locks")
        .acting_as(&officer)
        .await
        .assert_inertia()
        .equals("warningMinutes", 10)
        .equals("locks.0.minutes_left", 7);

    Ok(())
}

#[laravel::test]
async fn a_parcel_held_by_another_office_is_explained(app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let officer = officer("CLA", None).await?;
    parcel_locks::acquire(&Actor::system(), &land.parcel_id, "juba-county", "REG-9").await?;

    app.post("/parcel-locks")
        .acting_as(&officer)
        .form([("parcel_id", land.parcel_id.as_str()), ("case_ref", "ALLOC-3")])
        .await
        .assert_invalid(&["parcel_id"]);

    Ok(())
}

#[laravel::test]
async fn only_deciding_officers_request_locks(app: Application) -> laravel::Result<()> {
    let surveyor = officer("SUR", None).await?;

    app.get("/parcel-locks").acting_as(&surveyor).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn an_officer_cannot_release_another_offices_lock(app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let officer = officer("CLA", None).await?;
    let parcel_locks::Acquired::Granted(lock) =
        parcel_locks::acquire(&Actor::system(), &land.parcel_id, "juba-county", "REG-9").await?
    else {
        panic!("no lock");
    };

    app.delete(format!("/parcel-locks/{}", lock.id))
        .acting_as(&officer)
        .await
        .assert_not_found();
    assert!(parcel_locks::is_held_by(&land.parcel_id, "juba-county").await?);

    Ok(())
}
