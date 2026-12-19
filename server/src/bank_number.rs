//! Bank account numbers: an IBAN, or the bank's own number of an account.

/// The longest IBAN has 34 characters.
pub const MAX: usize = 34;

/// The number as it is shown: spaces and dots removed, letters in capitals. `None` for a
/// number that is empty after that. Fails for other characters and for a number that is too
/// long.
pub fn normalise(input: &str) -> Result<Option<String>, &'static str> {
    let shown: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '.')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if !shown.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("A number has only letters and digits.");
    }
    if shown.len() > MAX {
        return Err("A number has at most 34 letters and digits.");
    }
    Ok((!shown.is_empty()).then_some(shown))
}

/// What two numbers are compared by. A Dutch IBAN and the account number in its last ten
/// digits are the same number, so both give those digits without leading zeros.
pub fn key(shown: &str) -> String {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let without_zeros = |text: &str| {
        let trimmed = text.trim_start_matches('0');
        if trimmed.is_empty() { "0" } else { trimmed }.to_owned()
    };
    let bytes = shown.as_bytes();
    let dutch_iban = shown.len() == 18
        && shown.starts_with("NL")
        && digits(&shown[2..4])
        && bytes[4..8].iter().all(u8::is_ascii_uppercase)
        && digits(&shown[8..]);
    if dutch_iban {
        without_zeros(&shown[8..])
    } else if digits(shown) {
        without_zeros(shown)
    } else {
        shown.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_dots_and_letter_case_do_not_count() {
        assert_eq!(
            normalise("nl91 abna 0417 1643 00").unwrap().as_deref(),
            Some("NL91ABNA0417164300")
        );
        assert_eq!(
            normalise(" 41.71.64.300 ").unwrap().as_deref(),
            Some("417164300")
        );
        assert_eq!(normalise("  ").unwrap(), None);
        assert_eq!(normalise("").unwrap(), None);
    }

    #[test]
    fn only_letters_and_digits() {
        for wrong in ["NL91-ABNA", "NL91/ABNA", "ÄBN123", "12_34"] {
            assert!(
                normalise(wrong)
                    .unwrap_err()
                    .contains("only letters and digits"),
                "{wrong}"
            );
        }
    }

    #[test]
    fn at_most_34_characters() {
        let longest = "A".repeat(MAX);
        assert_eq!(
            normalise(&longest).unwrap().as_deref(),
            Some(longest.as_str())
        );
        assert!(
            normalise(&"A".repeat(MAX + 1))
                .unwrap_err()
                .contains("at most 34")
        );
        // Spaces do not count towards the length.
        assert!(normalise(&format!("{} {}", "1".repeat(17), "2".repeat(17))).is_ok());
    }

    #[test]
    fn an_iban_and_its_domestic_number_are_the_same() {
        let iban = key("NL91ABNA0417164300");
        assert_eq!(iban, "417164300");
        assert_eq!(key("417164300"), iban);
        assert_eq!(key("0417164300"), iban);
    }

    #[test]
    fn other_numbers_are_compared_as_shown() {
        assert_eq!(key("LT413250082416834255"), "LT413250082416834255");
        assert_eq!(key("DE89370400440532013000"), "DE89370400440532013000");
        // Not a Dutch IBAN: too short, or letters where digits belong.
        assert_eq!(key("NL91ABNA041716430"), "NL91ABNA041716430");
        assert_eq!(key("NLXXABNA0417164300"), "NLXXABNA0417164300");
        assert_eq!(key("000"), "0");
    }
}
