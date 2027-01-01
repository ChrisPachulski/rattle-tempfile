//! `src/plain/` is the code that cargo builds, and `src/*.rt` the code that is proved. This takes the
//! contracts out of the second, and compares the two.

const NAMES: &[&str] = &["name"];

const CLAUSES: &[&str] = &["requires", "ensures", "panics_only_if", "total_if", "ghost", "prove!"];

const MARKS: &[&str] = &["#[total]", "#[partial]", "#[unconfined]", "#[derive(Drop)]"];

/// The code without comments, contracts and white space.
fn bare(text: &str) -> String {
    let mut out = String::new();
    let mut depth_of_clause = 0;
    let mut in_clause = false;
    let mut is_ghost = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("//") || MARKS.contains(&line) {
            continue;
        }
        if !in_clause {
            in_clause = CLAUSES.iter().any(|it| line.strip_prefix(it).is_some_and(|rest| rest.starts_with([' ', ':'])));
            is_ghost = in_clause && line.starts_with("ghost");
        }
        let mut rest = line;
        if in_clause {
            let mut end = None;
            for (at, letter) in line.char_indices() {
                match letter {
                    '{' => depth_of_clause += 1,
                    '}' => {
                        depth_of_clause -= 1;
                        if depth_of_clause == 0 {
                            end = Some(at + 1);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            match end {
                Some(end) => rest = line[end..].trim(),
                None => continue,
            }
            in_clause = false;
            if is_ghost {
                rest = rest.trim_start_matches(';');
            }
        }
        out.extend(rest.chars().filter(|it| !it.is_whitespace()));
    }
    out.replace(":Drop>", ">").replace(":Drop{", ":Sized{")
}

#[test]
fn twins_are_the_same() {
    for name in NAMES {
        let proved = std::fs::read_to_string(format!("../src/{name}.rt")).unwrap();
        let plain = std::fs::read_to_string(format!("../src/plain/{name}.rs")).unwrap();
        assert!(proved.contains("ensures") && !plain.contains("ensures {"), "{name}");
        assert_eq!(bare(&proved), bare(&plain), "{name}");
    }
}
