//! Certificates of title and of customary ownership (B4.8, US-REG-02). Each print is kept in the
//! document store as a JSON record of what it certified, and carries a QR code and number that
//! resolve to its current status (BR-REG-10, s.57).

use laravel::prelude::Dates;
use laravel::{db, storage};
use serde::{Deserialize, Serialize};

use crate::actions::audit::{self, Change};
use crate::actions::documents::{self, Integrity, NewDocument, Stored};
use crate::actions::folios::{self, Entry, Folio};
use crate::support::actor::Actor;

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Certificate {
    pub id: String,
    pub number: String,
    pub copy: i32,
    pub kind: String,
    pub folio_id: String,
    pub parcel_id: String,
    pub document_id: String,
    pub register_sha256: String,
    pub verification_token: String,
    pub reason: Option<String>,
    pub office_id: String,
    pub issued_at: String,
}

/// What a certificate certified, as printed. Reprints render from this, never from the live folio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub number: String,
    pub copy: i32,
    pub kind: String,
    pub issued_at: String,
    pub office_id: String,
    pub verification_url: String,
    pub folio_number: String,
    pub parcel_id: String,
    pub county: String,
    pub payam: String,
    pub land_class: String,
    pub area_m2: f64,
    pub holders: Vec<Line>,
    pub encumbrances: Vec<Line>,
    pub register_sha256: String,
}

/// One entry on a certificate, at its place in the folio's priority order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub priority: i32,
    pub right_type: String,
    pub holder: String,
    pub registered_at: String,
    // Records stored before terms were printed (B4.5) lack everything below.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_on: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_on: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annual_rent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Parent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// The entry another hangs from: a sublease's head right, or the right a mortgage charges.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Parent {
    pub priority: i32,
    pub right_type: String,
}

