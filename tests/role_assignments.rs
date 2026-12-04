mod support;

use app::models::User;
use laravel::testing::prelude::*;
use support::{admin_unit, officer};

#[laravel::test]
async fn an_admin_assigns_a_county_role(app: Application) -> laravel::Result<()> {
    admin_unit("ces", "state").await?;
    admin_unit("ces.juba", "county").await?;
    let admin = officer("ADM", None).await?;
    let clerk = User::factory().create().await?;

    app.post(format!("/users/{}/role-assignments", clerk.id))
        .acting_as(&admin)
        .form([("role_code", "CLA"), ("jurisdiction_path", "ces.juba")])
        .await
        .assert_redirect();

    app.assert_database_has(
        "role_assignments",
        json!({ "user_id": clerk.id, "role_code": "CLA", "jurisdiction_path": "ces.juba" }),
    )
    .await;
    app.assert_database_has(
        "audit_events",
        json!({ "entity_type": "user", "entity_id": clerk.id.to_string(), "action": "role_assigned" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_county_role_needs_a_county(app: Application) -> laravel::Result<()> {
    admin_unit("ces", "state").await?;
    let admin = officer("ADM", None).await?;
    let clerk = User::factory().create().await?;

    app.post(format!("/users/{}/role-assignments", clerk.id))
        .acting_as(&admin)
        .form([("role_code", "CLA"), ("jurisdiction_path", "ces")])
        .await
        .assert_invalid(&["role_code"]);

    Ok(())
}

#[laravel::test]
async fn an_admin_cannot_take_a_business_role(app: Application) -> laravel::Result<()> {
    admin_unit("ces", "state").await?;
    let admin = officer("ADM", None).await?;

    app.post(format!("/users/{}/role-assignments", admin.id))
        .acting_as(&admin)
        .form([("role_code", "REG"), ("jurisdiction_path", "ces")])
        .await
        .assert_invalid(&["role_code"]);

    app.assert_database_missing("role_assignments", json!({ "user_id": admin.id, "role_code": "REG" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn only_admins_assign_roles(app: Application) -> laravel::Result<()> {
    let auditor = officer("AUD", None).await?;
    let clerk = User::factory().create().await?;

    app.post(format!("/users/{}/role-assignments", clerk.id))
        .acting_as(&auditor)
        .form([("role_code", "AUD")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn admins_see_accounts_with_their_idle_time(app: Application) -> laravel::Result<()> {
    let admin = officer("ADM", None).await?;

    app.get("/users")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Users")
        .has("users");

    Ok(())
}

#[laravel::test]
async fn a_revoked_role_no_longer_applies(app: Application) -> laravel::Result<()> {
    let admin = officer("ADM", None).await?;
    let auditor = officer("AUD", None).await?;
    let assignment = app::actions::access::assignments(auditor.id).await?.remove(0);

    app.delete(format!("/role-assignments/{}", assignment.id))
        .acting_as(&admin)
        .await
        .assert_redirect();

    assert!(!app::actions::access::is_auditor(&auditor).await?);

    Ok(())
}
