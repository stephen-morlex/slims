//! Term rules for rights beyond ownership (B4.5): leases, subleases, usufructs, easements, mortgages
//! and caveats (s.17 to s.38, s.91 to s.99).

use std::fmt;

/// A lease runs at most 99 years (BR-LSE-01).
pub const MAX_LEASE_YEARS: i32 = 99;
/// A sublease of a usufruct runs at most 3 years (BR-LSE-09).
pub const MAX_USUFRUCT_SUBLEASE_YEARS: i32 = 3;

/// A calendar day, read from `YYYY-MM-DD`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Day {
    pub fn parse(value: &str) -> Option<Self> {
        let mut parts = value.trim().splitn(3, '-');
        let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
        if year.len() != 4 || month.len() != 2 || day.len() != 2 {
            return None;
        }
        let day = Self {
            year: year.parse().ok()?,
            month: month.parse().ok()?,
            day: day.parse().ok()?,
        };
        let days_in_month = match day.month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if day.year % 4 == 0 && (day.year % 100 != 0 || day.year % 400 == 0) => 29,
            2 => 28,
            _ => return None,
        };

        (1..=days_in_month).contains(&day.day).then_some(day)
    }

    /// The same day `years` later; 29 February falls back to the 28th in a common year.
    pub fn plus_years(self, years: i32) -> Self {
        let year = self.year + years;
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let day = if self.month == 2 && self.day == 29 && !leap {
            28
        } else {
            self.day
        };

        Self {
            year,
            month: self.month,
            day,
        }
    }
}

impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Ownership,
    Lease,
    Sublease,
    Usufruct,
    Easement,
    Mortgage,
    Caveat,
    CourtOrder,
}

impl EntryKind {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "customary_ownership" | "freehold" => Self::Ownership,
            "lease" => Self::Lease,
            "sublease" => Self::Sublease,
            "usufruct" => Self::Usufruct,
            "easement" => Self::Easement,
            "mortgage" => Self::Mortgage,
            "caveat" => Self::Caveat,
            "court_order" => Self::CourtOrder,
            _ => return None,
        })
    }
}

/// The live right an entry hangs from: a sublease's head lease or usufruct, or the right a mortgage encumbers.
#[derive(Debug, Clone, PartialEq)]
pub struct Parent {
    pub kind: EntryKind,
    pub same_parcel: bool,
    pub live: bool,
    pub starts_on: Option<Day>,
    pub ends_on: Option<Day>,
}

/// What an officer asks to enter, with its terms.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposed {
    pub kind: EntryKind,
    pub starts_on: Option<Day>,
    pub ends_on: Option<Day>,
    pub annual_rent: Option<f64>,
    pub reason: Option<String>,
    pub parent: Option<Parent>,
    pub today: Day,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum TermError {
    #[error("a lease or sublease needs a start and an end date")]
    TermRequired,
    #[error("a usufruct needs a start date")]
    StartRequired,
    #[error("the term must end after it starts")]
    EndsBeforeStart,
    #[error("a lease runs at most {MAX_LEASE_YEARS} years")]
    LeaseTooLong,
    #[error("rent applies only to a lease or sublease, and cannot be negative")]
    BadRent,
    #[error("a sublease must name a live head lease or usufruct on the same parcel")]
    NoHeadRight,
    #[error("a sublease must start and end within the head right's term")]
    OutsideHeadTerm,
    #[error("a sublease of a usufruct runs at most {MAX_USUFRUCT_SUBLEASE_YEARS} years")]
    UsufructSubleaseTooLong,
    #[error("a mortgage must encumber a live ownership right or lease on the same parcel")]
    NothingToMortgage,
    #[error("a caveat needs a reason")]
    ReasonRequired,
    #[error("a caveat's expiry must be after today")]
    ExpiredCaveat,
}

