//! Land Administration Domain Model (ISO 19152) types shared by the server and the field app.
//!
//! Keep this crate free of framework types so the Tauri field app can use it unchanged.

use serde::{Deserialize, Serialize};

mod parties;
pub use parties::*;
mod zoning;
pub use zoning::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LandClass {
    Public,
    Community,
    Private,
}

impl LandClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Community => "community",
            Self::Private => "private",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurveyMethod {
    Sketch,
    HandheldGps,
    Imagery,
    Precise,
}

impl SurveyMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sketch => "sketch",
            Self::HandheldGps => "handheld_gps",
            Self::Imagery => "imagery",
            Self::Precise => "precise",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "sketch" => Some(Self::Sketch),
            "handheld_gps" => Some(Self::HandheldGps),
            "imagery" => Some(Self::Imagery),
            "precise" => Some(Self::Precise),
            _ => None,
        }
    }

    /// How trustworthy the method is: a sketch, then GPS or imagery tracing, then a precise survey.
    /// A boundary is upgraded to an equal or better method, never downgraded (BR-CAD-07).
    pub fn rank(self) -> u8 {
        match self {
            Self::Sketch => 0,
            Self::HandheldGps | Self::Imagery => 1,
            Self::Precise => 2,
        }
    }
}

/// A spatial unit as captured in the field, with its boundary as WGS84 well-known text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Parcel {
    pub parcel_id: String,
    pub land_class: LandClass,
    pub survey_method: SurveyMethod,
    pub boundary_wkt: String,
    pub county: String,
    pub payam: String,
    /// The boundary's horizontal accuracy in metres, when the method reports one (BR-CAD-02).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accuracy_m: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RightType {
    CustomaryOwnership,
    Freehold,
    Lease,
    Sublease,
    Usufruct,
    Easement,
    Mortgage,
    Caveat,
}

impl RightType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CustomaryOwnership => "customary_ownership",
            Self::Freehold => "freehold",
            Self::Lease => "lease",
            Self::Sublease => "sublease",
            Self::Usufruct => "usufruct",
            Self::Easement => "easement",
            Self::Mortgage => "mortgage",
            Self::Caveat => "caveat",
        }
    }

    /// Ownership-class rights are the ones a parcel may hold only one of at a time (s.53).
    pub fn is_ownership_class(self) -> bool {
        matches!(self, Self::CustomaryOwnership | Self::Freehold)
    }
}

/// A right, restriction or responsibility granted to a party over a parcel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RightGrant {
    pub rrr_id: String,
    pub parcel_id: String,
    pub party_ref: String,
    pub right_type: RightType,
    #[serde(default, skip_serializing_if = "Terms::is_empty")]
    pub terms: Terms,
}

/// The terms of a right beyond ownership (B4.5): its dates, rent, the right it hangs from (a
/// sublease's head lease, or the right a mortgage encumbers) and a caveat's reason. Absent from
/// events recorded before B4.5, so their hashes do not change.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Terms {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_on: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_on: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annual_rent: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_rrr_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl Terms {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Whether an officer's jurisdiction covers an administrative unit (BR-GEN-05).
///
/// Units are dotted paths from state down to boma (`ces.juba.kator.gudele`); a jurisdiction of
/// `None` is national and covers every unit.
pub fn jurisdiction_covers(jurisdiction: Option<&str>, unit_path: &str) -> bool {
    match jurisdiction {
        None => true,
        Some(scope) => unit_path == scope || unit_path.strip_prefix(scope).is_some_and(|rest| rest.starts_with('.')),
    }
}

/// What an application asks the land administration to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApplicationKind {
    Registration,
    Allocation,
    Lease,
    Transfer,
    BuildingPermit,
    Investment,
}

/// A land application as lodged at a counter or in the field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Application {
    pub application_id: String,
    pub kind: ApplicationKind,
    pub applicant_ref: String,
    pub parcel_id: Option<String>,
    pub unit_path: String,
}

