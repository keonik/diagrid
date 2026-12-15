//! Every user journey Mermaid's parser accepts must also draw: an SVG that is finite (no NaN),
//! valid (resvg reads it) and holds everything it draws inside its view box, in several themes;
//! and absurd inputs must not panic.

mod common;

fn draw(src: &str, theme: &str) -> Result<String, String> {
    diagrid::journey::render(src, theme, false).map(|r| r.svg)
}

#[test]
fn every_accepted_journey_draws_a_valid_svg() {
    common::render_corpus("journey", draw);
}

#[test]
fn absurd_inputs_do_not_panic() {
    common::render_absurd("journey", |i| match i % 3 { 0 => "section {}".replace("{}", &format!("S{i}")), 1 => format!("x: {}: Me, You", i % 9), _ => format!("Task {i}: 3: A{i}") }, draw);
}
