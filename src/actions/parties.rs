//! The parties register (B4.2): persons, customary groups, companies and government bodies, the
//! members and trustees of groups, and the evidence of each party's identity (BR-PAR-01 to 05).
//!
//! Every write is sealed as a `LandEvent` first and projected into these tables from it, so a party
//! captured on a tablet and one entered at a desk land the same way at every tier.

use ladm_domain::{IdentityEvidence, IdentityKind, LandEvent, MemberRole, Membership, Party, PartyType};
use laravel::db;
use serde::{Deserialize, Serialize};

use crate::actions::audit::{self, Change};
use crate::actions::documents::{self, NewDocument, Stored};
use crate::actions::sync;
use crate::support::actor::Actor;

/// How many parties one search returns.
pub const PAGE_SIZE: i64 = 50;

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct PartyRow {
    pub id: String,
    pub party_type: String,
    pub name: String,
    pub gender: Option<String>,
    pub nationality: Option<String>,
    pub national_id: Option<String>,
    pub registration_number: Option<String>,
    pub office_id: String,
    pub created_at: String,
    #[serde(skip)]
    #[db(json)]
    pub evidence: Vec<EvidenceSummary>,
    pub member_count: i64,
}

/// Enough of each piece of evidence to decide whether the party's identity is proven.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceSummary {
    pub kind: String,
    pub witness_name: Option<String>,
}

/// Where a party stands before a right can be registered to it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Standing {
    pub identity_proven: bool,
    pub is_citizen: bool,
    /// A group with no trustee or member yet cannot take a right (BR-PAR-03).
    pub needs_trustees: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Listed {
    #[serde(flatten)]
    pub party: PartyRow,
    pub standing: Standing,
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct MemberRow {
    pub group_party_id: String,
    pub group_name: String,
    pub member_party_id: String,
    pub member_name: String,
    pub member_type: String,
    pub role: String,
    pub share: Option<f64>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct EvidenceRow {
    pub id: String,
    pub kind: String,
    pub reference: Option<String>,
    pub witness_name: Option<String>,
    pub document_id: Option<String>,
    pub created_at: String,
}

/// What became of a party, membership or piece of evidence an officer entered at this tier.
#[derive(Debug, Clone, PartialEq)]
pub enum Recorded {
    Recorded(String),
    Refused(String),
}

/// Records a new party, and its national ID as identity evidence when one is given.
pub async fn record(actor: &Actor, party: Party) -> laravel::Result<Recorded> {
    if let Some(refusal) = party_refusal(&party).await? {
        return Ok(Recorded::Refused(refusal.into()));
    }
    let id_card = party.national_id.clone().map(|number| IdentityEvidence {
        evidence_id: laravel::str::uuid().to_string(),
        party_id: party.party_id.clone(),
        kind: IdentityKind::NationalId,
        reference: Some(number),
        witness_name: None,
        document_id: None,
    });

    db::transaction(async |_| {
        let after = serde_json::to_value(&party)?;
        let party_id = party.party_id.clone();
        if let (_, Some(refusal)) = sync::record_locally(LandEvent::PartyRecorded(party)).await? {
            return Ok(Recorded::Refused(refusal));
        }
        audit_change(actor, &party_id, "recorded", &after).await?;

        if let Some(evidence) = id_card {
            sync::record_locally(LandEvent::IdentityEvidenceRecorded(evidence)).await?;
        }

        Ok(Recorded::Recorded(party_id))
    })
    .await
}

/// Adds a member, trustee or heir to a group.
pub async fn add_member(actor: &Actor, membership: Membership) -> laravel::Result<Recorded> {
    if let Some(refusal) = membership_refusal(&membership).await? {
        return Ok(Recorded::Refused(refusal.into()));
    }

    db::transaction(async |_| {
        let after = serde_json::to_value(&membership)?;
        let group_id = membership.group_party_id.clone();
        if let (_, Some(refusal)) = sync::record_locally(LandEvent::PartyMemberAdded(membership)).await? {
            return Ok(Recorded::Refused(refusal));
        }
        audit_change(actor, &group_id, "member_added", &after).await?;

        Ok(Recorded::Recorded(group_id))
    })
    .await
}

/// A scan or recording that backs a piece of identity evidence, as detected from its bytes.
pub struct Scan<'a> {
    pub bytes: &'a [u8],
    pub mime_type: &'a str,
    pub extension: &'a str,
    pub original_name: &'a str,
}

/// Records a piece of identity evidence, storing its scan or recording first and linking it to the
/// party (BR-PAR-05).
pub async fn add_evidence(
    actor: &Actor,
    mut evidence: IdentityEvidence,
    scan: Option<Scan<'_>>,
) -> laravel::Result<Recorded> {
    let mut checked = evidence.clone();
    if scan.is_some() {
        checked.document_id = Some(laravel::str::Uuid::nil().to_string());
    }
    if let Some(refusal) = evidence_refusal(&checked).await? {
        return Ok(Recorded::Refused(refusal.into()));
    }

    if let Some(scan) = scan {
        let doc_type = match evidence.kind {
            IdentityKind::WitnessStatement if scan.mime_type.starts_with("audio/") => "audio",
            IdentityKind::WitnessStatement => "witness_statement",
            _ => "other",
        };
        let stored = documents::store(
            actor,
            NewDocument {
                bytes: scan.bytes,
                mime_type: scan.mime_type,
                extension: scan.extension,
                original_name: scan.original_name,
                doc_type,
                link: Some(("party", &evidence.party_id)),
            },
        )
        .await?;
        match stored {
            Stored::Stored(document) | Stored::AlreadyStored(document) => evidence.document_id = Some(document.id),
            Stored::Refused(reason) => return Ok(Recorded::Refused(reason.into())),
        }
    }

    db::transaction(async |_| {
        let after = serde_json::to_value(&evidence)?;
        let (party_id, evidence_id) = (evidence.party_id.clone(), evidence.evidence_id.clone());
        if let (_, Some(refusal)) = sync::record_locally(LandEvent::IdentityEvidenceRecorded(evidence)).await? {
            return Ok(Recorded::Refused(refusal));
        }
        audit_change(actor, &party_id, "identity_evidence_recorded", &after).await?;

        Ok(Recorded::Recorded(evidence_id))
    })
    .await
}

/// Projects a recorded party, from this tier or a device; `None` when applied or already held.
pub(crate) async fn apply_party(party: &Party, device_id: &str, office_id: &str) -> laravel::Result<Option<String>> {
    if find(&party.party_id).await?.is_some() {
        return Ok(None);
    }
    if let Some(refusal) = party_refusal(party).await? {
        return Ok(Some(refusal.into()));
    }

    let (id, party_type, name, now) = (
        &party.party_id,
        party.party_type.as_str(),
        party.name.trim(),
        laravel::now().timestamp(),
    );
    let (gender, nationality, national_id, registration_number) = (
        &party.gender,
        &party.nationality,
        &party.national_id,
        &party.registration_number,
    );
    db::query!(
        "INSERT INTO parties (id, party_type, name, gender, nationality, national_id, registration_number,
                              device_id, office_id, created_at)
         VALUES (CAST({id} AS uuid), {party_type}, {name}, {gender}, {nationality}, {national_id},
                 {registration_number}, {device_id}, {office_id}, {now})"
    )
    .insert()
    .await?;

    Ok(None)
}