/// Whether a certificate still describes the register.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Current,
    /// A later copy of the same certificate was printed, so this one is void.
    Replaced,
    /// The register has changed since it was printed.
    Superseded,
    /// The folio has closed, as on subdivision.
    Cancelled,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Issued {
    Issued(Box<Certificate>),
    Refused(&'static str),
}

/// Prints the folio's certificate. While the register is unchanged since the last print, a second
/// print is a marked duplicate of the same number and needs a reason; once the register changes,
/// the next print takes a new number.
pub async fn issue(
    actor: &Actor,
    folio: &Folio,
    reason: Option<&str>,
    verification_url: impl Fn(&str) -> laravel::Result<String>,
) -> laravel::Result<Issued> {
    if folio.status != "open" {
        return Ok(Issued::Refused("a closed folio takes no certificate"));
    }
    let entries = folios::entries(&folio.id).await?;
    let live: Vec<Entry> = entries.iter().filter(|entry| entry.status == "live").cloned().collect();
    let Some(kind) = kind_of(&live) else {
        return Ok(Issued::Refused(
            "the folio has no live freehold or customary ownership to certify",
        ));
    };
    let register_sha256 = register_hash(&live);
    let reason = reason.map(str::trim).filter(|reason| !reason.is_empty());

    let (number, copy) = match latest(&folio.id).await? {
        Some(last) if last.register_sha256 == register_sha256 => {
            if reason.is_none() {
                return Ok(Issued::Refused("give the reason for printing a duplicate"));
            }
            (last.number.clone(), last_copy(&last.number).await? + 1)
        }
        _ => (next_number(kind, &actor.office_id).await?, 1),
    };
    let reason = (copy > 1).then_some(reason).flatten();

    let id = laravel::str::uuid().to_string();
    let token = laravel::str::uuid().simple().to_string();
    let now = laravel::now();
    let line = |entry: &Entry| Line {
        priority: entry.priority,
        right_type: entry.right_type.clone(),
        holder: entry.party_name.clone().unwrap_or_else(|| entry.party_ref.clone()),
        registered_at: entry.registered_at.clone(),
        starts_on: entry.starts_on.clone(),
        ends_on: entry.ends_on.clone(),
        annual_rent: entry.annual_rent.map(|rent| format!("{rent:.2}")),
        // Looked up among every entry: the parent may have ended since.
        parent: entries
            .iter()
            .find(|other| Some(&other.id) == entry.parent_right_id.as_ref())
            .map(|parent| Parent {
                priority: parent.priority,
                right_type: parent.right_type.clone(),
            }),
        reason: entry.reason.clone(),
    };
    let record = Record {
        number: number.clone(),
        copy,
        kind: kind.into(),
        issued_at: now.timestamp().format("%Y-%m-%dT%H:%M:%SZ"),
        office_id: actor.office_id.clone(),
        verification_url: verification_url(&token)?,
        folio_number: folio.number.clone(),
        parcel_id: folio.parcel_id.clone(),
        county: folio.county.clone(),
        payam: folio.payam.clone(),
        land_class: folio.land_class.clone(),
        area_m2: folio.area_m2,
        holders: live.iter().filter(|entry| entry.is_ownership_class).map(line).collect(),
        encumbrances: live
            .iter()
            .filter(|entry| !entry.is_ownership_class)
            .map(line)
            .collect(),
        register_sha256: register_sha256.clone(),
    };

    let bytes = serde_json::to_vec_pretty(&record)?;
    let file_name = format!("{number}-{copy}.json");
    let document = match documents::store(
        actor,
        NewDocument {
            bytes: &bytes,
            mime_type: "application/json",
            extension: "json",
            original_name: &file_name,
            doc_type: "certificate",
            link: Some(("parcel", &folio.parcel_id)),
        },
    )
    .await?
    {
        Stored::Stored(document) | Stored::AlreadyStored(document) => document,
        Stored::Refused(reason) => return Ok(Issued::Refused(reason)),
    };

    let (folio_id, parcel_id, document_id) = (&folio.id, &folio.parcel_id, &document.id);
    let (office_id, user_id, issued_at) = (&actor.office_id, actor.user_id.map(|id| id as i64), now.timestamp());

    db::transaction(async |_| {
        db::query!(
            "INSERT INTO certificates (id, number, copy, kind, folio_id, parcel_id, document_id, register_sha256,
                                       verification_token, reason, issued_by, office_id, issued_at)
             VALUES (CAST({id} AS uuid), {number}, {copy}, {kind}, CAST({folio_id} AS uuid),
                     CAST({parcel_id} AS uuid), CAST({document_id} AS uuid), {register_sha256}, {token},
                     {reason}, {user_id}, {office_id}, {issued_at})"
        )
        .insert()
        .await?;

        let after = serde_json::json!({
            "certificate_id": id,
            "number": number,
            "copy": copy,
            "document_sha256": document.sha256,
        });
        audit::record(
            actor,
            Change {
                entity_type: "parcel",
                entity_id: parcel_id,
                action: if copy == 1 {
                    "certificate_issued"
                } else {
                    "certificate_duplicated"
                },
                before: None,
                after: Some(&after),
                reason,
            },
        )
        .await?;

        Ok(Issued::Issued(Box::new(
            find(&id).await?.expect("the certificate was just issued"),
        )))
    })
    .await
}

/// A title certifies freehold; a customary certificate certifies customary ownership (s.8).
fn kind_of(live: &[Entry]) -> Option<&'static str> {
    live.iter().find_map(|entry| match entry.right_type.as_str() {
        "freehold" => Some("title"),
        "customary_ownership" => Some("customary"),
        _ => None,
    })
}

/// A fingerprint of the folio's live entries: any registration, transfer or discharge changes it.
fn register_hash(live: &[Entry]) -> String {
    let lines: Vec<String> = live
        .iter()
        .map(|entry| {
            format!(
                "{}|{}|{}|{}",
                entry.priority, entry.id, entry.right_type, entry.party_ref
            )
        })
        .collect();

    signing::sha256_hex(lines.join("\n").as_bytes())
}

