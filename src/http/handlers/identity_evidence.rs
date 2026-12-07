use ladm_domain::{IdentityEvidence, IdentityKind};
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::access;
use crate::actions::parties::{self, Recorded, Scan};
use crate::models::User;
use crate::support::actor::Actor;

#[laravel::input]
#[validate(authenticated)]
pub struct NewIdentityEvidence {
    #[validate(
        required,
        one_of("national_id", "passport", "witness_statement", "registration_certificate")
    )]
    pub kind: String,
    #[validate(max_length(100))]
    pub reference: Option<String>,
    #[validate(max_length(200))]
    pub witness_name: Option<String>,
    #[validate(mimes("pdf", "image/jpeg", "image/png", "audio/*"), max_kilobytes(65536))]
    pub file: Option<UploadedFile>,
}

/// Records an ID, passport, registration certificate or witness statement for a party (BR-PAR-05).
pub async fn store(
    user: Authenticated<User>,
    Params(party_id): Params<String>,
    input: ValidRequest<NewIdentityEvidence>,
) -> laravel::Result<Redirect> {
    if !access::handles_evidence(&user).await? {
        return Err(laravel::abort(403));
    }
    let Some(party) = parties::find(&party_id).await? else {
        return Err(laravel::abort(404));
    };
    let actor = Actor::user(&user, Some(input.request().ip().to_string()));
    let filled = |value: &Option<String>| {
        value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(String::from)
    };

    let evidence = IdentityEvidence {
        evidence_id: laravel::str::uuid().to_string(),
        party_id: party.party.id,
        kind: IdentityKind::parse(&input.kind).expect("validated kind"),
        reference: filled(&input.reference),
        witness_name: filled(&input.witness_name),
        document_id: None,
    };

    let bytes = match &input.file {
        Some(file) => Some(file.bytes().await?),
        None => None,
    };
    let scan = match (&input.file, &bytes) {
        (Some(file), Some(bytes)) => {
            let (Some(mime_type), Some(extension)) = (file.content_type(), file.extension()) else {
                invalid!(file => "The file must be a PDF, a JPEG or PNG image, or an audio recording.");
            };
            Some(Scan {
                bytes,
                mime_type,
                extension,
                original_name: file.client_name(),
            })
        }
        _ => None,
    };

    match parties::add_evidence(&actor, evidence, scan).await? {
        Recorded::Recorded(_) => Ok(Redirect::back()),
        Recorded::Refused(reason) => invalid!(kind => reason),
    }
}