/// Checks an entry's terms against the rules for its kind.
pub fn check(entry: &Proposed) -> Result<(), TermError> {
    if let (Some(starts), Some(ends)) = (entry.starts_on, entry.ends_on)
        && ends <= starts
    {
        return Err(TermError::EndsBeforeStart);
    }
    let rented = matches!(entry.kind, EntryKind::Lease | EntryKind::Sublease);
    if entry
        .annual_rent
        .is_some_and(|rent| !rented || rent < 0.0 || !rent.is_finite())
    {
        return Err(TermError::BadRent);
    }

    match entry.kind {
        EntryKind::Lease => {
            let (starts, ends) = term(entry)?;
            if ends > starts.plus_years(MAX_LEASE_YEARS) {
                return Err(TermError::LeaseTooLong);
            }
        }
        EntryKind::Sublease => {
            let (starts, ends) = term(entry)?;
            let head = entry
                .parent
                .as_ref()
                .filter(|head| {
                    head.live && head.same_parcel && matches!(head.kind, EntryKind::Lease | EntryKind::Usufruct)
                })
                .ok_or(TermError::NoHeadRight)?;
            if head.starts_on.is_some_and(|head_starts| starts < head_starts)
                || head.ends_on.is_some_and(|head_ends| ends > head_ends)
            {
                return Err(TermError::OutsideHeadTerm);
            }
            if head.kind == EntryKind::Usufruct && ends > starts.plus_years(MAX_USUFRUCT_SUBLEASE_YEARS) {
                return Err(TermError::UsufructSubleaseTooLong);
            }
            if head.kind == EntryKind::Lease && ends > starts.plus_years(MAX_LEASE_YEARS) {
                return Err(TermError::LeaseTooLong);
            }
        }
        EntryKind::Usufruct if entry.starts_on.is_none() => return Err(TermError::StartRequired),
        EntryKind::Mortgage => {
            entry
                .parent
                .as_ref()
                .filter(|right| {
                    right.live && right.same_parcel && matches!(right.kind, EntryKind::Ownership | EntryKind::Lease)
                })
                .ok_or(TermError::NothingToMortgage)?;
        }
        EntryKind::Caveat => {
            if entry.reason.as_deref().is_none_or(|reason| reason.trim().is_empty()) {
                return Err(TermError::ReasonRequired);
            }
            if entry.ends_on.is_some_and(|expiry| expiry <= entry.today) {
                return Err(TermError::ExpiredCaveat);
            }
        }
        _ => {}
    }

    Ok(())
}

fn term(entry: &Proposed) -> Result<(Day, Day), TermError> {
    match (entry.starts_on, entry.ends_on) {
        (Some(starts), Some(ends)) => Ok((starts, ends)),
        _ => Err(TermError::TermRequired),
    }
}

