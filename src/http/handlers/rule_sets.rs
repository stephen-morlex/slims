use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::rule_sets::{self, Proposal};
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authenticated)]
pub struct NewRuleSet {
    #[validate(required)]
    pub effective_from: Timestamp,
    #[validate(required, max_length(200))]
    pub gazette_ref: String,
    #[validate(required)]
    pub values: BTreeMap<String, f64>,
}

pub async fn index(_user: Authenticated<User>) -> laravel::Result<Page> {
    let current = rule_sets::current().await?;
    let rule_sets = rule_sets::all().await?;
    let parameters: Vec<&str> = land_rules::PARAMETERS.iter().map(|parameter| parameter.key).collect();

    Ok(inertia::render(
        "RuleSets/Index",
        props! {
            "current" => current,
            "ruleSets" => rule_sets,
            "parameters" => parameters,
        },
    ))
}

/// A Commission officer proposes a new version; a second officer must approve it (US-LC-02).
pub async fn store(user: Authenticated<User>, input: ValidRequest<NewRuleSet>) -> laravel::Result<Redirect> {
    let actor = Actor::user(&user, Some(input.request().ip().to_string()));

    match rule_sets::propose(&user, &actor, input.effective_from, &input.gazette_ref, &input.values).await? {
        Proposal::Proposed { .. } => Ok(redirect!(index)),
        Proposal::Refused(reason) => invalid!(effective_from => reason),
    }
}
