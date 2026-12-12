//! svid tag numbers are wire format: once released, a tag is never renumbered,
//! renamed or reused. `tags.lock` (repo root) records every released tag; this
//! test fails when the enum and the lock disagree, so a new tag is a reviewed,
//! one-line addition to both.
//!
//! svkit owns tags 0..=1023. 1024..=4094 belong to the platform's own
//! `PlatformIdTag` registry; 4095 is reserved by svid for untyped ids.

use std::collections::BTreeMap;

use strum::IntoEnumIterator;
use svtypes::SvIdTag;

const SVKIT_TAG_LIMIT: u16 = 1024;

fn locked() -> BTreeMap<u16, String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tags.lock");
    let text = std::fs::read_to_string(&path).expect("read tags.lock");
    let mut tags = BTreeMap::new();
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let (value, name) = line.split_once(' ').expect("`<value> <Name>` per line");
        let value: u16 = value.parse().expect("numeric tag");
        assert!(
            tags.insert(value, name.trim().to_string()).is_none(),
            "tags.lock repeats {value}"
        );
    }
    tags
}

#[test]
fn enum_matches_the_lock() {
    let current: BTreeMap<u16, String> = SvIdTag::iter()
        .map(|t| (t as u16, format!("{t:?}")))
        .collect();
    let lock = locked();
    for (value, name) in &lock {
        match current.get(value) {
            Some(now) if now == name => {}
            Some(now) => panic!(
                "tag {value} was {name} and is now {now}: released tags are never renamed or reused"
            ),
            None => panic!("tag {value} ({name}) was removed: released tags stay"),
        }
    }
    for (value, name) in &current {
        assert!(
            lock.contains_key(value),
            "new tag {value} ({name}): add `{value} {name}` to tags.lock"
        );
    }
}

#[test]
fn svkit_tags_stay_below_the_platform_block() {
    for tag in SvIdTag::iter() {
        assert!(
            (tag as u16) < SVKIT_TAG_LIMIT,
            "{tag:?} = {}: 1024 and up are the platform's",
            tag as u16
        );
    }
}
