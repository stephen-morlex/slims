mod support;

use app::actions::decisions::{self, Decided};
use app::actions::zoning::{self, NewPlan, Proposal};
use app::actions::{downstream, parcels};
use app::support::actor::Actor;
use ladm_domain::{LandEvent, Zone, ZoningPlanAdoption};
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::time::civil::Date;
use support::{Hub, admin_unit, officer, parcel, square};

/// A square about 2 km on a side, `offset` squares east of a point near Juba.
fn block(offset: f64) -> String {
    let (x, y, side) = (31.57 + offset * 0.02, 4.84, 0.02);

    format!(
        "POLYGON(({x} {y},{x2} {y},{x2} {y2},{x} {y2},{x} {y}))",
        x2 = x + side,
        y2 = y + side
    )
}

fn zone(land_use: &str, label: &str, boundary_wkt: String) -> Zone {
    Zone {
        land_use: land_use.into(),
        label: label.into(),
        boundary_wkt,
    }
}

fn days_from_now(days: i64) -> Date {
    laravel::time::today().plus(days.days())
}

async fn state_approvers() -> laravel::Result<(app::models::User, app::models::User)> {
    admin_unit("ces", "state").await?;

    Ok((officer("SMA", Some("ces")).await?, officer("SMA", Some("ces")).await?))
}

async fn propose(proposer: &app::models::User, effective_from: Date, zones: &[Zone]) -> laravel::Result<Proposal> {
    zoning::propose(
        proposer,
        &Actor::system(),
        NewPlan {
            name: "Juba town plan",
            jurisdiction_path: "ces",
            effective_from,
            gazette_ref: "Gazette 4/2027",
            zones,
        },
    )
    .await
}

async fn adopt(effective_from: Date, zones: &[Zone]) -> laravel::Result<String> {
    let (proposer, approver) = state_approvers().await?;
    let Proposal::Proposed { plan_id, decision_id } = propose(&proposer, effective_from, zones).await? else {
        panic!("expected a proposal");
    };

    let decided = decisions::decide(&approver, &Actor::system(), &decision_id, true, "Matches the gazette").await?;
    assert_eq!(decided, Decided::Approved);

    Ok(plan_id)
}

fn land_uses(zoning: &[zoning::Zoning]) -> Vec<&str> {
    zoning.iter().map(|zone| zone.land_use.as_str()).collect()
}

#[laravel::test]
async fn a_parcel_takes_the_zoning_in_force_on_the_date_asked(_app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let first = days_from_now(1);
    let second = days_from_now(30);

    adopt(
        first,
        &[
            zone("residential", "Munuki", block(0.0)),
            zone("agricultural", "Rejaf farms", block(1.0)),
        ],
    )
    .await?;
    adopt(second, &[zone("commercial", "Juba market", block(0.0))]).await?;

    assert!(
        zoning::for_parcel(&land.parcel_id, laravel::time::today())
            .await?
            .is_empty()
    );
    assert_eq!(
        land_uses(&zoning::for_parcel(&land.parcel_id, first).await?),
        ["residential"]
    );
    assert_eq!(
        land_uses(&zoning::for_parcel(&land.parcel_id, days_from_now(29)).await?),
        ["residential"]
    );
    assert_eq!(
        land_uses(&zoning::for_parcel(&land.parcel_id, second).await?),
        ["commercial"]
    );

    Ok(())
}

#[laravel::test]
async fn a_plan_is_in_force_only_once_adopted_and_started(app: Application) -> laravel::Result<()> {
    let (proposer, approver) = state_approvers().await?;
    let Proposal::Proposed { plan_id, decision_id } = propose(
        &proposer,
        days_from_now(1),
        &[zone("residential", "Munuki", block(0.0))],
    )
    .await?
    else {
        panic!("expected a proposal");
    };

    let own = decisions::decide(&proposer, &Actor::system(), &decision_id, true, "Mine").await?;
    assert!(matches!(own, Decided::Refused(reason) if reason.contains("proposed")));

    decisions::decide(&approver, &Actor::system(), &decision_id, true, "Matches the gazette").await?;
    let plan = zoning::find(&plan_id).await?.unwrap();
    assert_eq!(
        (plan.status.as_str(), plan.in_force, plan.zone_count),
        ("adopted", false, 1)
    );

    app.travel(2.days());
    assert!(zoning::find(&plan_id).await?.unwrap().in_force);

    Ok(())
}

