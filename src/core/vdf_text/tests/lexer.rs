use super::super::{Tok, vdf_tokens};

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
