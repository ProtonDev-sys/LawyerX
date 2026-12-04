//! Web addresses in typed text, as ShareX's TextBoxLinkHighlighter finds them
//! (ShareX.Avalonia/Controls/TextBoxLinkHighlighter.cs:139): http, https, ftp or www., up to a
//! space, '<', '>' or '"'.

use std::ops::Range;
use std::sync::OnceLock;

/// The byte ranges of the links in `text`, in order.
pub fn links(text: &str) -> Vec<Range<usize>> {
    static RE: OnceLock<regex_lite::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| regex_lite::Regex::new(r#"(?i)\b(?:(?:https?|ftp)://|www\.)[^\s<>"]+"#).expect("valid"));
    re.find_iter(text).map(|m| m.range()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_links_as_sharex_does() {
        let t = "see https://a.org/x?y=1 and www.b.com, ftp://c \"http://d.e\" xhttp://f";
        let found: Vec<&str> = links(t).into_iter().map(|r| &t[r]).collect();
        assert_eq!(found, ["https://a.org/x?y=1", "www.b.com,", "ftp://c", "http://d.e"]);
    }
}
