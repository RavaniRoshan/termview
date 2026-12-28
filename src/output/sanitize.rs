/// Replace control characters so diagnostics cannot inject escape sequences
/// into a terminal. Printable Unicode (including filenames) is preserved.
pub fn sanitize_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let code = ch as u32;
        if ch.is_control() || (0x80..=0x9f).contains(&code) {
            out.push_str(&format!("\\u{{{code:04x}}}"));
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_ansi_and_bel_from_filenames() {
        assert_eq!(
            sanitize_text("bad\x1b[31m\x07name.png"),
            "bad\\u{001b}[31m\\u{0007}name.png"
        );
    }

    #[test]
    fn keeps_printable_unicode() {
        assert_eq!(sanitize_text("日本語 ▀ photo.png"), "日本語 ▀ photo.png");
    }

    #[test]
    fn strips_c1_controls() {
        assert_eq!(sanitize_text("a\u{009b}31mb"), "a\\u{009b}31mb");
    }
}
