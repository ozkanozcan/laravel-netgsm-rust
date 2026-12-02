//! Turkish mobile number normalization.
//!
//! NetGSM's REST v2 examples use the national form `5XXXXXXXXX`; [`PhoneNumber`] also exposes the
//! `905XXXXXXXXX` form so callers can switch format if their account needs it.

use std::fmt;

/// A number could not be turned into a Turkish mobile number.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PhoneError {
    /// Nothing usable was left after removing spaces and punctuation.
    #[error("The phone number is empty.")]
    Empty,
    /// The number is not a valid Turkish mobile number (`5XX XXX XX XX`).
    #[error("[{0}] is not a valid Turkish mobile number. Use 0532..., +90532..., 90532... or 532... formats.")]
    Invalid(String),
}

/// A validated Turkish mobile number: ten digits starting with `5`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PhoneNumber(String);

impl PhoneNumber {
    /// Normalize `0532 123 45 67`, `+90 532 123 45 67`, `0090532...`, `90532...` and `532...`.
    ///
    /// Spaces, dashes, dots and parentheses are ignored.
    ///
    /// # Errors
    ///
    /// [`PhoneError::Empty`] for blank input, [`PhoneError::Invalid`] when the digits are not a
    /// Turkish mobile number (wrong length, a landline, or another country).
    pub fn parse(input: &str) -> Result<Self, PhoneError> {
        let mut digits = String::with_capacity(input.len());

        for (index, character) in input.trim().chars().enumerate() {
            match character {
                '0'..='9' => digits.push(character),
                '+' if index == 0 => {}
                ' ' | '-' | '.' | '(' | ')' | '\u{a0}' => {}
                _ => return Err(PhoneError::Invalid(input.trim().to_owned())),
            }
        }

        if digits.is_empty() {
            return Err(PhoneError::Empty);
        }

        let national = digits
            .strip_prefix("0090")
            .or_else(|| digits.strip_prefix("90"))
            .or_else(|| digits.strip_prefix('0'))
            .unwrap_or(&digits);

        if national.len() == 10 && national.starts_with('5') {
            Ok(Self(national.to_owned()))
        } else {
            Err(PhoneError::Invalid(input.trim().to_owned()))
        }
    }

    /// `5XXXXXXXXX`, the format of NetGSM's REST v2 examples.
    #[must_use]
    pub fn national(&self) -> &str {
        &self.0
    }

    /// `905XXXXXXXXX`.
    #[must_use]
    pub fn international(&self) -> String {
        format!("90{}", self.0)
    }
}

impl fmt::Display for PhoneNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Shortcut for [`PhoneNumber::parse`] returning the national `5XXXXXXXXX` form.
///
/// # Errors
///
/// See [`PhoneNumber::parse`].
pub fn normalize(input: &str) -> Result<String, PhoneError> {
    PhoneNumber::parse(input).map(|number| number.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_turkish_spelling_normalizes_to_the_same_number() {
        for input in [
            "5321234567",
            "05321234567",
            "905321234567",
            "+905321234567",
            "00905321234567",
            "+90 532 123 45 67",
            "0 (532) 123-45-67",
            "0532.123.45.67",
            "  532 123 4567 ",
        ] {
            assert_eq!(normalize(input).as_deref(), Ok("5321234567"), "{input}");
        }
    }

    #[test]
    fn the_international_form_has_the_country_code() {
        let number = PhoneNumber::parse("0532 123 45 67").unwrap_or_else(|_| unreachable!());

        assert_eq!(number.international(), "905321234567");
        assert_eq!(number.national(), "5321234567");
    }

    #[test]
    fn invalid_numbers_are_refused() {
        assert_eq!(normalize(""), Err(PhoneError::Empty));
        assert_eq!(normalize(" - "), Err(PhoneError::Empty));

        for input in [
            "2121234567",
            "532123456",
            "53212345678",
            "+4915112345678",
            "abc",
            "532+1234567",
        ] {
            assert!(matches!(normalize(input), Err(PhoneError::Invalid(_))), "{input}");
        }
    }
}
