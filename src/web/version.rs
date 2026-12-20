#[test]
fn only_newer_stable_tags() {
    assert!(newer("1.9.0", "v1.10.0"));
    for tag in [
        "v1.9.0",
        "v1.8.9",
        "v01.10.0",
        "v1.10.0-beta",
        "v1.10.0+build",
        "1.10.0",
        "v2.0",
        "v2.0.0/",
        "v+2.0.0",
        "v2.0.0.0",
    ] {
        assert!(!newer("1.9.0", tag), "{tag}");
    }
}
fn parts(value: &str) -> Option<[u64; 3]> {
    let mut fields = value.split('.');
    let mut result = [0; 3];
    for number in &mut result {
        let field = fields.next()?;
        *number = field.parse().ok()?;
        if number.to_string() != field {
            return None;
        }
    }
    fields.next().is_none().then_some(result)
}

pub fn stable(tag: &str) -> bool {
    tag.strip_prefix('v').and_then(parts).is_some()
}

pub fn newer(current: &str, tag: &str) -> bool {
    parts(current)
        .zip(tag.strip_prefix('v').and_then(parts))
        .is_some_and(|(a, b)| b > a)
}