pub(crate) async fn apply_membership(membership: &Membership, office_id: &str) -> laravel::Result<Option<String>> {
    if let Some(refusal) = membership_refusal(membership).await? {
        return Ok(Some(refusal.into()));
    }

    let (group, member, role, share, now) = (
        &membership.group_party_id,
        &membership.member_party_id,
        membership.role.as_str(),
        membership.share,
        laravel::now().timestamp(),
    );
    db::query!(
        "INSERT INTO group_members (group_party_id, member_party_id, role, share, office_id, created_at)
         VALUES (CAST({group} AS uuid), CAST({member} AS uuid), {role}, {share}, {office_id}, {now})
         ON CONFLICT (group_party_id, member_party_id, role) DO NOTHING"
    )
    .insert()
    .await?;

    Ok(None)
}

pub(crate) async fn apply_evidence(evidence: &IdentityEvidence, office_id: &str) -> laravel::Result<Option<String>> {
    if let Some(refusal) = evidence_refusal(evidence).await? {
        return Ok(Some(refusal.into()));
    }

    let (id, party_id, kind, now) = (
        &evidence.evidence_id,
        &evidence.party_id,
        evidence.kind.as_str(),
        laravel::now().timestamp(),
    );
    let (reference, witness_name, document_id) = (&evidence.reference, &evidence.witness_name, &evidence.document_id);
    db::query!(
        "INSERT INTO identity_evidence (id, party_id, kind, reference, witness_name, document_id, office_id, created_at)
         VALUES (CAST({id} AS uuid), CAST({party_id} AS uuid), {kind}, {reference}, {witness_name},
                 CAST({document_id} AS uuid), {office_id}, {now})
         ON CONFLICT (id) DO NOTHING"
    )
    .insert()
    .await?;

    Ok(None)
}