/// A boundary survey of an existing parcel, which may refine its recorded geometry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Survey {
    pub survey_id: String,
    pub parcel_id: String,
    pub survey_method: SurveyMethod,
    pub boundary_wkt: String,
    pub surveyor_ref: String,
    /// The new boundary's horizontal accuracy in metres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accuracy_m: Option<f64>,
    /// Why the geometry changes, such as "GPS walk replaces sketch" (BR-CAD-07).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsultationOutcome {
    Agreed,
    Objected,
    Adjourned,
}

/// A community consultation meeting (s.63), with the hash of its signed minutes when captured.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Consultation {
    pub consultation_id: String,
    pub parcel_id: String,
    pub community_ref: String,
    pub attendees: u32,
    pub outcome: ConsultationOutcome,
    pub minutes_sha256: Option<String>,
}

/// A site inspection, such as a boundary walk or a compliance visit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inspection {
    pub inspection_id: String,
    pub parcel_id: String,
    pub inspector_ref: String,
    pub findings: String,
}

/// A stored document or recording linked to a record; the bytes travel separately and are
/// matched by their SHA-256.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocumentLink {
    pub document_id: String,
    pub sha256: String,
    pub doc_type: String,
    pub entity_type: String,
    pub entity_id: String,
}

/// A transfer of an existing right to another party, which ends the old right and starts a new one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transfer {
    pub rrr_id: String,
    pub parcel_id: String,
    pub new_rrr_id: String,
    pub to_party_ref: String,
}

/// The end of a right, with the reason recorded on the register.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cancellation {
    pub rrr_id: String,
    pub parcel_id: String,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestrictionKind {
    Caveat,
    Mortgage,
    CourtOrder,
}

/// A restriction placed on a parcel's register, such as a caveat or a court order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Restriction {
    pub rrr_id: String,
    pub parcel_id: String,
    pub kind: RestrictionKind,
    pub party_ref: String,
    #[serde(default, skip_serializing_if = "Terms::is_empty")]
    pub terms: Terms,
}

/// A land dispute opened over a parcel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dispute {
    pub dispute_id: String,
    pub parcel_id: String,
    pub claimant_ref: String,
    pub summary: String,
}

/// The outcome of a dispute, by mediation, a land authority or a court.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisputeResolution {
    pub dispute_id: String,
    pub parcel_id: String,
    pub outcome: String,
}

/// An approved allocation of public or community land to a party.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Allocation {
    pub allocation_id: String,
    pub parcel_id: String,
    pub party_ref: String,
    pub decision_id: String,
}

/// A permit issued on a parcel, such as a building or change-of-use permit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Permit {
    pub permit_id: String,
    pub parcel_id: String,
    pub permit_type: String,
    pub valid_until: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    Tablet,
    Relay,
}

impl DeviceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tablet => "tablet",
            Self::Relay => "relay",
        }
    }
}

/// A device or relay trusted to sign bundles for an office.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Enrolment {
    pub device_id: String,
    pub office_id: String,
    pub kind: DeviceKind,
    pub public_key: String,
}

/// A lost or compromised device: envelopes it signs after `after_sequence` are refused (BR-SYN-09).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Revocation {
    pub device_id: String,
    pub after_sequence: u64,
    pub reason: String,
}

/// A device's new public key, sealed into its own chain under the old key; it signs every later envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyRotation {
    pub public_key: String,
}

/// A parcel lock issued by the state hub, as pushed down to relays and devices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LockGrant {
    pub lock_id: String,
    pub parcel_id: String,
    pub office_id: String,
    pub case_ref: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LockRelease {
    pub lock_id: String,
    pub parcel_id: String,
}

/// A published rule set version, as pushed down so every tier applies the same thresholds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuleSetPublication {
    pub version: u32,
    pub effective_from: String,
    pub gazette_ref: Option<String>,
    pub values: std::collections::BTreeMap<String, f64>,
}

/// A two-person decision taken at a higher tier, pushed down for the record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DecisionNotice {
    pub decision_id: String,
    pub kind: String,
    pub subject_type: String,
    pub subject_id: String,
    pub outcome: String,
    pub decided_at: String,
}

/// An event a lower tier forwarded that the upper tier refused, so the lower tier can flag its copy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpstreamRefusal {
    pub event_id: String,
    pub device_id: String,
    pub reason: String,
}

