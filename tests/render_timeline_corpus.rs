//! Every timeline Mermaid's parser accepts must also draw: an SVG that is finite (no NaN),
//! valid (resvg reads it) and holds everything it draws inside its view box, in several themes;
//! and absurd inputs must not panic.

mod common;

fn draw(src: &str, theme: &str) -> Result<String, String> {
    diagrid::timeline::render(src, theme, false).map(|r| r.svg)
}

#[test]
fn every_accepted_timeline_draws_a_valid_svg() {
    common::render_corpus("timeline", draw);
}

#[test]
fn absurd_inputs_do_not_panic() {
    common::render_absurd("timeline", |i| match i % 4 { 0 => format!("section S{i}"), 1 => format!("{i} : e{i} : f{i}"), 2 => "x : x".to_string(), _ => format!("{i}") }, draw);
    common::render_absurd("timeline TD", |i| match i % 4 { 0 => format!("section S{i}"), 1 => format!("{i} : e{i} : f{i}"), 2 => "x : x".to_string(), _ => format!("{i}") }, draw);
}