/// Parties whose name starts a word matching the term, or whose ID or registration number is the term.
pub async fn search(term: Option<&str>, party_type: Option<&str>) -> laravel::Result<Vec<Listed>> {
    let term = term.map(str::trim).filter(|term| !term.is_empty());
    let pattern = term.map(|term| format!("%{}%", term.to_lowercase().replace(['%', '_'], "")));

    let rows: Vec<PartyRow> = db::query!(
        "SELECT p.id::text AS id, p.party_type, p.name, p.gender, p.nationality::text AS nationality, p.national_id,
                p.registration_number, p.office_id,
                to_char(p.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                coalesce((SELECT jsonb_agg(jsonb_build_object('kind', e.kind, 'witness_name', e.witness_name))
                          FROM identity_evidence e WHERE e.party_id = p.id), '[]'::jsonb) AS evidence,
                (SELECT count(*) FROM group_members m
                 WHERE m.group_party_id = p.id AND m.role IN ('trustee', 'member')) AS member_count
         FROM parties p
         WHERE (CAST({term} AS text) IS NULL OR lower(p.name) LIKE {pattern}
                OR p.national_id = {term} OR p.registration_number = {term})
           AND (CAST({party_type} AS text) IS NULL OR p.party_type = {party_type})
         ORDER BY p.created_at DESC, p.id
         LIMIT {PAGE_SIZE}"
    )
    .select_as()
    .await?;

    Ok(rows.into_iter().map(listed).collect())
}

pub async fn find(party_id: &str) -> laravel::Result<Option<Listed>> {
    if laravel::str::Uuid::parse_str(party_id).is_err() {
        return Ok(None);
    }

    let row: Option<PartyRow> = db::query!(
        "SELECT p.id::text AS id, p.party_type, p.name, p.gender, p.nationality::text AS nationality, p.national_id,
                p.registration_number, p.office_id,
                to_char(p.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                coalesce((SELECT jsonb_agg(jsonb_build_object('kind', e.kind, 'witness_name', e.witness_name))
                          FROM identity_evidence e WHERE e.party_id = p.id), '[]'::jsonb) AS evidence,
                (SELECT count(*) FROM group_members m
                 WHERE m.group_party_id = p.id AND m.role IN ('trustee', 'member')) AS member_count
         FROM parties p WHERE p.id = CAST({party_id} AS uuid)"
    )
    .select_one_as()
    .await?;

    Ok(row.map(listed))
}

/// The ID of the party an officer named by its party ID, national ID or registration number.
pub async fn resolve(reference: &str) -> laravel::Result<Option<String>> {
    let reference = reference.trim();
    if laravel::str::Uuid::parse_str(reference).is_ok() {
        return Ok(find(reference).await?.map(|found| found.party.id));
    }

    db::query!(
        "SELECT id::text FROM parties WHERE national_id = {reference} OR registration_number = {reference}
         ORDER BY created_at LIMIT 1"
    )
    .scalar::<String>()
    .await
}

/// A group's members, or the groups a party belongs to.
pub async fn members(party_id: &str) -> laravel::Result<Vec<MemberRow>> {
    db::query!(
        "SELECT m.group_party_id::text AS group_party_id, g.name AS group_name,
                m.member_party_id::text AS member_party_id, p.name AS member_name, p.party_type AS member_type,
                m.role, m.share::float8 AS share,
                to_char(m.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
         FROM group_members m
         JOIN parties g ON g.id = m.group_party_id
         JOIN parties p ON p.id = m.member_party_id
         WHERE m.group_party_id = CAST({party_id} AS uuid) OR m.member_party_id = CAST({party_id} AS uuid)
         ORDER BY m.role DESC, m.created_at, m.id"
    )
    .select_as()
    .await
}

pub async fn evidence(party_id: &str) -> laravel::Result<Vec<EvidenceRow>> {
    db::query!(
        "SELECT id::text AS id, kind, reference, witness_name, document_id::text AS document_id,
                to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
         FROM identity_evidence WHERE party_id = CAST({party_id} AS uuid)
         ORDER BY created_at, id"
    )
    .select_as()
    .await
}

fn listed(party: PartyRow) -> Listed {
    let party_type = PartyType::parse(&party.party_type).expect("the table only holds known party types");
    let evidence: Vec<IdentityEvidence> = party
        .evidence
        .iter()
        .filter_map(|item| {
            Some(IdentityEvidence {
                evidence_id: String::new(),
                party_id: party.id.clone(),
                kind: IdentityKind::parse(&item.kind)?,
                reference: None,
                witness_name: item.witness_name.clone(),
                document_id: None,
            })
        })
        .collect();
    let domain = Party {
        party_id: party.id.clone(),
        party_type,
        name: party.name.clone(),
        gender: None,
        nationality: party.nationality.clone(),
        national_id: None,
        registration_number: None,
    };

    let standing = Standing {
        identity_proven: ladm_domain::identity_proven(party_type, &evidence),
        is_citizen: domain.is_citizen(),
        needs_trustees: party_type.is_group() && party.member_count == 0,
    };

    Listed { party, standing }
}

async fn party_refusal(party: &Party) -> laravel::Result<Option<&'static str>> {
    if laravel::str::Uuid::parse_str(&party.party_id).is_err() {
        return Ok(Some("a party is identified by a UUID"));
    }
    if party.name.trim().is_empty() {
        return Ok(Some("a party needs a name"));
    }
    let is_person = party.party_type == PartyType::Person;
    if !is_person && (party.gender.is_some() || party.national_id.is_some()) {
        return Ok(Some("only a person has a sex or a national ID"));
    }
    let has_nationality = matches!(
        party.party_type,
        PartyType::Person | PartyType::Company | PartyType::Association
    );
    if has_nationality && party.nationality.is_none() {
        return Ok(Some(
            "a person's nationality or a company's country of registration decides what it may hold",
        ));
    }
    if !has_nationality && party.nationality.is_some() {
        return Ok(Some(
            "communities, clans, families and government bodies have no nationality",
        ));
    }
    if party
        .gender
        .as_deref()
        .is_some_and(|gender| !["female", "male"].contains(&gender))
    {
        return Ok(Some("unknown sex"));
    }
    if party
        .nationality
        .as_deref()
        .is_some_and(|code| code.len() != 2 || !code.chars().all(|c| c.is_ascii_uppercase()))
    {
        return Ok(Some("nationality is a two-letter country code"));
    }

    if let Some(number) = &party.national_id {
        let taken = db::query!("SELECT 1 FROM parties WHERE national_id = {number}")
            .select_one()
            .await?
            .is_some();
        if taken {
            return Ok(Some("another party already holds this national ID"));
        }
    }

    Ok(None)
}

async fn membership_refusal(membership: &Membership) -> laravel::Result<Option<&'static str>> {
    let (Some(group), Some(member)) = (
        find(&membership.group_party_id).await?,
        find(&membership.member_party_id).await?,
    ) else {
        return Ok(Some("both the group and the member must be recorded parties"));
    };
    let group_type = PartyType::parse(&group.party.party_type).expect("known party type");

    if !group_type.is_group() {
        return Ok(Some("only a community, clan, family or association has members"));
    }
    if group.party.id == member.party.id {
        return Ok(Some("a group cannot be its own member"));
    }
    if membership.role == MemberRole::Trustee && member.party.party_type != PartyType::Person.as_str() {
        return Ok(Some("a trustee must be a person"));
    }

    if let Some(share) = membership.share {
        if !(share > 0.0 && share <= 1.0) {
            return Ok(Some("a share is more than nothing and at most the whole"));
        }
        let (group_id, member_id, role) = (&group.party.id, &member.party.id, membership.role.as_str());
        let held = db::query!(
            "SELECT coalesce(sum(share), 0)::float8 FROM group_members
             WHERE group_party_id = CAST({group_id} AS uuid)
               AND NOT (member_party_id = CAST({member_id} AS uuid) AND role = {role})"
        )
        .scalar::<f64>()
        .await?
        .unwrap_or(0.0);
        if held + share > 1.0 + 1e-9 {
            return Ok(Some("the group's shares would add up to more than the whole"));
        }
    }

    Ok(None)
}

async fn evidence_refusal(evidence: &IdentityEvidence) -> laravel::Result<Option<&'static str>> {
    if laravel::str::Uuid::parse_str(&evidence.evidence_id).is_err() {
        return Ok(Some("evidence is identified by a UUID"));
    }
    if evidence
        .document_id
        .as_deref()
        .is_some_and(|id| laravel::str::Uuid::parse_str(id).is_err())
    {
        return Ok(Some("unknown document"));
    }
    let Some(party) = find(&evidence.party_id).await? else {
        return Ok(Some("there is no such party"));
    };
    if let Some(missing) = evidence.missing() {
        return Ok(Some(missing));
    }

    let is_person = party.party.party_type == PartyType::Person.as_str();
    let fits = match evidence.kind {
        IdentityKind::NationalId | IdentityKind::Passport | IdentityKind::WitnessStatement => is_person,
        IdentityKind::RegistrationCertificate => !is_person,
    };

    Ok((!fits)
        .then_some("a person proves identity by ID, passport or witnesses, and a body by its registration certificate"))
}

async fn audit_change(actor: &Actor, party_id: &str, action: &str, after: &serde_json::Value) -> laravel::Result<()> {
    audit::record(
        actor,
        Change {
            entity_type: "party",
            entity_id: party_id,
            action,
            before: None,
            after: Some(after),
            reason: None,
        },
    )
    .await
}
