//! Parties (B4.2): the people, groups and bodies that hold rights, and the evidence of who they are.

use serde::{Deserialize, Serialize};

/// The country code of a South Sudanese national; anyone else may hold land only by lease (BR-PAR-02).
pub const SOUTH_SUDAN: &str = "SS";

/// The kinds of party the Act recognises (BR-PAR-01, s.11, s.58).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartyType {
    Person,
    Community,
    Clan,
    Family,
    Association,
    Company,
    GovernmentBody,
}

impl PartyType {
    pub const ALL: [Self; 7] = [
        Self::Person,
        Self::Community,
        Self::Clan,
        Self::Family,
        Self::Association,
        Self::Company,
        Self::GovernmentBody,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Community => "community",
            Self::Clan => "clan",
            Self::Family => "family",
            Self::Association => "association",
            Self::Company => "company",
            Self::GovernmentBody => "government_body",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }

    /// Groups hold land through named trustees or members (BR-PAR-03).
    pub fn is_group(self) -> bool {
        matches!(self, Self::Community | Self::Clan | Self::Family | Self::Association)
    }
}

/// A party as captured at a desk or on a tablet. Sex is recorded for statistics only and never
/// feeds an eligibility rule (BR-GEN-06).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Party {
    pub party_id: String,
    pub party_type: PartyType,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gender: Option<String>,
    /// ISO 3166 alpha-2 code: a person's nationality or a company's country of registration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nationality: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub national_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registration_number: Option<String>,
}

impl Party {
    /// Communities, clans, families and government bodies are South Sudanese by nature.
    pub fn is_citizen(&self) -> bool {
        match self.party_type {
            PartyType::Person | PartyType::Company | PartyType::Association => {
                self.nationality.as_deref() == Some(SOUTH_SUDAN)
            }
            _ => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemberRole {
    Trustee,
    Member,
    Heir,
}

impl MemberRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trustee => "trustee",
            Self::Member => "member",
            Self::Heir => "heir",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [Self::Trustee, Self::Member, Self::Heir]
            .into_iter()
            .find(|role| role.as_str() == value)
    }
}

/// A party's place in a group: a trustee holding in trust under s.58, a member or an heir.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Membership {
    pub group_party_id: String,
    pub member_party_id: String,
    pub role: MemberRole,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityKind {
    NationalId,
    Passport,
    WitnessStatement,
    RegistrationCertificate,
}

impl IdentityKind {
    pub const ALL: [Self; 4] = [
        Self::NationalId,
        Self::Passport,
        Self::WitnessStatement,
        Self::RegistrationCertificate,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::NationalId => "national_id",
            Self::Passport => "passport",
            Self::WitnessStatement => "witness_statement",
            Self::RegistrationCertificate => "registration_certificate",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }
}

/// One piece of evidence of a party's identity, usually backed by a stored document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IdentityEvidence {
    pub evidence_id: String,
    pub party_id: String,
    pub kind: IdentityKind,
    /// The ID, passport or registration number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub witness_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_id: Option<String>,
}

impl IdentityEvidence {
    /// What the evidence of this kind must carry, if anything is missing.
    pub fn missing(&self) -> Option<&'static str> {
        let blank = |value: &Option<String>| value.as_deref().is_none_or(|value| value.trim().is_empty());

        match self.kind {
            IdentityKind::WitnessStatement if blank(&self.witness_name) => {
                Some("a witness statement names its witness")
            }
            IdentityKind::WitnessStatement if blank(&self.document_id) => {
                Some("a witness statement is backed by the signed or recorded statement")
            }
            IdentityKind::NationalId | IdentityKind::Passport | IdentityKind::RegistrationCertificate
                if blank(&self.reference) =>
            {
                Some("this evidence needs its document number")
            }
            _ => None,
        }
    }
}

/// Whether a party's identity is proven (BR-PAR-05): a person by a national ID or passport, or
/// where none exists by statements from two different witnesses; a company, association or
/// government body by its registration certificate. Customary groups are known through their
/// trustees instead (BR-PAR-03).
pub fn identity_proven(party_type: PartyType, evidence: &[IdentityEvidence]) -> bool {
    let has = |kind: IdentityKind| evidence.iter().any(|item| item.kind == kind);

    match party_type {
        PartyType::Person => {
            let mut witnesses: Vec<String> = evidence
                .iter()
                .filter(|item| item.kind == IdentityKind::WitnessStatement)
                .filter_map(|item| item.witness_name.as_deref())
                .map(|name| name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase())
                .collect();
            witnesses.sort();
            witnesses.dedup();

            has(IdentityKind::NationalId) || has(IdentityKind::Passport) || witnesses.len() >= 2
        }
        PartyType::Company | PartyType::GovernmentBody | PartyType::Association => {
            has(IdentityKind::RegistrationCertificate)
        }
        PartyType::Community | PartyType::Clan | PartyType::Family => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn witness(name: &str) -> IdentityEvidence {
        IdentityEvidence {
            evidence_id: name.into(),
            party_id: "p1".into(),
            kind: IdentityKind::WitnessStatement,
            reference: None,
            witness_name: Some(name.into()),
            document_id: Some("d1".into()),
        }
    }

    #[test]
    fn a_person_without_an_id_needs_two_different_witnesses() {
        assert!(!identity_proven(PartyType::Person, &[witness("Ladu Wani")]));
        assert!(!identity_proven(
            PartyType::Person,
            &[witness("Ladu Wani"), witness("  ladu   WANI ")]
        ));
        assert!(identity_proven(
            PartyType::Person,
            &[witness("Ladu Wani"), witness("Achol Deng")]
        ));
    }

    #[test]
    fn a_national_id_proves_a_person_but_not_a_company() {
        let id = IdentityEvidence {
            kind: IdentityKind::NationalId,
            reference: Some("SS-1234".into()),
            witness_name: None,
            document_id: None,
            ..witness("x")
        };

        assert!(identity_proven(PartyType::Person, std::slice::from_ref(&id)));
        assert!(!identity_proven(PartyType::Company, &[id]));
    }

    #[test]
    fn a_witness_statement_needs_its_witness_and_statement() {
        let mut statement = witness("Ladu Wani");
        assert_eq!(statement.missing(), None);

        statement.document_id = None;
        assert!(statement.missing().is_some());
    }

    #[test]
    fn only_south_sudanese_persons_and_companies_are_citizens() {
        let mut party = Party {
            party_id: "p1".into(),
            party_type: PartyType::Person,
            name: "Achol Deng".into(),
            gender: Some("female".into()),
            nationality: Some("UG".into()),
            national_id: None,
            registration_number: None,
        };
        assert!(!party.is_citizen());

        party.nationality = Some(SOUTH_SUDAN.into());
        assert!(party.is_citizen());

        party.party_type = PartyType::Community;
        party.nationality = None;
        assert!(party.is_citizen());
    }
}
