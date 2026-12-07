use ladm_domain::{Party, PartyType};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::parties::{self, Recorded};
use crate::actions::{access, documents};
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::query]
#[derive(serde::Serialize)]
pub struct PartyFilters {
    #[default]
    #[validate(max_length(100))]
    pub q: String,
    #[validate(one_of("person", "community", "clan", "family", "association", "company", "government_body"))]
    pub party_type: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewParty {
    #[validate(
        required,
        one_of("person", "community", "clan", "family", "association", "company", "government_body")
    )]
    pub party_type: String,
    #[validate(required, max_length(200))]
    pub name: String,
    #[validate(one_of("female", "male"))]
    pub gender: Option<String>,
    #[transform(uppercase)]
    #[validate(max_length(2))]
    pub nationality: Option<String>,
    #[validate(max_length(50))]
    pub national_id: Option<String>,
    #[validate(max_length(100))]
    pub registration_number: Option<String>,
}

/// The parties register, searched by name, ID or registration number (B4.2).
pub async fn index(user: Authenticated<User>, Query(filters): Query<PartyFilters>) -> laravel::Result<Page> {
    if !access::reads_evidence(&user).await? {
        return Err(laravel::abort(403));
    }
    let found = parties::search(Some(&filters.q), filters.party_type.as_deref()).await?;

    Ok(inertia::render(
        "Parties/Index",
        props! {
            "parties" => found,
            "filters" => filters,
            "canRecord" => access::handles_evidence(&user).await?,
        },
    ))
}

pub async fn create(user: Authenticated<User>) -> laravel::Result<Page> {
    if !access::handles_evidence(&user).await? {
        return Err(laravel::abort(403));
    }

    Ok(inertia::render("Parties/Create", props! {}))
}

pub async fn store(user: Authenticated<User>, input: ValidRequest<NewParty>) -> laravel::Result<Redirect> {
    if !access::handles_evidence(&user).await? {
        return Err(laravel::abort(403));
    }
    let actor = Actor::user(&user, Some(input.request().ip().to_string()));
    let party_type = PartyType::parse(&input.party_type).expect("validated party type");
    let blank_to_none = |value: &Option<String>| {
        value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(String::from)
    };

    let party = Party {
        party_id: laravel::str::uuid().to_string(),
        party_type,
        name: input.name.trim().to_string(),
        gender: input.gender.clone(),
        nationality: blank_to_none(&input.nationality),
        national_id: blank_to_none(&input.national_id),
        registration_number: blank_to_none(&input.registration_number),
    };

    match parties::record(&actor, party).await? {
        Recorded::Recorded(party_id) => Ok(Redirect::to(format!("/parties/{party_id}"))),
        Recorded::Refused(reason) => invalid!(party_type => reason),
    }
}

/// A party with its standing, identity evidence, documents and group memberships.
pub async fn show(user: Authenticated<User>, Params(party_id): Params<String>) -> laravel::Result<Page> {
    if !access::reads_evidence(&user).await? {
        return Err(laravel::abort(403));
    }
    let Some(party) = parties::find(&party_id).await? else {
        return Err(laravel::abort(404));
    };
    let party_id = party.party.id.clone();

    Ok(inertia::render(
        "Parties/Show",
        props! {
            "party" => party,
            "members" => parties::members(&party_id).await?,
            "evidence" => parties::evidence(&party_id).await?,
            "documents" => documents::for_entity("party", &party_id).await?,
            "canRecord" => access::handles_evidence(&user).await?,
        },
    ))
}
