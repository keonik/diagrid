//! Conformance with Mermaid's user kanban parser, on Mermaid's own test corpus.
//!
//! `tests/corpus/kanban.json` holds every case (Mermaid's conformance corpus, its e2e fixtures,
//! its dev diagrams and the docs' examples) with what Mermaid 13's parser makes of it: rejected,
//! or the model. Regenerate it with `scripts/mermaid_oracle_kanban.mjs` (see
//! `tests/corpus/NOTICE.md`).

mod common;

#[test]
fn matches_mermaid_on_the_whole_corpus() {
    common::conformance("kanban", |s| diagrid::kanban::parse(s).map(|d| serde_json::to_value(&d).unwrap()));
}

#[test]
fn never_panics_on_truncated_text() {
    common::truncations("kanban", |s| {
        let _ = diagrid::kanban::parse(s);
    });
}
