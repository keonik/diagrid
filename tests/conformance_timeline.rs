//! Conformance with Mermaid's user timeline parser, on Mermaid's own test corpus.
//!
//! `tests/corpus/timeline.json` holds every case (Mermaid's conformance corpus, its e2e fixtures,
//! its dev diagrams and the docs' examples) with what Mermaid 13's parser makes of it: rejected,
//! or the model. Regenerate it with `scripts/mermaid_oracle_timeline.mjs` (see
//! `tests/corpus/NOTICE.md`).

mod common;

#[test]
fn matches_mermaid_on_the_whole_corpus() {
    common::conformance("timeline", |s| diagrid::timeline::parse(s).map(|d| serde_json::to_value(&d).unwrap()));
}

#[test]
fn never_panics_on_truncated_text() {
    common::truncations("timeline", |s| {
        let _ = diagrid::timeline::parse(s);
    });
}
