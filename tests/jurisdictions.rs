mod support;

use app::actions::access;
use laravel::testing::prelude::*;
use support::{admin_unit, officer};

#[laravel::test]
async fn an_officer_acts_only_within_their_jurisdiction(_app: Application) -> laravel::Result<()> {
    admin_unit("ces", "state").await?;
    admin_unit("ces.juba", "county").await?;
    admin_unit("ces.juba.kator", "payam").await?;
    admin_unit("ces.terekeka", "county").await?;
    let clerk = officer("CLA", Some("ces.juba")).await?;

    assert!(access::holds(clerk.id, &["CLA"], Some("ces.juba.kator")).await?);
    assert!(!access::holds(clerk.id, &["CLA"], Some("ces.terekeka")).await?);
    assert!(!access::holds(clerk.id, &["REG"], Some("ces.juba")).await?);

    Ok(())
}