#[laravel::test]
async fn an_adopted_plan_is_pushed_down_to_the_counties(_app: Application) -> laravel::Result<()> {
    let plan_id = adopt(
        days_from_now(1),
        &[zone("pastoral", "Gemmaiza stock route", block(0.0))],
    )
    .await?;

    let types: Vec<String> = downstream::feed(0)
        .await?
        .envelopes
        .iter()
        .map(|envelope| {
            serde_json::to_value(&envelope.event).unwrap()["type"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();

    assert!(types.contains(&"zoning_plan_adopted".to_string()));
    assert!(types.contains(&"decision_recorded".to_string()));
    let plan = zoning::find(&plan_id).await?.unwrap();
    assert_eq!(plan.status, "adopted");

    Ok(())
}

#[laravel::test]
async fn a_plan_with_bad_zones_or_dates_is_refused(_app: Application) -> laravel::Result<()> {
    let (proposer, _) = state_approvers().await?;
    let refused = |proposal: Proposal, needle: &str| match proposal {
        Proposal::Refused(reason) => assert!(reason.contains(needle), "{reason}"),
        Proposal::Proposed { .. } => panic!("expected `{needle}` to refuse the plan"),
    };

    refused(
        propose(
            &proposer,
            days_from_now(-1),
            &[zone("residential", "Munuki", block(0.0))],
        )
        .await?,
        "past",
    );
    refused(propose(&proposer, days_from_now(1), &[]).await?, "at least one zone");
    refused(
        propose(
            &proposer,
            days_from_now(1),
            &[zone("residential", "Bowtie", "POLYGON((0 0,1 1,1 0,0 1,0 0))".into())],
        )
        .await?,
        "valid polygon",
    );
    refused(
        propose(
            &proposer,
            days_from_now(1),
            &[
                zone("residential", "Munuki", block(0.0)),
                zone("commercial", "Market", block(0.5)),
            ],
        )
        .await?,
        "overlap",
    );

    let clerk = officer("CLA", None).await?;
    refused(
        propose(&clerk, days_from_now(1), &[zone("residential", "Munuki", block(0.0))]).await?,
        "role",
    );

    Ok(())
}

#[laravel::test]
async fn two_plans_cannot_start_on_the_same_day(_app: Application) -> laravel::Result<()> {
    let (proposer, approver) = state_approvers().await?;
    let day = days_from_now(5);
    let mut decisions_open = Vec::new();
    for land_use in ["residential", "commercial"] {
        let Proposal::Proposed { decision_id, .. } =
            propose(&proposer, day, &[zone(land_use, "Munuki", block(0.0))]).await?
        else {
            panic!("expected a proposal");
        };
        decisions_open.push(decision_id);
    }

    decisions::decide(&approver, &Actor::system(), &decisions_open[0], true, "Gazetted").await?;
    let second = decisions::decide(&approver, &Actor::system(), &decisions_open[1], true, "Gazetted").await?;

    assert!(matches!(second, Decided::Refused(reason) if reason.contains("same day") || reason.contains("that day")));

    Ok(())
}

#[laravel::test]
async fn a_plan_is_proposed_adopted_and_checked_over_http(app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let (proposer, approver) = state_approvers().await?;
    let effective_from = days_from_now(1).to_string();

    app.get("/zoning-plans/new").acting_as(&proposer).await.assert_ok();
    app.get("/zoning-plans/new")
        .acting_as(&officer("CLA", None).await?)
        .await
        .assert_forbidden();
    app.post("/zoning-plans")
        .acting_as(&proposer)
        .json(json!({
            "name": "Juba town plan",
            "jurisdiction_path": "ces",
            "effective_from": effective_from,
            "gazette_ref": "Gazette 4/2027",
            "zones": [{ "land_use": "residential", "label": "Munuki", "boundary_wkt": block(0.0) }],
        }))
        .await
        .assert_redirect();

    let plan = zoning::all().await?.remove(0);
    app.get(format!("/zoning-plans/{}", plan.id))
        .acting_as(&approver)
        .await
        .assert_inertia()
        .component("Zoning/Show")
        .equals("plan.status", "proposed")
        .equals("zones.0.land_use", "residential")
        .equals("canDecide", true);
    app.post(format!("/decisions/{}/outcome", plan.decision_id.unwrap()))
        .acting_as(&approver)
        .json(json!({ "approve": true, "reasons": "Matches the gazette" }))
        .await
        .assert_redirect();

    app.get(format!("/zoning-plans?parcel={}&on={effective_from}", land.parcel_id))
        .acting_as(&officer("CLA", None).await?)
        .await
        .assert_inertia()
        .component("Zoning/Index")
        .equals("plans.0.status", "adopted")
        .equals("zoning.0.land_use", "residential")
        .equals("canPropose", false);
    app.assert_database_has(
        "audit_events",
        json!({ "entity_type": "zoning_plan", "action": "proposed" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_plan_with_an_unknown_land_use_is_invalid(app: Application) -> laravel::Result<()> {
    let (proposer, _) = state_approvers().await?;

    app.post("/zoning-plans")
        .acting_as(&proposer)
        .json(json!({
            "name": "Juba town plan",
            "jurisdiction_path": "ces",
            "effective_from": days_from_now(1).to_string(),
            "gazette_ref": "Gazette 4/2027",
            "zones": [{ "land_use": "casino", "label": "Munuki", "boundary_wkt": block(0.0) }],
        }))
        .await
        .assert_invalid(&["zones.0.land_use"]);

    Ok(())
}

#[laravel::test(app = support::county_app)]
async fn a_county_office_applies_the_state_plan_and_cannot_adopt_its_own(app: Application) -> laravel::Result<()> {
    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let mut hub = Hub::new();
    let feed = [hub.publish(LandEvent::ZoningPlanAdopted(ZoningPlanAdoption {
        plan_id: laravel::str::uuid().to_string(),
        name: "Juba town plan".into(),
        jurisdiction_path: "ces".into(),
        effective_from: "2026-01-01".into(),
        gazette_ref: "Gazette 4/2026".into(),
        zones: vec![zone("residential", "Munuki", block(0.0))],
    }))];
    let _http = client::fake().with("ces-hub.test/api/sync/downstream*", hub.feed(&feed));

    downstream::pull().await?.unwrap();

    assert_eq!(
        land_uses(&zoning::for_parcel(&land.parcel_id, laravel::time::today()).await?),
        ["residential"]
    );
    let (proposer, _) = state_approvers().await?;
    let refused = propose(
        &proposer,
        days_from_now(1),
        &[zone("residential", "Munuki", block(0.0))],
    )
    .await?;
    assert!(matches!(refused, Proposal::Refused(reason) if reason.contains("state hub")));
    app.assert_database_count("zoning_plans", 1).await;

    Ok(())
}

#[laravel::test]
async fn the_zoning_map_shows_only_the_plan_in_force_on_the_date(app: Application) -> laravel::Result<()> {
    use app::actions::maps::{self, Layer, Tile};

    let land = parcel(square(0.0));
    parcels::record(&land, None).await?;
    let first = days_from_now(1);
    let second = days_from_now(30);
    adopt(first, &[zone("residential", "Munuki", block(0.0))]).await?;
    adopt(second, &[zone("commercial", "Juba market", block(0.0))]).await?;
    let (z, n) = (14, 16384.0_f64);
    let lat = 4.8505_f64.to_radians();
    let x = ((31.5805 + 180.0) / 360.0 * n) as u32;
    let y = ((1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) / 2.0 * n) as u32;
    let tile = Tile::new(z, x, y).unwrap();
    let has = |bytes: &[u8], text: &str| bytes.windows(text.len()).any(|window| window == text.as_bytes());

    let today = maps::tile(Layer::Zoning, tile, Some(laravel::time::today())).await?;
    let in_first = maps::tile(Layer::Zoning, tile, Some(first)).await?;
    let in_second = maps::tile(Layer::Zoning, tile, Some(second)).await?;
    let every_plan = maps::tile(Layer::Zoning, tile, None).await?;

    assert!(today.is_empty());
    assert!(has(&in_first, "Munuki") && !has(&in_first, "Juba market"));
    assert!(has(&in_second, "Juba market") && !has(&in_second, "Munuki"));
    assert!(has(&every_plan, "Munuki") && has(&every_plan, "Juba market"));

    let surveyor = officer("SUR", None).await?;
    app.get(format!("/zoning-plans?parcel={}&on={first}", land.parcel_id))
        .acting_as(&surveyor)
        .await
        .assert_inertia()
        .component("Zoning/Index")
        .equals("parcelOnMap.id", land.parcel_id.as_str());
    app.get(format!("/map/tiles/zoning/{z}/{x}/{y}?on={first}"))
        .acting_as(&surveyor)
        .await
        .assert_ok();

    Ok(())
}
