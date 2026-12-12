//! GitHub Actions workflow commands: the annotations (`::error file=...::message`) a tool prints
//! for GitHub to show on the lines of a pull request.

/// An annotation's message, escaped as GitHub Actions expects.
pub fn data(text: &str) -> String {
    text.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// An annotation's property value (`file=`, `title=`), escaped as GitHub Actions expects.
pub fn property(text: &str) -> String {
    data(text).replace(':', "%3A").replace(',', "%2C")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_escapes_percent_signs_and_line_breaks() {
        assert_eq!(data("100% sure\r\nnext"), "100%25 sure%0D%0Anext");
    }

    #[test]
    fn a_property_also_escapes_colons_and_commas() {
        assert_eq!(property("a:b,c%\n"), "a%3Ab%2Cc%25%0A");
    }
}
