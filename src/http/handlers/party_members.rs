use ladm_domain::{MemberRole, Membership};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::access;
use crate::actions::parties::{self, Recorded};
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authenticated)]
pub struct NewMember {
    /// The member's party ID, national ID or registration number.
    #[validate(required, max_length(100))]
    pub member: String,
    #[validate(required, one_of("trustee", "member", "heir"))]
    pub role: String,
    #[validate(min_value(0), max_value(1))]
    pub share: Option<f64>,
}

/// Names a trustee, member or heir of a community, clan, family or association (BR-PAR-03).
pub async fn store(
    user: Authenticated<User>,
    Params(party_id): Params<String>,
    input: ValidRequest<NewMember>,
) -> laravel::Result<Redirect> {
    if !access::handles_evidence(&user).await? {
        return Err(laravel::abort(403));
    }
    let Some(group) = parties::find(&party_id).await? else {
        return Err(laravel::abort(404));
    };
    let Some(member_party_id) = parties::resolve(&input.member).await? else {
        invalid!(member => "No party has this ID or registration number.");
    };
    let actor = Actor::user(&user, Some(input.request().ip().to_string()));

    let membership = Membership {
        group_party_id: group.party.id,
        member_party_id,
        role: MemberRole::parse(&input.role).expect("validated role"),
        share: input.share,
    };

    match parties::add_member(&actor, membership).await? {
        Recorded::Recorded(_) => Ok(Redirect::back()),
        Recorded::Refused(reason) => invalid!(member => reason),
    }
}
