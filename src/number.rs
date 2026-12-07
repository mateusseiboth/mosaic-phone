//! Telephone numbers: comparing what the modem reports with what the
//! contacts hold, and cleaning what is typed before dialing.

/// Below this many digits a number is a short code (190, *100#) and must
/// match exactly; from here on only the tail is compared.
const MIN_SUFFIX: usize = 8;
/// The tail that identifies a Brazilian line: area code + subscriber
/// (2 + 9). Anything before it is country code or trunk prefix.
const MAX_SUFFIX: usize = 11;

pub fn only_digits(number: &str) -> String {
    number.chars().filter(char::is_ascii_digit).collect()
}

/// Same line, written with or without country code, area code, trunk
/// prefix or punctuation: compares the last 8 to 11 digits.
pub fn is_same_number(a: &str, b: &str) -> bool {
    let (a, b) = (only_digits(a), only_digits(b));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let shortest = a.len().min(b.len());
    if shortest < MIN_SUFFIX {
        return a == b;
    }
    let tail = shortest.min(MAX_SUFFIX);
    a[a.len() - tail..] == b[b.len() - tail..]
}

/// What the modem accepts in a number to dial.
pub fn sanitize_dial(number: &str) -> String {
    number.chars().filter(|c| c.is_ascii_digit() || matches!(*c, '+' | '*' | '#')).collect()
}

/// DTMF tones: 0-9, *, # and A-D.
pub fn sanitize_tones(tones: &str) -> String {
    tones.chars().filter(|c| c.is_ascii_digit() || matches!(*c, '*' | '#' | 'A'..='D')).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_digits_drops_formatting() {
        assert_eq!(only_digits("+55 (67) 99123-4567"), "5567991234567");
        assert_eq!(only_digits("*100#"), "100");
        assert_eq!(only_digits(""), "");
    }

    #[test]
    fn same_number_with_and_without_country_and_area_code() {
        assert!(is_same_number("+55 67 99123-4567", "991234567"));
        assert!(is_same_number("+55 67 99123-4567", "(67) 99123-4567"));
        assert!(is_same_number("+55 67 99123-4567", "067 99123 4567"));
        assert!(is_same_number("3321-4567", "+55 67 3321-4567"));
    }

    #[test]
    fn different_numbers_do_not_match() {
        assert!(!is_same_number("+55 67 99123-4567", "+55 67 99123-4568"));
        assert!(!is_same_number("+55 11 99123-4567", "+55 67 99123-4567"));
        assert!(!is_same_number("", ""));
        assert!(!is_same_number("991234567", ""));
    }

    #[test]
    fn short_numbers_need_an_exact_match() {
        assert!(is_same_number("190", "190"));
        assert!(!is_same_number("190", "0190"));
        assert!(!is_same_number("4567", "+55 67 99123-4567"));
    }

    #[test]
    fn sanitize_dial_keeps_only_dialable_characters() {
        assert_eq!(sanitize_dial(" +55 (67) 99123-4567 "), "+5567991234567");
        assert_eq!(sanitize_dial("*100#"), "*100#");
        assert_eq!(sanitize_dial("abc"), "");
    }

    #[test]
    fn sanitize_tones_keeps_dtmf_characters() {
        assert_eq!(sanitize_tones("1"), "1");
        assert_eq!(sanitize_tones("*#0a D"), "*#0D");
        assert_eq!(sanitize_tones("+"), "");
    }
}