async fn next_number(kind: &str, office_id: &str) -> laravel::Result<String> {
    let year = laravel::now().year();
    let serial = db::query!(
        "INSERT INTO certificate_serials (office_id, year, last) VALUES ({office_id}, {year}, 1)
         ON CONFLICT (office_id, year) DO UPDATE SET last = certificate_serials.last + 1
         RETURNING last"
    )
    .scalar::<i32>()
    .await?
    .expect("the serial was just taken");
    let prefix = if kind == "title" { "TC" } else { "CC" };

    Ok(format!("{prefix}-{}-{year}-{serial:06}", office_id.to_uppercase()))
}

async fn last_copy(number: &str) -> laravel::Result<i32> {
    Ok(db::query!("SELECT max(copy) FROM certificates WHERE number = {number}")
        .scalar::<i32>()
        .await?
        .unwrap_or(0))
}

async fn latest(folio_id: &str) -> laravel::Result<Option<Certificate>> {
    db::query!(
        "SELECT * FROM certificate_list WHERE folio_id = {folio_id}
         ORDER BY issued_at DESC, copy DESC LIMIT 1"
    )
    .select_one_as()
    .await
}

pub async fn find(certificate_id: &str) -> laravel::Result<Option<Certificate>> {
    if laravel::str::Uuid::parse_str(certificate_id).is_err() {
        return Ok(None);
    }

    db::query!("SELECT * FROM certificate_list WHERE id = {certificate_id}")
        .select_one_as()
        .await
}

pub async fn find_by_token(token: &str) -> laravel::Result<Option<Certificate>> {
    db::query!("SELECT * FROM certificate_list WHERE verification_token = {token}")
        .select_one_as()
        .await
}

/// Every print of a folio's certificates, newest first.
pub async fn for_folio(folio_id: &str) -> laravel::Result<Vec<Certificate>> {
    db::query!(
        "SELECT * FROM certificate_list WHERE folio_id = {folio_id}
         ORDER BY issued_at DESC, copy DESC"
    )
    .select_as()
    .await
}

pub async fn status(certificate: &Certificate) -> laravel::Result<Status> {
    let Some(folio) = folios::find(&certificate.folio_id).await? else {
        return Ok(Status::Cancelled);
    };
    if folio.status != "open" {
        return Ok(Status::Cancelled);
    }
    let live: Vec<Entry> = folios::entries(&folio.id)
        .await?
        .into_iter()
        .filter(|entry| entry.status == "live")
        .collect();
    if register_hash(&live) != certificate.register_sha256 {
        return Ok(Status::Superseded);
    }
    if last_copy(&certificate.number).await? > certificate.copy {
        return Ok(Status::Replaced);
    }

    Ok(Status::Current)
}

/// The record as printed, read back from the document store, and whether it still matches the
/// hash taken when it was stored.
pub async fn record(certificate: &Certificate) -> laravel::Result<Option<(Record, Integrity)>> {
    let Some(document) = documents::find(&certificate.document_id).await? else {
        return Ok(None);
    };
    let integrity = documents::verify(&document).await?;
    if integrity == Integrity::Missing {
        return Ok(None);
    }
    let bytes = storage::disk(documents::DISK)?
        .get_with_limit(&document.path, documents::MAX_BYTES)
        .await?;

    Ok(serde_json::from_slice(&bytes).ok().map(|record| (record, integrity)))
}

/// The QR code a certificate carries, as SVG, pointing at its verification page.
pub fn qr_svg(url: &str) -> laravel::Result<String> {
    use qrcode::QrCode;
    use qrcode::render::svg;

    let code = QrCode::new(url.as_bytes()).map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(code
        .render::<svg::Color>()
        .min_dimensions(160, 160)
        .quiet_zone(true)
        .build())
}
