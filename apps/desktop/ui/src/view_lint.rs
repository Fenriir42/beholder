fn unbraced_comparisons(source: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (n, line) in source.lines().enumerate() {
        let bytes = line.as_bytes();
        for (i, b) in bytes.iter().enumerate() {
            if *b != b'=' || i == 0 || i + 1 >= bytes.len() {
                continue;
            }
            let before = bytes[i - 1];
            let after = bytes[i + 1];
            let attribute = before.is_ascii_alphanumeric() || before == b'-' || before == b'_';
            if !attribute || matches!(after, b'=' | b'{' | b'"' | b'>') {
                continue;
            }
            let value = &line[i + 1..];
            let value = &value[..value.find('{').unwrap_or(value.len())];
            if [" >= ", " > ", " <= ", " < "]
                .iter()
                .any(|op| value.contains(op))
            {
                found.push((n + 1, line.trim().to_owned()));
                break;
            }
        }
    }
    found
}

#[test]
fn view_attributes_brace_their_comparisons() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![dir.clone()];
    let mut bad = Vec::new();
    while let Some(path) = files.pop() {
        if path.is_dir() {
            files.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
        } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("view_lint.rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            for (line, code) in unbraced_comparisons(&text) {
                bad.push(format!("{}:{line}: {code}", path.display()));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "an unbraced > or < in a view! attribute closes the tag early; wrap the value in braces:\n{}",
        bad.join("\n")
    );
}

#[test]
fn the_check_catches_the_known_mistake() {
    let wrong = r#"<button disabled=move || step.get() + 1 >= LEN on:click=next>"#;
    let right = r#"<button disabled={move || step.get() + 1 >= LEN} on:click=next>"#;
    assert_eq!(unbraced_comparisons(wrong).len(), 1);
    assert!(unbraced_comparisons(right).is_empty());
    assert!(unbraced_comparisons("let ok = a >= b;").is_empty());
    assert!(unbraced_comparisons("<Show when=move || { n() > 0 }>").is_empty());
}
