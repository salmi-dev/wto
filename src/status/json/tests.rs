use super::*;

fn sample_worktree(path: &str) -> WorktreeJson {
    WorktreeJson {
        current: true,
        name: ".".to_string(),
        branch: "main".to_string(),
        remote_branch: "origin/main".to_string(),
        pr: "-".to_string(),
        pr_state: "-".to_string(),
        pr_url: String::new(),
        tmux_session: "-".to_string(),
        state: "clean".to_string(),
        ahead: 0,
        behind: 0,
        path: path.to_string(),
    }
}

// Minimal test-only decoder, the exact inverse of `escape_json_string`,
// used only to assert the round trip (R-JSN-04); never used by production.
fn decode_json_escapes(encoded: &str) -> String {
    let mut out = String::new();
    let mut chars = encoded.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars
            .next()
            .expect("escape must have a following character")
        {
            '\\' => out.push('\\'),
            '"' => out.push('"'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            'n' => out.push('\n'),
            'u' => {
                let hex: String = (0..4)
                    .map(|_| chars.next().expect("4 hex digits"))
                    .collect();
                let code = u32::from_str_radix(&hex, 16).expect("valid hex escape");
                out.push(char::from_u32(code).expect("valid scalar value"));
            }
            other => panic!("unexpected escape character: {other}"),
        }
    }
    out
}

#[test]
fn round_trip_decoder_is_the_exact_inverse_of_the_encoder() {
    for value in ["plain", "with \"quote\" and \\backslash\\", "tab\there"] {
        assert_eq!(decode_json_escapes(&escape_json_string(value)), value);
    }
}

// --- T-JSN-01b: single line, trailing newline, key order ---

#[test]
fn document_is_one_line_plus_newline_with_base_dir_then_worktrees_key_order() {
    let doc = render_document("/base", &[sample_worktree("/base")]);

    assert_eq!(doc.matches('\n').count(), 1, "document: {doc:?}");
    assert!(doc.ends_with('\n'));

    let base_dir_pos = doc
        .find("\"baseDir\":")
        .expect("baseDir key must be present");
    let worktrees_pos = doc
        .find("\"worktrees\":")
        .expect("worktrees key must be present");
    assert!(base_dir_pos < worktrees_pos, "document: {doc:?}");
}

// --- T-JSN-01c: empty worktrees ---

#[test]
fn empty_worktrees_renders_as_empty_array() {
    let doc = render_document("/base", &[]);
    assert_eq!(doc, "{\"baseDir\":\"/base\",\"worktrees\":[]}\n");
}

// --- T-JSN-02a: key list, order, and value types ---

#[test]
fn worktree_object_has_the_twelve_keys_in_order_with_correct_types() {
    let doc = render_document("/base", &[sample_worktree("/base")]);
    let expected_order = [
        "\"current\":true",
        "\"name\":",
        "\"branch\":",
        "\"remoteBranch\":",
        "\"pr\":",
        "\"prState\":",
        "\"prUrl\":",
        "\"tmuxSession\":",
        "\"state\":",
        "\"ahead\":0",
        "\"behind\":0",
        "\"path\":",
    ];
    let mut cursor = 0;
    for key in expected_order {
        let found = doc[cursor..].find(key).unwrap_or_else(|| {
            panic!("key {key} not found after position {cursor} in {doc:?}");
        });
        cursor += found + key.len();
    }
    // ahead/behind are bare JSON numbers, never quoted.
    assert!(!doc.contains("\"ahead\":\""));
    assert!(!doc.contains("\"behind\":\""));
}

// --- T-JSN-04a: quote and backslash round trip ---

#[test]
fn quote_and_backslash_in_a_value_round_trip() {
    let value = "br\"anch\\name";
    let encoded = escape_json_string(value);
    assert_eq!(decode_json_escapes(&encoded), value);
    assert!(encoded.contains("\\\""));
    assert!(encoded.contains("\\\\"));
}

// --- T-JSN-04b: every remaining control character round trips ---

#[test]
fn every_remaining_control_character_uses_lowercase_u00xx_and_round_trips() {
    let remaining_controls: Vec<char> = (0x00u32..=0x1f)
        .filter_map(char::from_u32)
        .filter(|c| !matches!(c, '\t' | '\r' | '\n'))
        .collect();

    for ch in remaining_controls {
        let value = format!("a{ch}b");
        let encoded = escape_json_string(&value);
        let expected_escape = format!("\\u{:04x}", ch as u32);
        assert!(
            encoded.contains(&expected_escape),
            "char U+{:04x}: encoded {encoded:?}",
            ch as u32
        );
        assert_eq!(decode_json_escapes(&encoded), value);
    }
}

#[test]
fn canonical_short_escapes_are_used_instead_of_u00xx_for_backslash_quote_tab_cr_newline() {
    assert_eq!(escape_json_string("\\"), "\\\\");
    assert_eq!(escape_json_string("\""), "\\\"");
    assert_eq!(escape_json_string("\t"), "\\t");
    assert_eq!(escape_json_string("\r"), "\\r");
    assert_eq!(escape_json_string("\n"), "\\n");
}
