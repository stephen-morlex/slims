//! Rules from the Land Act, 2009 whose numbers come from regulation (s.101), so they live in data, not code.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

mod guards;
pub mod terms;
pub use guards::*;

pub const SQUARE_METRES_PER_FEDDAN: f64 = 4_200.83;

/// One dated version of the regulation parameters the rules read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Thresholds {
    /// Above this area an allocation or community lease needs Ministry approval (s.15, s.27).
    pub ministry_approval_feddans: f64,
    /// Overlaps up to this area are treated as survey noise rather than a conflict.
    pub overlap_tolerance_m2: f64,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            ministry_approval_feddans: 250.0,
            overlap_tolerance_m2: 5.0,
        }
    }
}

impl Thresholds {
    pub fn needs_ministry_approval(&self, area_feddans: f64) -> bool {
        area_feddans > self.ministry_approval_feddans
    }

    pub fn is_overlap_conflict(&self, overlap_m2: f64) -> bool {
        overlap_m2 > self.overlap_tolerance_m2
    }
}

/// A regulation parameter a rule set may set, with the range a published value must fall in.
pub struct Parameter {
    pub key: &'static str,
    pub min: f64,
    pub max: f64,
}

pub const PARAMETERS: &[Parameter] = &[
    Parameter {
        key: "ministry_approval_feddans",
        min: 1.0,
        max: 100_000.0,
    },
    Parameter {
        key: "overlap_tolerance_m2",
        min: 0.0,
        max: 1_000.0,
    },
    Parameter {
        key: "parcel_lock_minutes",
        min: 1.0,
        max: 10_080.0,
    },
    Parameter {
        key: "dormant_account_days",
        min: 1.0,
        max: 365.0,
    },
    Parameter {
        key: "deadline_reminder_days",
        min: 1.0,
        max: 60.0,
    },
    Parameter {
        key: "deadline_escalation_days",
        min: 1.0,
        max: 90.0,
    },
    Parameter {
        key: "period_public_display_days",
        min: 1.0,
        max: 365.0,
    },
    Parameter {
        key: "period_consultation_notice_days",
        min: 1.0,
        max: 90.0,
    },
    Parameter {
        key: "period_allocation_notice_days",
        min: 1.0,
        max: 365.0,
    },
    Parameter {
        key: "period_occupant_notice_days",
        min: 1.0,
        max: 365.0,
    },
    Parameter {
        key: "period_written_notice_months",
        min: 1.0,
        max: 60.0,
    },
    Parameter {
        key: "period_lease_remedy_days",
        min: 1.0,
        max: 365.0,
    },
    Parameter {
        key: "period_appeal_months",
        min: 1.0,
        max: 60.0,
    },
    Parameter {
        key: "period_irregular_allocation_months",
        min: 1.0,
        max: 60.0,
    },
    Parameter {
        key: "period_compensation_payment_days",
        min: 1.0,
        max: 365.0,
    },
];

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ParameterError {
    #[error("`{0}` is not a rule parameter")]
    Unknown(String),
    #[error("`{key}` must be between {min} and {max}")]
    OutOfRange { key: String, min: f64, max: f64 },
    #[error("`{0}` is missing")]
    Missing(&'static str),
}

/// One published, dated version of every regulation parameter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuleSet {
    pub version: u32,
    pub values: BTreeMap<String, f64>,
}

impl RuleSet {
    /// Checks a proposed set of values: every parameter present, none unknown, each within range.
    pub fn validate(values: &BTreeMap<String, f64>) -> Result<(), ParameterError> {
        for (key, value) in values {
            let parameter = PARAMETERS
                .iter()
                .find(|parameter| parameter.key == key)
                .ok_or_else(|| ParameterError::Unknown(key.clone()))?;

            if !(parameter.min..=parameter.max).contains(value) {
                return Err(ParameterError::OutOfRange {
                    key: key.clone(),
                    min: parameter.min,
                    max: parameter.max,
                });
            }
        }

        match PARAMETERS.iter().find(|parameter| !values.contains_key(parameter.key)) {
            Some(missing) => Err(ParameterError::Missing(missing.key)),
            None => Ok(()),
        }
    }

    pub fn thresholds(&self) -> Thresholds {
        let defaults = Thresholds::default();

        Thresholds {
            ministry_approval_feddans: self
                .get("ministry_approval_feddans")
                .unwrap_or(defaults.ministry_approval_feddans),
            overlap_tolerance_m2: self
                .get("overlap_tolerance_m2")
                .unwrap_or(defaults.overlap_tolerance_m2),
        }
    }

    pub fn parcel_lock_minutes(&self) -> i32 {
        self.get("parcel_lock_minutes").unwrap_or(60.0) as i32
    }

    pub fn dormant_account_days(&self) -> i32 {
        self.get("dormant_account_days").unwrap_or(60.0) as i32
    }

    pub fn deadline_reminder_days(&self) -> i32 {
        self.get("deadline_reminder_days").unwrap_or(3.0) as i32
    }

    pub fn deadline_escalation_days(&self) -> i32 {
        self.get("deadline_escalation_days").unwrap_or(7.0) as i32
    }

    /// A whole-number period length such as `period_appeal_months`, if this rule set sets it.
    pub fn period(&self, key: &str) -> Option<i32> {
        self.get(key).map(|value| value as i32)
    }

    fn get(&self, key: &str) -> Option<f64> {
        self.values.get(key).copied()
    }
}

pub fn feddans(square_metres: f64) -> f64 {
    square_metres / SQUARE_METRES_PER_FEDDAN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocations_above_250_feddans_go_to_the_ministry() {
        let thresholds = Thresholds::default();

        assert!(!thresholds.needs_ministry_approval(250.0));
        assert!(thresholds.needs_ministry_approval(250.1));
    }

    #[test]
    fn small_overlaps_are_survey_noise() {
        let thresholds = Thresholds::default();

        assert!(!thresholds.is_overlap_conflict(4.9));
        assert!(thresholds.is_overlap_conflict(5.1));
    }

    fn starting_values() -> BTreeMap<String, f64> {
        PARAMETERS
            .iter()
            .map(|parameter| (parameter.key.to_string(), parameter.min))
            .collect()
    }

    #[test]
    fn a_complete_rule_set_in_range_is_valid() {
        assert_eq!(RuleSet::validate(&starting_values()), Ok(()));
    }

    #[test]
    fn unknown_missing_and_out_of_range_parameters_are_refused() {
        let mut unknown = starting_values();
        unknown.insert("free_land".into(), 1.0);
        let mut missing = starting_values();
        missing.remove("parcel_lock_minutes");
        let mut out_of_range = starting_values();
        out_of_range.insert("dormant_account_days".into(), 0.0);

        assert_eq!(
            RuleSet::validate(&unknown),
            Err(ParameterError::Unknown("free_land".into()))
        );
        assert_eq!(
            RuleSet::validate(&missing),
            Err(ParameterError::Missing("parcel_lock_minutes"))
        );
        assert!(matches!(
            RuleSet::validate(&out_of_range),
            Err(ParameterError::OutOfRange { .. })
        ));
    }

    #[test]
    fn a_rule_set_supplies_the_thresholds() {
        let mut values = starting_values();
        values.insert("ministry_approval_feddans".into(), 100.0);
        let rules = RuleSet { version: 2, values };

        assert!(rules.thresholds().needs_ministry_approval(150.0));
    }

    #[test]
    fn converts_square_metres_to_feddans() {
        assert!((feddans(4_200.83) - 1.0).abs() < 1e-9);
    }
}
