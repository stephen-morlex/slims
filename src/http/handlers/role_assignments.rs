use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::access::{self, Assigned};
use crate::models::{User, UserPolicy};
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authorize(UserPolicy::manage_roles))]
pub struct NewRoleAssignment {
    #[validate(required, max_length(10))]
    pub role_code: String,
    #[validate(max_length(200))]
    pub jurisdiction_path: Option<String>,
}

pub async fn store(
    admin: Authenticated<User>,
    Params(user_id): Params<u64>,
    input: ValidRequest<NewRoleAssignment>,
) -> laravel::Result<Redirect> {
    User::find_or_fail(user_id).await?;
    let actor = Actor::user(&admin, Some(input.request().ip().to_string()));
    let jurisdiction = input.jurisdiction_path.as_deref().filter(|path| !path.is_empty());

    match access::assign(&admin, &actor, user_id, &input.role_code, jurisdiction).await? {
        Assigned::Assigned(_) => Ok(Redirect::back()),
        Assigned::Refused(reason) => invalid!(role_code => reason),
    }
}

pub async fn destroy(
    admin: Authenticated<User>,
    Params(assignment_id): Params<i64>,
    request: Request,
) -> laravel::Result<Redirect> {
    admin.authorize(UserPolicy::manage_roles, ()).await?;
    let actor = Actor::user(&admin, Some(request.ip().to_string()));

    if !access::revoke(&admin, &actor, assignment_id).await? {
        return Err(laravel::abort(404));
    }

    Ok(Redirect::back())
}
