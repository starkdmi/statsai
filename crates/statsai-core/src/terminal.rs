//! Text from outside the program, made safe to print to a terminal.

use std::borrow::Cow;

/// Escapes control characters in text before it is printed for a person.
///
/// Archived transcripts carry tool output verbatim, and an HTTP error carries
/// whatever body the server sent, so an escape sequence in either would
/// otherwise be acted on by the terminal rather than shown.
/// Line breaks, tabs and the `\r` of a `\r\n` pair are kept byte-for-byte so
/// text still reads as text; a lone `\r` is escaped because it can overwrite
/// the line before it, and bidi overrides and isolates are escaped because
/// they reorder the text around them.
///
/// This is for display only: an escaped character prints as `\u{1b}`, which
/// looks the same as text that literally contains `\u{1b}`. `--json` keeps the
/// exact bytes.
pub fn terminal_safe(value: &str) -> Cow<'_, str> {
    let mut chars = value.char_indices().peekable();
    let first = loop {
        match chars.next() {
            None => return Cow::Borrowed(value),
            Some((index, ch)) => {
                let next = chars.peek().map(|&(_, next)| next);
                if is_terminal_control(ch, next) {
                    break index;
                }
            }
        }
    };
    let mut out = String::with_capacity(value.len() + 8);
    out.push_str(&value[..first]);
    let mut chars = value[first..].chars().peekable();
    while let Some(ch) = chars.next() {
        if is_terminal_control(ch, chars.peek().copied()) {
            out.extend(ch.escape_unicode());
        } else {
            out.push(ch);
        }
    }
    Cow::Owned(out)
}

/// [`terminal_safe`] for text that is a valid JSON document, keeping it valid.
///
/// Error bodies are shown to a person and also parsed again, so an escape
/// must not stop the JSON from parsing. In a valid JSON document the
/// characters [`terminal_safe`] escapes can appear only inside strings, where
/// each becomes a JSON `\uXXXX` escape that decodes to the same character.
/// The one exception is a lone `\r`, which can appear only as whitespace
/// between tokens and becomes a space.
///
/// Text that is not valid JSON should go through [`terminal_safe`] instead.
pub fn terminal_safe_json(json: &str) -> Cow<'_, str> {
    let mut out = String::new();
    let mut escaped = false;
    let mut chars = json.chars().peekable();
    while let Some(ch) = chars.next() {
        if !is_terminal_control(ch, chars.peek().copied()) {
            out.push(ch);
            continue;
        }
        escaped = true;
        if ch == '\r' {
            out.push(' ');
        } else {
            // Every character escaped here is in the Basic Multilingual Plane,
            // so one `\uXXXX` escape holds it.
            out.push_str(&format!("\\u{:04x}", u32::from(ch)));
        }
    }
    if escaped {
        Cow::Owned(out)
    } else {
        Cow::Borrowed(json)
    }
}

/// C0 controls, DEL and C1 controls, other than a line break, a tab, or a
/// `\r` immediately followed by a line break; and the bidi embedding,
/// override and isolate controls.
fn is_terminal_control(ch: char, next: Option<char>) -> bool {
    if matches!(ch, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
        return true;
    }
    ch.is_control() && ch != '\n' && ch != '\t' && !(ch == '\r' && next == Some('\n'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_escapes_keep_the_document_parseable_and_equal() {
        let body = "{\"error\":\"too large\u{85}\u{7f}\u{202e}\",\r\"retryAfterSeconds\":5}";
        let safe = terminal_safe_json(body);

        assert!(!safe.chars().any(|ch| is_terminal_control(ch, None)));
        assert!(safe.contains("\\u0085"), "{safe}");
        let original: serde_json::Value = serde_json::from_str(body).expect("valid input");
        let escaped: serde_json::Value = serde_json::from_str(&safe).expect("still valid JSON");
        assert_eq!(escaped, original);
    }

    #[test]
    fn json_without_controls_is_borrowed() {
        let body = "{\"error\":\"payload_too_large\"}\r\n";
        assert!(matches!(terminal_safe_json(body), Cow::Borrowed(_)));
    }
}
