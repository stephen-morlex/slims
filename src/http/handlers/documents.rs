use laravel::http::UploadedFile;
use laravel::http::middleware::LimitUploads;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::actions::access;
use crate::actions::documents::{self, Integrity, NewDocument, Stored, Transcribed};
use crate::models::User;
use crate::support::actor::Actor;

/// Uploads larger than this are refused before validation reads them.
pub fn upload_limit() -> LimitUploads {
    LimitUploads::megabytes(70)
}

#[laravel::input]
#[validate(authenticated)]
pub struct DocumentUpload {
    #[validate(required, mimes("pdf", "image/jpeg", "image/png", "audio/*"), max_kilobytes(65536))]
    pub file: UploadedFile,
    #[validate(
        required,
        one_of(
            "application",
            "consultation_minutes",
            "witness_statement",
            "audio",
            "survey_plan",
            "approval",
            "court_order",
            "gazette",
            "photo",
            "other"
        )
    )]
    pub doc_type: String,
    #[validate(one_of("parcel", "application", "case", "dispute", "right", "decision", "party"))]
    pub entity_type: Option<String>,
    #[validate(max_length(100))]
    pub entity_id: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewTranscript {
    #[validate(required, one_of("en", "ar", "apd", "din", "nus", "bari", "zne", "other"))]
    pub language: String,
    #[validate(required, max_length(100000))]
    pub body: String,
}

pub async fn create(user: Authenticated<User>) -> laravel::Result<Page> {
    if !access::handles_evidence(&user).await? {
        return Err(laravel::abort(403));
    }

    Ok(inertia::render("Documents/Create", props! {}))
}

/// Stores evidence under its SHA-256 and links it to a record (B1.11, BR-REG-11).
pub async fn store(user: Authenticated<User>, input: ValidRequest<DocumentUpload>) -> laravel::Result<Redirect> {
    if !access::handles_evidence(&user).await? {
        return Err(laravel::abort(403));
    }
    let actor = Actor::user(&user, Some(input.request().ip().to_string()));

    let (Some(mime_type), Some(extension)) = (input.file.content_type(), input.file.extension()) else {
        invalid!(file => "The file must be a PDF, a JPEG or PNG image, or an audio recording.");
    };
    let bytes = input.file.bytes().await?;
    let link = match (input.entity_type.as_deref(), input.entity_id.as_deref()) {
        (Some(entity_type), Some(entity_id)) if !entity_id.trim().is_empty() => Some((entity_type, entity_id.trim())),
        _ => None,
    };

    let stored = documents::store(
        &actor,
        NewDocument {
            bytes: &bytes,
            mime_type,
            extension,
            original_name: input.file.client_name(),
            doc_type: &input.doc_type,
            link,
        },
    )
    .await?;

    match stored {
        Stored::Stored(document) | Stored::AlreadyStored(document) => {
            Ok(Redirect::to(format!("/documents/{}", document.id)))
        }
        Stored::Refused(reason) => invalid!(doc_type => reason),
    }
}

pub async fn show(user: Authenticated<User>, Params(document_id): Params<String>) -> laravel::Result<Page> {
    if !access::reads_evidence(&user).await? {
        return Err(laravel::abort(403));
    }
    let Some(document) = documents::find(&document_id).await? else {
        return Err(laravel::abort(404));
    };

    let integrity = documents::verify(&document).await?;
    let transcripts = documents::transcripts(&document.id).await?;
    let can_transcribe = document.is_audio() && access::handles_evidence(&user).await?;

    Ok(inertia::render(
        "Documents/Show",
        props! {
            "document" => document,
            "integrity" => integrity,
            "transcripts" => transcripts,
            "canTranscribe" => can_transcribe,
        },
    ))
}

/// Serves the file only after checking it still matches its stored hash.
pub async fn download(user: Authenticated<User>, Params(document_id): Params<String>) -> laravel::Result<Response> {
    if !access::reads_evidence(&user).await? {
        return Err(laravel::abort(403));
    }
    let Some(document) = documents::find(&document_id).await? else {
        return Err(laravel::abort(404));
    };

    match documents::verify(&document).await? {
        Integrity::Intact => {}
        Integrity::Altered { .. } => return Err(laravel::abort(409)),
        Integrity::Missing => return Err(laravel::abort(404)),
    }

    let response = laravel::storage::disk(documents::DISK)?
        .download(&document.path)?
        .name(document.original_name.clone())
        .content_type(document.mime_type.clone());

    Ok(response.into_response())
}

pub async fn transcribe(
    user: Authenticated<User>,
    Params(document_id): Params<String>,
    input: ValidRequest<NewTranscript>,
) -> laravel::Result<Redirect> {
    if !access::handles_evidence(&user).await? {
        return Err(laravel::abort(403));
    }
    let actor = Actor::user(&user, Some(input.request().ip().to_string()));

    match documents::transcribe(&actor, &document_id, &input.language, &input.body).await? {
        Transcribed::Transcribed(_) => Ok(Redirect::back()),
        Transcribed::NotAudio => invalid!(body => "Only audio recordings take a transcript."),
        Transcribed::UnknownDocument => Err(laravel::abort(404)),
    }
}
