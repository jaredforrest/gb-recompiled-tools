use super::*;
#[test]
fn reject_corrupted_or_partial_streams() {
    for line in ["", "GBSCAN/1\n", "GBSCAN/1\nI 1 2\nEND\n"] {
        assert!(
            records(line.as_bytes(), |s| parse_site(
                s.strip_prefix("I ").unwrap()
            )
            .map(drop))
            .is_err()
        );
    }
}
#[test]
fn preserve_physical_banks_and_reject_straddling_sites() {
    let mut site = parse_site("511 32766 2 8 0 203 70 1 0 0 0").unwrap();
    assert_eq!(site.index(512 * PAGE), Some(512 * PAGE - 2));
    assert_eq!(site.index(511 * PAGE), None);
    site.length = 3;
    assert_eq!(site.index(512 * PAGE), None);
}
