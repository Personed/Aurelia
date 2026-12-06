//! Span-keeping VDF text lexer.

/// One lexical token of VDF text.
#[derive(Clone, Copy)]
pub(crate) enum Tok<'a> {
    /// Quoted string, with its start offset.
    Str(usize, &'a str),
    /// Opening brace offset.
    Open(usize),
    /// Closing brace offset.
    Close(usize),
}

/// Lex quoted strings and braces.
pub(crate) fn vdf_tokens(raw: &str) -> Vec<Tok<'_>> {
    let bytes = raw.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'"' => {
                let start = i;
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' {
                    // Skip escaped characters.
                    if bytes[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
                if i >= bytes.len() {
                    break;
                }
                out.push(Tok::Str(start, &raw[start + 1..i]));
            }
            b'{' => out.push(Tok::Open(i)),
            b'}' => out.push(Tok::Close(i)),
            _ => {}
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Tok, vdf_tokens};

    #[test]
    fn ignores_comment_tokens_without_altering_quoted_slashes() {
        let source = "// \"ignored\" {\r\n\"name//part\" {} // }";
        let start = source.find("\"name").expect("quoted key");
        assert!(matches!(
            vdf_tokens(source).as_slice(),
            [Tok::Str(offset, "name//part"), Tok::Open(open), Tok::Close(close)]
                if *offset == start && *open == start + 13 && *close == start + 14
        ));
    }

    #[test]
    fn ignores_an_unterminated_string_at_the_end() {
        for suffix in ["\"unfinished", "\"unfinished\\"] {
            let source = format!("\"complete\" {suffix}");
            assert!(matches!(
                vdf_tokens(&source).as_slice(),
                [Tok::Str(0, "complete")]
            ));
        }
    }
}