/// Everything a device or office can record, as an append-only event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LandEvent {
    // Cadastre and registry.
    ParcelRecorded(Parcel),
    SurveyRecorded(Survey),
    RightGranted(RightGrant),
    RightTransferred(Transfer),
    RightCancelled(Cancellation),
    RestrictionRegistered(Restriction),

    // Applications, consultation and allocation.
    ApplicationSubmitted(Application),
    ConsultationHeld(Consultation),
    InspectionRecorded(Inspection),
    AllocationApproved(Allocation),
    PermitIssued(Permit),

    // Disputes and evidence.
    DisputeOpened(Dispute),
    DisputeResolved(DisputeResolution),
    DocumentAttached(DocumentLink),

    // Parties.
    PartyRecorded(Party),
    PartyMemberAdded(Membership),
    IdentityEvidenceRecorded(IdentityEvidence),

    // Trust: enrolment, revocation and key rotation.
    DeviceEnrolled(Enrolment),
    DeviceRevoked(Revocation),
    KeyRotated(KeyRotation),

    // Pushed down from the state hub.
    LockGranted(LockGrant),
    LockReleased(LockRelease),
    RuleSetPublished(RuleSetPublication),
    ZoningPlanAdopted(ZoningPlanAdoption),
    DecisionRecorded(DecisionNotice),
    UpstreamRefused(UpstreamRefusal),
}

impl LandEvent {
    /// The record this event is about, as an entity type and ID for the audit log.
    pub fn subject(&self) -> (&'static str, &str) {
        match self {
            Self::ParcelRecorded(parcel) => ("parcel", &parcel.parcel_id),
            Self::SurveyRecorded(survey) => ("parcel", &survey.parcel_id),
            Self::RightGranted(grant) => ("parcel", &grant.parcel_id),
            Self::RightTransferred(transfer) => ("parcel", &transfer.parcel_id),
            Self::RightCancelled(cancellation) => ("parcel", &cancellation.parcel_id),
            Self::RestrictionRegistered(restriction) => ("parcel", &restriction.parcel_id),
            Self::ApplicationSubmitted(application) => ("application", &application.application_id),
            Self::ConsultationHeld(consultation) => ("parcel", &consultation.parcel_id),
            Self::InspectionRecorded(inspection) => ("parcel", &inspection.parcel_id),
            Self::AllocationApproved(allocation) => ("parcel", &allocation.parcel_id),
            Self::PermitIssued(permit) => ("parcel", &permit.parcel_id),
            Self::DisputeOpened(dispute) => ("dispute", &dispute.dispute_id),
            Self::DisputeResolved(resolution) => ("dispute", &resolution.dispute_id),
            Self::DocumentAttached(link) => ("document", &link.document_id),
            Self::PartyRecorded(party) => ("party", &party.party_id),
            Self::PartyMemberAdded(membership) => ("party", &membership.group_party_id),
            Self::IdentityEvidenceRecorded(evidence) => ("party", &evidence.party_id),
            Self::DeviceEnrolled(enrolment) => ("device", &enrolment.device_id),
            Self::DeviceRevoked(revocation) => ("device", &revocation.device_id),
            Self::KeyRotated(rotation) => ("device_key", &rotation.public_key),
            Self::LockGranted(lock) => ("parcel", &lock.parcel_id),
            Self::LockReleased(release) => ("parcel", &release.parcel_id),
            Self::RuleSetPublished(_) => ("rule_set", "current"),
            Self::ZoningPlanAdopted(plan) => ("zoning_plan", &plan.plan_id),
            Self::DecisionRecorded(decision) => ("decision", &decision.decision_id),
            Self::UpstreamRefused(refusal) => ("sync_event", &refusal.event_id),
        }
    }

    /// The parcel this event changes, if any.
    pub fn parcel_id(&self) -> Option<&str> {
        match self.subject() {
            ("parcel", id) => Some(id),
            _ => None,
        }
    }

    /// Rights-changing events need a parcel lock from the authoritative tier; the rest are
    /// accepted offline (BR-SYN-01, BR-SYN-02).
    pub fn is_rights_changing(&self) -> bool {
        matches!(
            self,
            Self::RightGranted(_)
                | Self::RightTransferred(_)
                | Self::RightCancelled(_)
                | Self::RestrictionRegistered(_)
                | Self::AllocationApproved(_)
        )
    }

