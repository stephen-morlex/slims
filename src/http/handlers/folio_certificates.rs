use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::certificates::{self, Issued};
use crate::actions::{access, folios};
use crate::http::handlers::certificate_verifications;
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authenticated)]
pub struct NewCertificate {
    /// Why a duplicate is printed, such as a lost or damaged original.
    #[validate(max_length(500))]
    pub reason: Option<String>,
}

/// A registrar prints the folio's certificate of title or customary ownership (US-REG-02).
pub async fn store(
    user: Authenticated<User>,
    Params(folio_id): Params<String>,
    input: ValidRequest<NewCertificate>,
) -> laravel::Result<Redirect> {
    if !access::registers(&user).await? {
        return Err(laravel::abort(403));
    }
    let Some(folio) = folios::find(&folio_id).await? else {
        return Err(laravel::abort(404));
    };
    let actor = Actor::user(&user, Some(input.request().ip().to_string()));
    let verification_url = |token: &str| route!(certificate_verifications::show, token);

    match certificates::issue(&actor, &folio, input.reason.as_deref(), verification_url).await? {
        Issued::Issued(certificate) => Ok(Redirect::to(format!("/certificates/{}", certificate.id))),
        Issued::Refused(reason) => invalid!(reason => reason),
    }
}