/// What a live caveat on a parcel still lets through: another caveat or a court order (BR-REG-06).
/// Lifting the caveat itself is a cancellation, which the register allows.
pub fn passes_caveat(kind: EntryKind) -> bool {
    matches!(kind, EntryKind::Caveat | EntryKind::CourtOrder)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(value: &str) -> Day {
        Day::parse(value).unwrap()
    }

    fn proposed(kind: EntryKind, starts: Option<&str>, ends: Option<&str>) -> Proposed {
        Proposed {
            kind,
            starts_on: starts.map(day),
            ends_on: ends.map(day),
            annual_rent: None,
            reason: None,
            parent: None,
            today: day("2026-12-07"),
        }
    }

    fn head(kind: EntryKind, starts: &str, ends: Option<&str>) -> Parent {
        Parent {
            kind,
            same_parcel: true,
            live: true,
            starts_on: Some(day(starts)),
            ends_on: ends.map(day),
        }
    }

    #[test]
    fn days_parse_only_real_dates() {
        assert_eq!(day("2028-02-29").to_string(), "2028-02-29");
        assert_eq!(Day::parse("2027-02-29"), None);
        assert_eq!(Day::parse("2027-13-01"), None);
        assert_eq!(Day::parse("27-1-1"), None);
        assert_eq!(day("2028-02-29").plus_years(1), day("2029-02-28"));
    }

    #[test]
    fn a_lease_runs_at_most_99_years() {
        assert_eq!(
            check(&proposed(EntryKind::Lease, Some("2027-01-01"), Some("2126-01-01"))),
            Ok(())
        );
        assert_eq!(
            check(&proposed(EntryKind::Lease, Some("2027-01-01"), Some("2126-01-02"))),
            Err(TermError::LeaseTooLong)
        );
        assert_eq!(
            check(&proposed(EntryKind::Lease, Some("2027-01-01"), None)),
            Err(TermError::TermRequired)
        );
        assert_eq!(
            check(&proposed(EntryKind::Lease, Some("2027-01-01"), Some("2026-01-01"))),
            Err(TermError::EndsBeforeStart)
        );
    }

    #[test]
    fn a_sublease_lies_within_its_head_lease() {
        let mut sublease = proposed(EntryKind::Sublease, Some("2028-01-01"), Some("2030-01-01"));
        assert_eq!(check(&sublease), Err(TermError::NoHeadRight));

        sublease.parent = Some(head(EntryKind::Lease, "2027-01-01", Some("2029-12-31")));
        assert_eq!(check(&sublease), Err(TermError::OutsideHeadTerm));

        sublease.parent = Some(head(EntryKind::Lease, "2027-01-01", Some("2040-01-01")));
        assert_eq!(check(&sublease), Ok(()));

        sublease.parent = Some(Parent {
            same_parcel: false,
            ..head(EntryKind::Lease, "2027-01-01", None)
        });
        assert_eq!(check(&sublease), Err(TermError::NoHeadRight));
    }

    #[test]
    fn a_sublease_of_a_usufruct_runs_at_most_three_years() {
        let mut sublease = proposed(EntryKind::Sublease, Some("2028-01-01"), Some("2031-01-02"));
        sublease.parent = Some(head(EntryKind::Usufruct, "2027-01-01", None));

        assert_eq!(check(&sublease), Err(TermError::UsufructSubleaseTooLong));
    }

    #[test]
    fn a_mortgage_needs_a_live_ownership_or_lease() {
        let mut mortgage = proposed(EntryKind::Mortgage, None, None);
        assert_eq!(check(&mortgage), Err(TermError::NothingToMortgage));

        mortgage.parent = Some(head(EntryKind::Easement, "2027-01-01", None));
        assert_eq!(check(&mortgage), Err(TermError::NothingToMortgage));

        mortgage.parent = Some(head(EntryKind::Ownership, "2027-01-01", None));
        assert_eq!(check(&mortgage), Ok(()));
    }

    #[test]
    fn a_caveat_needs_a_reason_and_a_future_expiry() {
        let mut caveat = proposed(EntryKind::Caveat, None, Some("2026-12-07"));
        assert_eq!(check(&caveat), Err(TermError::ReasonRequired));

        caveat.reason = Some("Objection to the sale".into());
        assert_eq!(check(&caveat), Err(TermError::ExpiredCaveat));

        caveat.ends_on = Some(day("2027-06-01"));
        assert_eq!(check(&caveat), Ok(()));
    }

    #[test]
    fn rent_is_only_for_leases_and_never_negative() {
        let mut easement = proposed(EntryKind::Easement, None, None);
        easement.annual_rent = Some(100.0);
        assert_eq!(check(&easement), Err(TermError::BadRent));

        let mut lease = proposed(EntryKind::Lease, Some("2027-01-01"), Some("2037-01-01"));
        lease.annual_rent = Some(-1.0);
        assert_eq!(check(&lease), Err(TermError::BadRent));
    }

    #[test]
    fn a_live_caveat_lets_through_only_caveats_and_court_orders() {
        assert!(passes_caveat(EntryKind::Caveat));
        assert!(passes_caveat(EntryKind::CourtOrder));
        assert!(!passes_caveat(EntryKind::Lease));
        assert!(!passes_caveat(EntryKind::Mortgage));
    }
}