    /// Events only a higher tier may issue; a device that seals one is refused.
    pub fn is_downstream_only(&self) -> bool {
        matches!(
            self,
            Self::LockGranted(_)
                | Self::LockReleased(_)
                | Self::RuleSetPublished(_)
                | Self::ZoningPlanAdopted(_)
                | Self::DecisionRecorded(_)
                | Self::UpstreamRefused(_)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_rights_grants_need_a_parcel_lock() {
        let parcel = LandEvent::ParcelRecorded(Parcel {
            parcel_id: "p1".into(),
            land_class: LandClass::Community,
            survey_method: SurveyMethod::HandheldGps,
            boundary_wkt: "POLYGON((0 0,1 0,1 1,0 1,0 0))".into(),
            county: "Juba".into(),
            payam: "Kator".into(),
            accuracy_m: None,
        });
        let grant = LandEvent::RightGranted(RightGrant {
            rrr_id: "r1".into(),
            parcel_id: "p1".into(),
            party_ref: "party-1".into(),
            right_type: RightType::Lease,
            terms: Default::default(),
        });

        assert!(!parcel.is_rights_changing());
        assert!(grant.is_rights_changing());
        assert_eq!(grant.parcel_id(), Some("p1"));
    }

    #[test]
    fn transfers_cancellations_restrictions_and_allocations_need_a_lock() {
        let transfer = LandEvent::RightTransferred(Transfer {
            rrr_id: "r1".into(),
            parcel_id: "p1".into(),
            new_rrr_id: "r2".into(),
            to_party_ref: "party-2".into(),
        });
        let consultation = LandEvent::ConsultationHeld(Consultation {
            consultation_id: "c1".into(),
            parcel_id: "p1".into(),
            community_ref: "gemmaiza".into(),
            attendees: 40,
            outcome: ConsultationOutcome::Agreed,
            minutes_sha256: None,
        });

        assert!(transfer.is_rights_changing());
        assert!(!consultation.is_rights_changing());
        assert_eq!(consultation.parcel_id(), Some("p1"));
    }

    #[test]
    fn locks_and_rule_sets_only_flow_down() {
        let lock = LandEvent::LockGranted(LockGrant {
            lock_id: "l1".into(),
            parcel_id: "p1".into(),
            office_id: "juba".into(),
            case_ref: "REG-1".into(),
            expires_at: "2026-12-04T12:00:00Z".into(),
        });
        let dispute = LandEvent::DisputeOpened(Dispute {
            dispute_id: "d1".into(),
            parcel_id: "p1".into(),
            claimant_ref: "party-3".into(),
            summary: "Boundary".into(),
        });

        assert!(lock.is_downstream_only());
        assert!(!dispute.is_downstream_only());
        assert_eq!(dispute.parcel_id(), None);
        assert_eq!(dispute.subject(), ("dispute", "d1"));
    }

    #[test]
    fn a_county_jurisdiction_covers_its_payams_but_not_its_neighbours() {
        assert!(jurisdiction_covers(Some("ces.juba"), "ces.juba"));
        assert!(jurisdiction_covers(Some("ces.juba"), "ces.juba.kator"));
        assert!(!jurisdiction_covers(Some("ces.juba"), "ces.jubaland"));
        assert!(!jurisdiction_covers(Some("ces.juba.kator"), "ces.juba"));
        assert!(jurisdiction_covers(None, "wes.yambio"));
    }

    #[test]
    fn events_serialize_with_a_type_tag() {
        let grant = LandEvent::RightGranted(RightGrant {
            rrr_id: "r1".into(),
            parcel_id: "p1".into(),
            party_ref: "party-1".into(),
            right_type: RightType::CustomaryOwnership,
            terms: Default::default(),
        });

        let json = serde_json::to_string(&grant).unwrap();

        assert!(json.contains("\"type\":\"right_granted\""));
        assert!(json.contains("\"right_type\":\"customary_ownership\""));
    }
}
