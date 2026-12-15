//! Every kanban board Mermaid's parser accepts must also draw: an SVG that is finite (no NaN),
//! valid (resvg reads it) and holds everything it draws inside its view box, in several themes;
//! and absurd inputs must not panic.

mod common;

fn draw(src: &str, theme: &str) -> Result<String, String> {
    diagrid::kanban::render(src, theme, false).map(|r| r.svg)
}

#[test]
fn every_accepted_kanban_board_draws_a_valid_svg() {
    common::render_corpus("kanban", draw);
}

#[test]
fn absurd_inputs_do_not_panic() {
    common::render_absurd("kanban", |i| match i % 3 { 0 => format!("  col{i}[Column {i}]"), 1 => format!("    t{i}[Task x]@{{ ticket: T-{i}, assigned: bob, priority: High }}"), _ => format!("    t{i}[x]") }, draw);
    // deeply nested
    let mut s = String::from("kanban\n  a\n");
    for i in 0..400 {
        s.push_str(&format!("{}c{i}\n", " ".repeat(4 + i)));
    }
    let svg = diagrid::kanban::render(&s, "default", false).unwrap().svg;
    let mut problems = vec![];
    common::check_svg("deep", &svg, &mut problems);
    assert!(problems.is_empty(), "{problems:?}");
}
