use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use ladm_domain::Terms;

use crate::actions::folios::{self, Kind, Registered};
use crate::actions::{access, parcels, parties};
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authenticated)]
pub struct NewEntry {
    #[validate(
        required,
        one_of(
            "customary_ownership",
            "freehold",
            "lease",
            "sublease",
            "usufruct",
            "easement",
            "mortgage",
            "caveat",
            "court_order"
        )
    )]
    pub right_type: String,
    /// The holder's party ID, national ID or registration number.
    #[validate(required, max_length(100))]
    pub party: String,
    /// `YYYY-MM-DD`; checked against the term rules in `land-rules`.
    #[validate(max_length(10))]
    pub starts_on: Option<String>,
    #[validate(max_length(10))]
    pub ends_on: Option<String>,
    #[validate(max_length(20))]
    pub annual_rent: Option<String>,
    /// The head lease or usufruct of a sublease, or the right a mortgage encumbers.
    #[validate(max_length(36))]
    pub parent_right_id: Option<String>,
    #[validate(max_length(1000))]
    pub reason: Option<String>,
}

impl NewEntry {
    fn terms(&self) -> Result<Terms, &'static str> {
        let filled = |value: &Option<String>| {
            value
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(String::from)
        };
        let annual_rent = match filled(&self.annual_rent) {
            Some(rent) => Some(rent.parse::<f64>().map_err(|_| "The rent must be a number.")?),
            None => None,
        };

        Ok(Terms {
            starts_on: filled(&self.starts_on),
            ends_on: filled(&self.ends_on),
            annual_rent,
            parent_rrr_id: filled(&self.parent_right_id),
            reason: filled(&self.reason),
        })
    }
}

/// A registrar enters a right or encumbrance on the parcel's folio, opening the folio with the
/// parcel's first entry (US-REG-01).
pub async fn store(
    user: Authenticated<User>,
    Params(parcel_id): Params<String>,
    input: ValidRequest<NewEntry>,
) -> laravel::Result<Redirect> {
    if !access::registers(&user).await? {
        return Err(laravel::abort(403));
    }
    if parcels::current(&parcel_id).await?.is_none() {
        return Err(laravel::abort(404));
    }
    let Some(party_id) = parties::resolve(&input.party).await? else {
        invalid!(party => "No party has this ID or registration number.");
    };
    let kind = Kind::parse(&input.right_type).expect("validated right type");
    let terms = match input.terms() {
        Ok(terms) => terms,
        Err(reason) => invalid!(annual_rent => reason),
    };
    let actor = Actor::user(&user, Some(input.request().ip().to_string()));

    match folios::register(&actor, &parcel_id, &party_id, kind, terms).await? {
        Registered::Registered(_) => {
            let folio_id = folios::for_parcel(&parcel_id).await?.expect("the entry opened a folio");
            Ok(Redirect::to(format!("/folios/{folio_id}")))
        }
        Registered::Refused(reason)
            if reason.contains("party") || reason.contains("citizen") || reason.contains("group") =>
        {
            invalid!(party => reason)
        }
        Registered::Refused(reason) => invalid!(right_type => reason),
    }
}
