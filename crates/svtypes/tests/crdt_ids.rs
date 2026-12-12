//! Typed ids inside Automerge documents (feature `autosurgeon`). Documents
//! written by any earlier release must hydrate after every change here, so
//! the stored form of an id is pinned: its canonical text.

#![cfg(feature = "autosurgeon")]

use automerge::{AutoCommit, ROOT, ReadDoc, ScalarValue, Value};
use autosurgeon::{Hydrate, Reconcile, hydrate, reconcile};
use svtypes::{FileId, FrameId, SvIdTag, seed_id};

#[derive(Debug, Clone, PartialEq, Reconcile, Hydrate)]
struct Doc {
    file: FileId,
    frame: FrameId,
}

fn sample() -> Doc {
    Doc {
        file: FileId(seed_id(SvIdTag::FileId as u16, 9)),
        frame: FrameId(seed_id(SvIdTag::FrameId as u16, 4)),
    }
}

#[test]
fn ids_round_trip_through_a_saved_document() {
    let mut doc = AutoCommit::new();
    reconcile(&mut doc, sample()).unwrap();
    let bytes = doc.save();
    let loaded = AutoCommit::load(&bytes).unwrap();
    let back: Doc = hydrate(&loaded).unwrap();
    assert_eq!(back, sample());
}

#[test]
fn an_id_is_stored_as_its_canonical_text() {
    let mut doc = AutoCommit::new();
    reconcile(&mut doc, sample()).unwrap();
    let (value, _) = doc.get(ROOT, "file").unwrap().expect("file key");
    match value {
        Value::Scalar(s) => match s.as_ref() {
            ScalarValue::Str(text) => assert_eq!(text.as_str(), sample().file.0.to_string()),
            other => panic!("id stored as {other:?}; changing this breaks every saved document"),
        },
        other => panic!("id stored as {other:?}; changing this breaks every saved document"),
    }
}
