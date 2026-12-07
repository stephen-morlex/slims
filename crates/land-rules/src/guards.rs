//! Step guards (B5.2): the land-rules checks a case step must pass before it closes. A case type names
//! its guards in data; the registry here maps each name to the rule it applies.

use serde::Serialize;

use crate::{Thresholds, feddans};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Guard {
    /// Above the rule set's ceiling, an allocation needs Ministry approval (s.15, s.27).
    AreaThreshold,
    /// A first registration or allocation finds no live ownership-class right on the parcel (BR-REG-01).
    NoLiveOwnership,
    /// A transfer finds exactly one live ownership-class right to move (BR-REG-01).
    OneLiveOwnership,
    /// The officer closing this step did not close the step before it (BR-GEN-03).
    TwoPerson,
    /// No officer who worked the case has declared a conflict of interest on it (BR-GEN-04).
    NoConflictDeclared,
    /// The parcel is not held for the Payam Land Council over a protected layer (BR-CAD-05).
    ProtectedLayerClear,
    /// The community was consulted and the record closed: notice, attendance, minutes, marks and
    /// answered objections (s.41, BR-ALC-02).
    ConsultationHeld,
}

pub const GUARDS: [Guard; 7] = [
    Guard::AreaThreshold,
    Guard::NoLiveOwnership,
    Guard::OneLiveOwnership,
    Guard::TwoPerson,
    Guard::NoConflictDeclared,
    Guard::ProtectedLayerClear,
    Guard::ConsultationHeld,
];

/// What the application knows about a case when one of its steps is to close. Parcel facts are absent
/// when the case names no parcel.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Facts {
    pub parcel_area_m2: Option<f64>,
    pub live_ownership_rights: Option<u32>,
    pub open_protected_conflicts: Option<u32>,
    pub officer_id: u64,
    pub previous_officer_id: Option<u64>,
    pub conflicted_officers: u32,
    pub closed_consultations: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Outcome {
    pub guard: Guard,
    pub passed: bool,
    pub reason: Option<String>,
}

const NO_PARCEL: &str = "the case names no parcel";

impl Guard {
    pub fn name(self) -> &'static str {
        match self {
            Guard::AreaThreshold => "area_threshold",
            Guard::NoLiveOwnership => "no_live_ownership",
            Guard::OneLiveOwnership => "one_live_ownership",
            Guard::TwoPerson => "two_person",
            Guard::NoConflictDeclared => "no_conflict_declared",
            Guard::ProtectedLayerClear => "protected_layer_clear",
            Guard::ConsultationHeld => "consultation_held",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        GUARDS.into_iter().find(|guard| guard.name() == name)
    }

    pub fn check(self, facts: &Facts, thresholds: &Thresholds) -> Outcome {
        let failure = match self {
            Guard::AreaThreshold => match facts.parcel_area_m2 {
                None => Some(NO_PARCEL.to_string()),
                Some(area) if thresholds.needs_ministry_approval(feddans(area)) => Some(format!(
                    "the parcel is over {} feddans and needs Ministry approval",
                    thresholds.ministry_approval_feddans
                )),
                Some(_) => None,
            },
            Guard::NoLiveOwnership => match facts.live_ownership_rights {
                None => Some(NO_PARCEL.to_string()),
                Some(0) => None,
                Some(_) => Some("the parcel already has a live ownership right".into()),
            },
            Guard::OneLiveOwnership => match facts.live_ownership_rights {
                None => Some(NO_PARCEL.to_string()),
                Some(1) => None,
                Some(0) => Some("the parcel has no live ownership right to transfer".into()),
                Some(_) => Some("the parcel holds more than one live ownership right".into()),
            },
            Guard::TwoPerson => (facts.previous_officer_id == Some(facts.officer_id))
                .then(|| "a second officer must close this step".into()),
            Guard::NoConflictDeclared => (facts.conflicted_officers > 0)
                .then(|| "an officer who worked this case has declared a conflict of interest".into()),
            Guard::ProtectedLayerClear => match facts.open_protected_conflicts {
                None => Some(NO_PARCEL.to_string()),
                Some(count) if count > 0 => Some("the parcel is held for the Payam Land Council".into()),
                Some(_) => None,
            },
            Guard::ConsultationHeld => (facts.closed_consultations == 0)
                .then(|| "the community has not been consulted, or the consultation record is not closed".into()),
        };

        Outcome {
            guard: self,
            passed: failure.is_none(),
            reason: failure,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            parcel_area_m2: Some(10_000.0),
            live_ownership_rights: Some(1),
            open_protected_conflicts: Some(0),
            officer_id: 7,
            previous_officer_id: Some(3),
            conflicted_officers: 0,
            closed_consultations: 1,
        }
    }

    #[test]
    fn every_guard_passes_on_a_clean_case() {
        let thresholds = Thresholds::default();

        let unowned = Facts {
            live_ownership_rights: Some(0),
            ..facts()
        };

        assert!(
            GUARDS
                .iter()
                .filter(|guard| **guard != Guard::NoLiveOwnership)
                .all(|guard| guard.check(&facts(), &thresholds).passed)
        );
        assert!(Guard::NoLiveOwnership.check(&unowned, &thresholds).passed);
    }

    #[test]
    fn registration_needs_an_unowned_parcel_and_transfer_an_owned_one() {
        let thresholds = Thresholds::default();
        let owners = |count| Facts {
            live_ownership_rights: Some(count),
            ..facts()
        };

        assert!(!Guard::NoLiveOwnership.check(&owners(1), &thresholds).passed);
        assert!(!Guard::OneLiveOwnership.check(&owners(0), &thresholds).passed);
        assert!(!Guard::OneLiveOwnership.check(&owners(2), &thresholds).passed);
    }

    #[test]
    fn guards_are_found_by_name() {
        assert!(GUARDS.iter().all(|guard| Guard::named(guard.name()) == Some(*guard)));
        assert_eq!(Guard::named("free_land"), None);
    }

    #[test]
    fn parcel_guards_fail_without_a_parcel() {
        let facts = Facts {
            parcel_area_m2: None,
            live_ownership_rights: None,
            open_protected_conflicts: None,
            ..facts()
        };
        let thresholds = Thresholds::default();

        for guard in [
            Guard::AreaThreshold,
            Guard::NoLiveOwnership,
            Guard::OneLiveOwnership,
            Guard::ProtectedLayerClear,
        ] {
            assert_eq!(guard.check(&facts, &thresholds).reason.as_deref(), Some(NO_PARCEL));
        }
    }

    #[test]
    fn each_guard_fails_on_its_own_rule() {
        let thresholds = Thresholds::default();
        let cases = [
            (
                Guard::AreaThreshold,
                Facts {
                    parcel_area_m2: Some(251.0 * 4_200.83),
                    ..facts()
                },
            ),
            (
                Guard::OneLiveOwnership,
                Facts {
                    live_ownership_rights: Some(2),
                    ..facts()
                },
            ),
            (
                Guard::TwoPerson,
                Facts {
                    previous_officer_id: Some(7),
                    ..facts()
                },
            ),
            (
                Guard::NoConflictDeclared,
                Facts {
                    conflicted_officers: 1,
                    ..facts()
                },
            ),
            (
                Guard::ProtectedLayerClear,
                Facts {
                    open_protected_conflicts: Some(1),
                    ..facts()
                },
            ),
            (
                Guard::ConsultationHeld,
                Facts {
                    closed_consultations: 0,
                    ..facts()
                },
            ),
        ];

        for (guard, facts) in cases {
            assert!(!guard.check(&facts, &thresholds).passed, "{}", guard.name());
        }
    }
}
