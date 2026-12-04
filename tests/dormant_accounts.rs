use app::actions::accounts;
use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn accounts_idle_for_60_days_are_disabled(app: Application) -> laravel::Result<()> {
    let idle = User::factory().create().await?;
    app.travel(59.days());
    let active = User::factory().create().await?;
    app.travel(2.days());

    assert_eq!(accounts::disable_dormant().await?, 1);

    let idle = User::find_or_fail(idle.id).await?;
    let active = User::find_or_fail(active.id).await?;
    assert!(idle.is_disabled());
    assert_eq!(idle.disabled_reason.as_deref(), Some("dormant"));
    assert!(!active.is_disabled());
    app.assert_database_has(
        "audit_events",
        json!({ "entity_id": idle.id.to_string(), "action": "disabled" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn activity_keeps_an_account_alive(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.travel(50.days());
    app.get("/dashboard").acting_as(&user).await.assert_ok();
    app.travel(20.days());

    assert_eq!(accounts::disable_dormant().await?, 0);

    Ok(())
}
