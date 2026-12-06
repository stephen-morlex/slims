mod support;

use app::config::sync::{Authority, Tier, sync};
use laravel::testing::prelude::*;
use support::{Relay, officer, signed};

fn national_app() -> Application {
    app::testing::configure()
        .with_envs([("SYNC_TIER", "national")])
        .create()
}

fn unknown_tier_app() -> Application {
    app::testing::configure()
        .with_envs([("SYNC_TIER", "province")])
        .create()
}

fn lonely_county_app() -> Application {
    app::testing::configure().with_envs([("SYNC_TIER", "county")]).create()
}

#[test]
fn tiers_parse_from_their_names() {
    assert_eq!(Tier::parse("county"), Some(Tier::County));
    assert_eq!(Tier::parse(" State "), Some(Tier::State));
    assert_eq!(Tier::parse("NATIONAL"), Some(Tier::National));
    assert_eq!(Tier::parse("payam"), None);
}

#[laravel::test]
async fn the_state_hub_issues_locks_and_serves_relays(app: Application) -> laravel::Result<()> {
    assert_eq!(
        sync().authority(),
        Authority {
            issues_locks: true,
            publishes_rule_sets: true,
            serves_relays: true,
            serves_field_devices: false,
        }
    );
    assert!(sync().problems().is_empty());
    app.command("sync:check").await.assert_successful();

    Ok(())
}

#[laravel::test(app = support::county_app)]
async fn a_county_relay_serves_tablets_and_defers_to_its_hub(app: Application) -> laravel::Result<()> {
    assert_eq!(
        sync().authority(),
        Authority {
            issues_locks: false,
            publishes_rule_sets: false,
            serves_relays: false,
            serves_field_devices: true,
        }
    );
    app.command("sync:check").await.assert_successful();

    let juba = Relay::enrolled("juba-relay", "juba-county").await?;
    signed(&app, &juba, "GET", "/api/sync/log?after=0", None)
        .await
        .assert_status(421);

    Ok(())
}

#[laravel::test(app = national_app)]
async fn the_national_tier_publishes_rules_but_issues_no_locks(app: Application) -> laravel::Result<()> {
    let authority = sync().authority();
    assert!(!authority.issues_locks);
    assert!(authority.publishes_rule_sets);
    assert!(authority.serves_relays);
    app.command("sync:check").await.assert_successful();

    Ok(())
}

#[laravel::test(app = lonely_county_app)]
async fn a_county_relay_without_a_hub_is_reported(app: Application) -> laravel::Result<()> {
    assert_eq!(sync().problems().len(), 1);
    assert!(sync().problems()[0].contains("needs its state hub"));
    app.command("sync:check").await.assert_failed();

    Ok(())
}

#[laravel::test(app = unknown_tier_app)]
async fn an_unknown_tier_is_reported_and_shown(app: Application) -> laravel::Result<()> {
    assert_eq!(sync().tier(), None);
    app.command("sync:check").await.assert_failed();

    let admin = officer("ADM", None).await?;
    app.get("/dashboard")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("tier.label", "Unknown tier")
        .equals("tier.authority.issuesLocks", false);

    Ok(())
}

#[laravel::test]
async fn every_page_shows_the_tier(app: Application) -> laravel::Result<()> {
    let clerk = officer("PLC", None).await?;

    app.get("/dashboard")
        .acting_as(&clerk)
        .await
        .assert_inertia()
        .equals("tier.tier", "state")
        .equals("tier.label", "State hub")
        .equals("tier.office", "test-county");

    Ok(())
}
