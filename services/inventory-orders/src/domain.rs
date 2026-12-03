//! The domain of the service: the records that it keeps and the lifecycle of a hold.
//! Nothing in this module depends on HTTP, on Axum or on the database.

use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SeatStatus {
    Free,
    Held,
    Sold,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoldRecord {
    pub hold_id: i64,
    pub event_id: i64,
    pub seat: String,
    pub expires_at: DateTime<Utc>,
    pub state: HoldState,
    /// The e-mail of the customer, in lower case, or `None` for a hold without a customer.
    pub customer: Option<String>,
}

/// The states of a hold. A hold is placed Active; it can be released by the client, it
/// expires when its time is over, and it is converted when it becomes part of an order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldState {
    Active,
    Released,
    Expired,
    Converted,
}

/// A transition that the current state of a hold does not allow.
#[derive(Debug, PartialEq, Eq)]
pub struct IllegalTransition {
    pub from: HoldState,
    pub attempted: &'static str,
}

impl HoldState {
    /// Active becomes Expired; any other state refuses.
    pub fn expire(self) -> Result<HoldState, IllegalTransition> {
        match self {
            HoldState::Active => Ok(HoldState::Expired),
            HoldState::Released | HoldState::Expired | HoldState::Converted => {
                Err(IllegalTransition { from: self, attempted: "expire" })
            }
        }
    }

    /// Active becomes Released, and a Released hold stays Released; Expired and Converted refuse.
    pub fn release(self) -> Result<HoldState, IllegalTransition> {
        match self {
            HoldState::Active | HoldState::Released => Ok(HoldState::Released),
            HoldState::Expired | HoldState::Converted => Err(IllegalTransition { from: self, attempted: "release" }),
        }
    }
}

/// The label of a seat: a capital letter, then a number from 1 to 99 without leading zeros.
/// The only way to build one is `SeatId::try_from`, which refuses any other label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatId(String);

impl SeatId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for SeatId {
    type Error = String;

    fn try_from(label: String) -> Result<SeatId, String> {
        let mut chars = label.chars();
        let row = chars.next().is_some_and(|c| c.is_ascii_uppercase());
        let number = chars.as_str();
        let number_ok = (1..=2).contains(&number.len())
            && number.chars().all(|c| c.is_ascii_digit())
            && !number.starts_with('0');
        if row && number_ok {
            Ok(SeatId(label))
        } else {
            Err("must be a capital letter and a number from 1 to 99, such as E14".to_string())
        }
    }
}

/// An e-mail address, kept in lower case. The only way to build one is `Email::try_from`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email(String);

impl Email {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Email {
    type Error = String;

    fn try_from(address: String) -> Result<Email, String> {
        if address.chars().count() > 254 {
            return Err("must have at most 254 characters".to_string());
        }
        if address.chars().any(char::is_whitespace) {
            return Err("must not contain spaces".to_string());
        }
        let Some((local, domain)) = address.split_once('@') else {
            return Err("must have one @, with a name before it".to_string());
        };
        if local.is_empty() || domain.contains('@') {
            return Err("must have one @, with a name before it".to_string());
        }
        if !domain.contains('.') || domain.starts_with('.') || domain.ends_with('.') {
            return Err("must have a domain with a dot after the @, such as example.test".to_string());
        }
        Ok(Email(address.to_lowercase()))
    }
}

/// The transitions of a hold, tested on the type alone: no service, no repository.
#[cfg(test)]
mod tests {
    use super::*;

    const NOT_ACTIVE: [HoldState; 3] = [HoldState::Released, HoldState::Expired, HoldState::Converted];

    #[test]
    fn an_active_hold_expires() {
        assert_eq!(HoldState::Active.expire(), Ok(HoldState::Expired));
    }

    #[test]
    fn a_hold_that_is_not_active_cannot_expire() {
        for state in NOT_ACTIVE {
            assert_eq!(state.expire(), Err(IllegalTransition { from: state, attempted: "expire" }));
        }
    }

    #[test]
    fn an_active_hold_can_be_released() {
        assert_eq!(HoldState::Active.release(), Ok(HoldState::Released));
    }

    #[test]
    fn a_released_hold_stays_released() {
        assert_eq!(HoldState::Released.release(), Ok(HoldState::Released));
    }

    #[test]
    fn an_expired_or_converted_hold_cannot_be_released() {
        for state in [HoldState::Expired, HoldState::Converted] {
            assert_eq!(state.release(), Err(IllegalTransition { from: state, attempted: "release" }));
        }
    }
}

/// The values that `SeatId` and `Email` accept and refuse. A refused value cannot be built
/// at all: `try_from` answers `Err`, and no `SeatId` or `Email` exists for it.
#[cfg(test)]
mod value_tests {
    use super::*;

    #[test]
    fn a_seat_is_a_capital_letter_and_a_number_from_1_to_99() {
        for label in ["A1", "E14", "E20", "Z99"] {
            assert_eq!(SeatId::try_from(label.to_string()).unwrap().as_str(), label);
        }
    }

    #[test]
    fn a_seat_of_another_form_cannot_be_built() {
        for label in ["", "e14", "E014", "E0", "E100", "14E", "EE14", "E 14", " E14"] {
            assert!(SeatId::try_from(label.to_string()).is_err(), "SeatId::try_from({label:?})");
        }
    }

    #[test]
    fn an_email_address_is_kept_in_lower_case() {
        assert_eq!(Email::try_from("anna@example.test".to_string()).unwrap().as_str(), "anna@example.test");
        assert_eq!(
            Email::try_from("Anna.Rossi@Example.TEST".to_string()).unwrap().as_str(),
            "anna.rossi@example.test"
        );
    }

    #[test]
    fn an_email_address_of_another_form_cannot_be_built() {
        let too_long = format!("{}@x.it", "a".repeat(250));
        for address in [
            "", "anna", "@example.test", "anna@", "anna@@example.test", "anna@b@example.test",
            "anna rossi@example.test", "anna@nodot", "anna@.test", "anna@example.", &too_long,
        ] {
            assert!(Email::try_from(address.to_string()).is_err(), "Email::try_from({address:?})");
        }
    }
}
