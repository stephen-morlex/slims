//! The document store (B1.11): evidence, recordings and generated records kept on the `documents`
//! disk (MinIO in production) under their SHA-256, so any later change to a file is detectable.

use ladm_domain::{DocumentLink, LandEvent};
use laravel::{db, storage};
use serde::Serialize;

use crate::actions::audit::{self, Change};
use crate::actions::sync;
use crate::support::actor::Actor;

pub const DISK: &str = "documents";

/// The largest file the store reads back into memory to check its hash: 64 MiB, which covers an
/// hour of compressed audio.
pub const MAX_BYTES: u64 = 64 * 1024 * 1024;

pub const DOC_TYPES: [&str; 11] = [
    "application",
    "consultation_minutes",
    "witness_statement",
    "audio",
    "survey_plan",
    "approval",
    "court_order",
    "gazette",
    "photo",
    "other",
    "certificate",
];

/// Record kinds a document may be linked to.
pub const ENTITY_TYPES: [&str; 7] = ["parcel", "application", "case", "dispute", "right", "decision", "party"];

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Document {
    pub id: String,
    pub sha256: String,
    pub doc_type: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub path: String,
    pub original_name: String,
    pub office_id: String,
    pub created_at: String,
}

impl Document {
    pub fn is_audio(&self) -> bool {
        self.mime_type.starts_with("audio/")
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Transcript {
    pub id: String,
    pub revision: i32,
    pub language: String,
    pub body: String,
    pub sha256: String,
    pub supersedes: Option<String>,
    pub created_at: String,
}

/// A file to keep, with its type as detected from its bytes, never as the client claimed.
pub struct NewDocument<'a> {
    pub bytes: &'a [u8],
    pub mime_type: &'a str,
    pub extension: &'a str,
    pub original_name: &'a str,
    pub doc_type: &'a str,
    pub link: Option<(&'a str, &'a str)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stored {
    /// A new file, now on the disk.
    Stored(Document),
    /// The same bytes were already stored; the existing document is linked instead.
    AlreadyStored(Document),
    Refused(&'static str),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Integrity {
    Intact,
    Altered { actual_sha256: String },
    Missing,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Transcribed {
    Transcribed(Transcript),
    NotAudio,
    UnknownDocument,
}

/// Stores a file under its hash and links it to a record; the same bytes are stored once.
pub async fn store(actor: &Actor, new: NewDocument<'_>) -> laravel::Result<Stored> {
    if !DOC_TYPES.contains(&new.doc_type) {
        return Ok(Stored::Refused("unknown document type"));
    }
    if new.doc_type == "audio" && !new.mime_type.starts_with("audio/") {
        return Ok(Stored::Refused("an audio document must be an audio recording"));
    }
    if new
        .link
        .is_some_and(|(entity_type, entity_id)| !ENTITY_TYPES.contains(&entity_type) || entity_id.trim().is_empty())
    {
        return Ok(Stored::Refused(
            "documents link only to parcels, applications, cases, disputes, rights, decisions or parties",
        ));
    }

    let sha256 = signing::sha256_hex(new.bytes);

    if let Some(existing) = find_by_hash(&sha256).await? {
        if let Some(link) = new.link {
            attach(actor, &existing, link).await?;
        }
        return Ok(Stored::AlreadyStored(existing));
    }

    let path = format!("{}/{}/{sha256}.{}", &sha256[..2], &sha256[2..4], new.extension);
    storage::disk(DISK)?.put(&path, new.bytes).await?;

    let id = laravel::str::uuid().to_string();
    let now = laravel::now().timestamp();
    let size = new.bytes.len() as i64;
    let (doc_type, mime_type, original_name) = (new.doc_type, new.mime_type, new.original_name);
    let (user_id, device_id, office_id) = (actor.user_id.map(|id| id as i64), &actor.device_id, &actor.office_id);

    db::transaction(async |_| {
        db::query!(
            "INSERT INTO documents (id, sha256, doc_type, mime_type, size_bytes, disk, path, original_name,
                                    captured_by, device_id, office_id, created_at)
             VALUES (CAST({id} AS uuid), {sha256}, {doc_type}, {mime_type}, {size}, {DISK}, {path}, {original_name},
                     {user_id}, {device_id}, {office_id}, {now})"
        )
        .insert()
        .await?;

        let document = find(&id).await?.expect("the document was just stored");
        let after = serde_json::to_value(&document)?;
        audit::record(
            actor,
            Change {
                entity_type: "document",
                entity_id: &document.id,
                action: "stored",
                before: None,
                after: Some(&after),
                reason: None,
            },
        )
        .await?;

        if let Some(link) = new.link {
            attach(actor, &document, link).await?;
        }

        Ok(Stored::Stored(document))
    })
    .await
}

/// Links a stored document to a record, and seals the link into the outbox so higher tiers learn
/// of it; the file itself travels by the document store's own replication.
pub async fn attach(actor: &Actor, document: &Document, (entity_type, entity_id): (&str, &str)) -> laravel::Result<()> {
    let (document_id, now, user_id) = (
        &document.id,
        laravel::now().timestamp(),
        actor.user_id.map(|id| id as i64),
    );

    let inserted = db::query!(
        "INSERT INTO document_links (document_id, entity_type, entity_id, linked_by, created_at)
         VALUES (CAST({document_id} AS uuid), {entity_type}, {entity_id}, {user_id}, {now})
         ON CONFLICT (document_id, entity_type, entity_id) DO NOTHING"
    )
    .insert()
    .await?;

    if inserted.rows_affected() == 0 {
        return Ok(());
    }

    let after = serde_json::json!({ "document_id": document.id, "sha256": document.sha256 });
    audit::record(
        actor,
        Change {
            entity_type,
            entity_id,
            action: "document_attached",
            before: None,
            after: Some(&after),
            reason: None,
        },
    )
    .await?;

    sync::record_locally(LandEvent::DocumentAttached(DocumentLink {
        document_id: document.id.clone(),
        sha256: document.sha256.clone(),
        doc_type: document.doc_type.clone(),
        entity_type: entity_type.to_string(),
        entity_id: entity_id.to_string(),
    }))
    .await?;

    Ok(())
}

/// Reads the file back and compares it with the hash taken when it was stored.
pub async fn verify(document: &Document) -> laravel::Result<Integrity> {
    let disk = storage::disk(DISK)?;

    if !disk.exists(&document.path).await? {
        return Ok(Integrity::Missing);
    }

    let bytes = disk.get_with_limit(&document.path, MAX_BYTES).await?;
    let actual_sha256 = signing::sha256_hex(&bytes);

    Ok(if actual_sha256 == document.sha256 {
        Integrity::Intact
    } else {
        Integrity::Altered { actual_sha256 }
    })
}

/// Adds a transcript to an audio recording (BR-REG-11); a correction supersedes the earlier
/// transcript and both are kept.
pub async fn transcribe(actor: &Actor, document_id: &str, language: &str, body: &str) -> laravel::Result<Transcribed> {
    let Some(document) = find(document_id).await? else {
        return Ok(Transcribed::UnknownDocument);
    };
    if !document.is_audio() {
        return Ok(Transcribed::NotAudio);
    }

    let id = laravel::str::uuid().to_string();
    let (now, sha256, user_id) = (
        laravel::now().timestamp(),
        signing::sha256_hex(body.as_bytes()),
        actor.user_id.map(|id| id as i64),
    );

    db::transaction(async |_| {
        let latest = transcripts(document_id).await?.into_iter().next();
        let revision = latest.as_ref().map_or(1, |latest| latest.revision + 1);
        let supersedes = latest.map(|latest| latest.id);

        db::query!(
            "INSERT INTO transcripts (id, document_id, revision, language, body, sha256, transcribed_by, supersedes, created_at)
             VALUES (CAST({id} AS uuid), CAST({document_id} AS uuid), {revision}, {language}, {body}, {sha256}, {user_id},
                     CAST({supersedes} AS uuid), {now})"
        )
        .insert()
        .await?;

        let after = serde_json::json!({ "transcript_id": id, "language": language, "sha256": sha256 });
        audit::record(
            actor,
            Change {
                entity_type: "document",
                entity_id: document_id,
                action: "transcribed",
                before: None,
                after: Some(&after),
                reason: None,
            },
        )
        .await?;

        let transcript = transcripts(document_id).await?.into_iter().next().expect("just inserted");

        Ok(Transcribed::Transcribed(transcript))
    })
    .await
}

pub async fn find(document_id: &str) -> laravel::Result<Option<Document>> {
    if laravel::str::Uuid::parse_str(document_id).is_err() {
        return Ok(None);
    }

    db::query!(
        "SELECT id::text AS id, sha256, doc_type, mime_type, size_bytes, path, original_name, office_id,
                to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
         FROM documents WHERE id = CAST({document_id} AS uuid)"
    )
    .select_one_as()
    .await
}

async fn find_by_hash(sha256: &str) -> laravel::Result<Option<Document>> {
    db::query!(
        "SELECT id::text AS id, sha256, doc_type, mime_type, size_bytes, path, original_name, office_id,
                to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
         FROM documents WHERE sha256 = {sha256}"
    )
    .select_one_as()
    .await
}

/// The documents linked to a record, oldest first.
pub async fn for_entity(entity_type: &str, entity_id: &str) -> laravel::Result<Vec<Document>> {
    db::query!(
        "SELECT d.id::text AS id, d.sha256, d.doc_type, d.mime_type, d.size_bytes, d.path, d.original_name, d.office_id,
                to_char(d.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
         FROM documents d JOIN document_links l ON l.document_id = d.id
         WHERE l.entity_type = {entity_type} AND l.entity_id = {entity_id}
         ORDER BY l.created_at, d.id"
    )
    .select_as()
    .await
}

/// A recording's transcripts, newest first.
pub async fn transcripts(document_id: &str) -> laravel::Result<Vec<Transcript>> {
    db::query!(
        "SELECT id::text AS id, revision, language, body, sha256, supersedes::text AS supersedes,
                to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
         FROM transcripts WHERE document_id = CAST({document_id} AS uuid)
         ORDER BY revision DESC"
    )
    .select_as()
    .await
}

/// Every stored document's integrity, for the `documents:verify` command.
pub async fn verify_all() -> laravel::Result<Vec<(Document, Integrity)>> {
    let documents: Vec<Document> = db::query!(
        "SELECT id::text AS id, sha256, doc_type, mime_type, size_bytes, path, original_name, office_id,
                to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
         FROM documents ORDER BY created_at, id"
    )
    .select_as()
    .await?;

    let mut results = Vec::with_capacity(documents.len());
    for document in documents {
        let integrity = verify(&document).await?;
        results.push((document, integrity));
    }

    Ok(results)
}
