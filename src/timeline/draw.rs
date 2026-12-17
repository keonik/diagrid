//! A timeline as SVG, laid out as Mermaid 13 lays it out. Left to right (the default): a row of
//! section bands over a row of period boxes, an axis with an arrow, and under each period its
//! events as a stack of boxes on a dashed line. Top to bottom (`timeline TD`): the periods on the
//! left of a vertical axis, their events on its right, a band for each section across both.
//! Boxes are coloured by section (or, with no sections, by period).

use std::fmt::Write;

use super::{Document, parse_with};
use crate::boardkit::draw::{BOLD, Bounds, Rendered, Tm, attr, config_of, esc, font_data, ms, num, open_svg, plain, text_block, tint, wrap};
use crate::look::Look;
use crate::text::Metrics;

const FONT: f32 = 16.0;
const LH: f32 = FONT * 1.15;
const TITLE_FONT: f32 = 32.0;
/// a box is its text, this much more, and its padding
const HEIGHT_EM: f32 = FONT * 0.55;

struct Lr {
    wrap: f32,
    pad: f32,
    floor: f32,
    pitch: f32,
    trim: f32,
    section_gap: f32,
    axis_gap: f32,
    event_lead: f32,
    event_axis: f32,
    event_min: f32,
    event_gap: f32,
}

const LR: Lr = Lr { wrap: 150.0, pad: 20.0, floor: 20.0, pitch: 200.0, trim: 50.0, section_gap: 50.0, axis_gap: 50.0, event_lead: 200.0, event_axis: 50.0, event_min: 50.0, event_gap: 10.0 };

/// a laid out box: text lines and the box round them
struct Boxed {
    lines: Vec<String>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    slot: usize,
}

fn box_h(lines: &[String], pad: f32) -> f32 {
    lines.len() as f32 * LH + HEIGHT_EM + pad
}

/// parse, lay out and draw a timeline. `theme` is a preset name or a theme file (see
/// [`crate::look`]), with the diagram's own `themeVariables` on top. `fast` changes nothing: the
/// layout is linear already.
pub fn render(src: &str, theme: &str, _fast: bool) -> Result<Rendered, String> {
    let t0 = crate::clock::Instant::now();
    let look = Look::resolve(Some(theme), Some(src), "paper")?;
    let doc = parse_with(src, usize::MAX, usize::MAX)?;
    let all = config_of(src);
    let conf = all.get("timeline").and_then(|v| v.as_object());
    let left_margin = conf.and_then(|m| m.get("leftMargin")).and_then(|v| v.as_f64()).filter(|v| (0.0..=10_000.0).contains(v)).map_or(150.0, |v| v as f32);
    let padding = conf.and_then(|m| m.get("padding")).and_then(|v| v.as_f64()).filter(|v| (0.0..=10_000.0).contains(v)).map_or(50.0, |v| v as f32).max(5.0);
    let multicolor = conf.and_then(|m| m.get("disableMulticolor")).and_then(|v| v.as_bool()) != Some(true);
    let metrics = Metrics::new(font_data());
    let tm = Tm::new(&metrics, FONT);
    let tt = Tm::new(&metrics, TITLE_FONT);
    let t1 = t0.elapsed();
    let svg = if doc.direction == "TD" { draw_td(&doc, &look, &tm, &tt, padding, multicolor) } else { draw_lr(&doc, &look, &tm, &tt, left_margin, padding, multicolor) };
    let t2 = t0.elapsed();
    Ok(Rendered { svg, notes: Vec::new(), phases: (ms(t1), 0.0, ms(t2 - t1)) })
}

fn slot_of(doc: &Document, i: usize, multicolor: bool) -> usize {
    if !doc.sections.is_empty() { doc.periods[i].section.unwrap_or(0) } else if multicolor { i } else { 0 }
}

fn draw_box(o: &mut String, b: &Boxed, look: &Look, dark: bool) {
    let col = look.series(b.slot);
    let fill = tint(look, &col, if dark { 0.22 } else { 0.13 });
    o.push_str("<rect");
    attr(o, "x", b.x);
    attr(o, "y", b.y);
    attr(o, "width", b.w);
    attr(o, "height", b.h);
    let _ = write!(o, " fill=\"{fill}\" stroke=\"{col}\" stroke-width=\"2\"/>");
    text_block(o, &b.lines, b.x + b.w / 2.0, b.y + b.h / 2.0, FONT, LH, "middle", &look.text, true);
}

fn arrow(o: &mut String, x: f32, y: f32, dx: f32, dy: f32, w: f32, color: &str) {
    // a head of Mermaid's proportions: 5 widths back, 2 either side
    let (px, py) = (-dy, dx);
    let pt = |along: f32, across: f32| (x + dx * along * w + px * across * w, y + dy * along * w + py * across * w);
    let (l, r, t) = (pt(-5.0, -2.0), pt(-5.0, 2.0), pt(1.0, 0.0));
    o.push_str("<path d=\"M");
    num(o, l.0);
    o.push(',');
    num(o, l.1);
    o.push('L');
    num(o, r.0);
    o.push(',');
    num(o, r.1);
    o.push('L');
    num(o, t.0);
    o.push(',');
    num(o, t.1);
    let _ = write!(o, "Z\" fill=\"{color}\"/>");
}

fn line(o: &mut String, x1: f32, y1: f32, x2: f32, y2: f32, w: f32, color: &str, dash: bool) {
    o.push_str("<line");
    attr(o, "x1", x1);
    attr(o, "y1", y1);
    attr(o, "x2", x2);
    attr(o, "y2", y2);
    let _ = write!(o, " stroke=\"{color}\" stroke-width=\"{w}\"");
    if dash {
        o.push_str(" stroke-dasharray=\"5 5\"");
    }
    o.push_str("/>");
}

fn title_text(o: &mut String, b: &mut Bounds, tt: &Tm, look: &Look, text: &str, x: f32, base: f32) {
    let lines = wrap(tt, true, &plain(text), f32::INFINITY);
    let last = lines.len().saturating_sub(1) as f32;
    for (i, l) in lines.iter().enumerate() {
        o.push_str("<text");
        attr(o, "x", x);
        attr(o, "y", base + (i as f32 - last) * TITLE_FONT * 1.15);
        let _ = write!(o, " font-size=\"{TITLE_FONT}\" font-weight=\"bold\" fill=\"{}\">", look.text);
        esc(l, o);
        o.push_str("</text>");
    }
    if !lines.is_empty() {
        b.rect(x, base - last * TITLE_FONT * 1.15 - TITLE_FONT * 0.85, tt.widest(&lines, true), (last + 1.0) * TITLE_FONT * 1.15);
    }
}

fn draw_lr(doc: &Document, look: &Look, tm: &Tm, tt: &Tm, left_margin: f32, padding: f32, multicolor: bool) -> String {
    let lr = &LR;
    let np = doc.periods.len();
    let box_w = lr.wrap + 2.0 * lr.pad;
    let left = 50.0 + left_margin;
    let top = 50.0 + if doc.title.is_some() { 50.0 } else { 0.0 };

    let plabels: Vec<Vec<String>> = doc.periods.iter().map(|p| wrap(tm, true, &plain(&p.text), lr.wrap)).collect();
    let elabels: Vec<Vec<Vec<String>>> = doc.periods.iter().map(|p| p.events.iter().map(|e| wrap(tm, true, &plain(&e.text), lr.wrap)).collect()).collect();
    let over = |l: &[String]| (tm.widest(l, true) - lr.wrap).max(0.0);
    let mut task_h = 0.0f32;
    for l in &plabels {
        task_h = task_h.max(box_h(l, lr.pad) + lr.floor);
    }
    let slabels_probe: Vec<Vec<String>> = doc.sections.iter().map(|s| wrap(tm, true, &plain(&s.text), lr.wrap)).collect();
    let section_floor = slabels_probe.iter().map(|l| box_h(l, lr.pad) + lr.floor).fold(0.0, f32::max);
    let mut stack = 0.0f32;
    for ls in &elabels {
        let mut sum: f32 = ls.iter().map(|l| box_h(l, lr.pad)).sum();
        if !ls.is_empty() {
            sum += (ls.len() - 1) as f32 * lr.event_gap;
        }
        stack = stack.max(sum);
    }

    // columns: periods in groups (no section, then each section), widened by wide text
    let mut extra: Vec<f32> = (0..np).map(|i| elabels[i].iter().map(|l| over(l)).fold(over(&plabels[i]), f32::max)).collect();
    let mut groups: Vec<(Option<usize>, Vec<usize>)> = vec![];
    let lead: Vec<usize> = (0..np).filter(|&i| doc.periods[i].section.is_none()).collect();
    if !lead.is_empty() {
        groups.push((None, lead));
    }
    for s in 0..doc.sections.len() {
        groups.push((Some(s), (0..np).filter(|&i| doc.periods[i].section == Some(s)).collect()));
    }
    let mut section_lines: Vec<Vec<String>> = vec![vec![]; doc.sections.len()];
    let mut empty_extra = vec![0.0f32; doc.sections.len()];
    for (s, ps) in &groups {
        let Some(s) = *s else { continue };
        let cols = ps.len().max(1) as f32;
        let mut w = lr.pitch * cols - lr.trim;
        for &i in ps {
            w += extra[i];
        }
        let lines = wrap(tm, true, &plain(&doc.sections[s].text), w);
        let share = (tm.widest(&lines, true) - w).max(0.0) / cols;
        section_lines[s] = lines;
        if share > 0.0 {
            if ps.is_empty() {
                empty_extra[s] = share;
            }
            for &i in ps {
                extra[i] += share;
            }
        }
    }
    let mut col_x = vec![0.0f32; np];
    let mut sbox: Vec<(usize, f32, f32, Vec<usize>)> = vec![];
    let mut x = left;
    for (s, ps) in &groups {
        let start = x;
        if ps.is_empty() {
            x += lr.pitch + s.map_or(0.0, |s| empty_extra[s]);
        }
        for &i in ps {
            col_x[i] = x;
            x += lr.pitch + extra[i];
        }
        if let Some(s) = s {
            sbox.push((*s, start, x - start, ps.clone()));
        }
    }
    let mut section_row = 0.0f32;
    let sh: Vec<f32> = sbox
        .iter()
        .map(|(s, ..)| {
            let h = box_h(&section_lines[*s], lr.pad).max(section_floor);
            section_row = section_row.max(h);
            h
        })
        .collect();

    let period_top = if doc.sections.is_empty() { top } else { top + section_row + lr.section_gap };
    let period_bottom = period_top + task_h;
    let axis_y = period_bottom + lr.axis_gap;
    let events_top = (period_top + lr.event_lead).max(axis_y + lr.event_axis);
    let connector_end = period_bottom + (events_top - period_top) + stack;

    let mut o = String::with_capacity(1024 + np * 600);
    let mut body = String::with_capacity(512 + np * 800);
    let mut bd = Bounds::new();
    let dark = look.dark;
    // sections
    for (k, (s, sx, span, _)) in sbox.iter().enumerate() {
        let b = Boxed { lines: section_lines[*s].clone(), x: *sx, y: top, w: span - lr.trim + 2.0 * lr.pad, h: sh[k], slot: *s };
        draw_box(&mut body, &b, look, dark);
        bd.rect(b.x, b.y, b.w, b.h);
    }
    // periods, connectors, events
    let conn = look.text.clone();
    for i in 0..np {
        let slot = slot_of(doc, i, multicolor);
        let w = box_w + extra[i];
        let cx = col_x[i] + w / 2.0;
        line(&mut body, cx, period_bottom, cx, connector_end, 2.0, &conn, true);
        arrow(&mut body, cx, connector_end, 0.0, 1.0, 2.0, &conn);
        bd.rect(cx - 5.0, period_bottom, 10.0, connector_end - period_bottom + 4.0);
        let b = Boxed { lines: plabels[i].clone(), x: col_x[i], y: period_top, w, h: task_h, slot };
        draw_box(&mut body, &b, look, dark);
        bd.rect(b.x, b.y, b.w, b.h);
        let mut y = events_top;
        for l in &elabels[i] {
            let h = box_h(l, lr.pad).max(lr.event_min);
            let e = Boxed { lines: l.clone(), x: col_x[i], y, w, h, slot };
            draw_box(&mut body, &e, look, dark);
            bd.rect(e.x, e.y, e.w, e.h);
            y += h + lr.event_gap;
        }
    }
    // the axis
    let (bx, _, bw, _) = bd.fixed();
    let axis_end = (bw + 3.0 * left_margin).max(bx + bw);
    line(&mut body, left_margin, axis_y, axis_end, axis_y, 2.0, &conn, false);
    arrow(&mut body, axis_end, axis_y, 1.0, 0.0, 2.0, &conn);
    bd.rect(left_margin, axis_y - 5.0, axis_end - left_margin + 3.0, 10.0);
    if let Some(t) = &doc.title {
        title_text(&mut body, &mut bd, tt, look, t, left, top - 30.0);
    }
    let (x, y, w, h) = bd.fixed();
    open_svg(&mut o, look, (x - padding, y - padding, w + 2.0 * padding, h + 2.0 * padding), FONT, &doc.acc_title, &doc.acc_descr);
    o.push_str(&body);
    o.push_str("</svg>");
    o
}

fn draw_td(doc: &Document, look: &Look, tm: &Tm, tt: &Tm, padding: f32, multicolor: bool) -> String {
    const PERIOD_WRAP: f32 = 200.0;
    const EVENT_WRAP: f32 = 300.0;
    const PAD: f32 = 5.0;
    const ROW_GAP: f32 = 30.0;
    const SECTION_GAP: f32 = 20.0;
    let np = doc.periods.len();
    let x0 = 50.0;
    let top = 50.0 + if doc.title.is_some() { 50.0 } else { 0.0 };
    let period_w = PERIOD_WRAP + 2.0 * PAD;
    let event_w = EVENT_WRAP + 2.0 * PAD;
    let axis_x = x0 + period_w + 20.0;
    let event_x = axis_x + 50.0;
    let total_w = event_x + event_w - x0;

    let mut o = String::with_capacity(1024 + np * 600);
    let mut body = String::with_capacity(512 + np * 800);
    let mut axis = String::new();
    let mut bd = Bounds::new();
    let dark = look.dark;
    let conn = look.text.clone();
    let mut y = top;
    let mut shown_section: Option<usize> = None;
    let mut first = true;
    let mut sections_done = vec![false; doc.sections.len()];
    let band = |body: &mut String, bd: &mut Bounds, y: &mut f32, s: usize| {
        let lines = wrap(tm, true, &plain(&doc.sections[s].text), total_w - 2.0 * PAD);
        let h = box_h(&lines, PAD);
        let b = Boxed { lines, x: x0, y: *y, w: total_w, h, slot: s };
        draw_box(body, &b, look, dark);
        bd.rect(b.x, b.y, b.w, b.h);
        *y += h + SECTION_GAP;
    };
    // sections with no period still get their band, in order
    for i in 0..=np {
        let want = if i < np { doc.periods[i].section } else { None };
        if i < np {
            if let Some(s) = want {
                if shown_section != Some(s) {
                    // bands of earlier sections that hold no period
                    for e in shown_section.map_or(0, |p| p + 1)..s {
                        if !sections_done[e] {
                            if !first {
                                y += ROW_GAP - SECTION_GAP;
                            }
                            band(&mut body, &mut bd, &mut y, e);
                            sections_done[e] = true;
                        }
                    }
                    if !first {
                        y += ROW_GAP - SECTION_GAP;
                    }
                    band(&mut body, &mut bd, &mut y, s);
                    sections_done[s] = true;
                    shown_section = Some(s);
                    first = false;
                }
            }
            let p = &doc.periods[i];
            let slot = slot_of(doc, i, multicolor);
            let pl = wrap(tm, true, &plain(&p.text), PERIOD_WRAP);
            let ph = box_h(&pl, PAD);
            let els: Vec<(Vec<String>, f32)> = p.events.iter().map(|e| { let l = wrap(tm, true, &plain(&e.text), EVENT_WRAP); let h = box_h(&l, PAD); (l, h) }).collect();
            let stack: f32 = els.iter().map(|e| e.1).sum::<f32>() + els.len().saturating_sub(1) as f32 * 10.0;
            let row = ph.max(stack);
            if !first {
                y += if shown_section.is_some() && i > 0 && doc.periods[i - 1].section == p.section { ROW_GAP } else { 0.0 };
            }
            first = false;
            let pb = Boxed { lines: pl, x: x0, y: y + (row - ph) / 2.0, w: period_w, h: ph, slot };
            draw_box(&mut body, &pb, look, dark);
            bd.rect(pb.x, pb.y, pb.w, pb.h);
            let mut ey = y + (row - stack) / 2.0;
            for (l, h) in els {
                let e = Boxed { lines: l, x: event_x, y: ey, w: event_w, h, slot };
                draw_box(&mut body, &e, look, dark);
                bd.rect(e.x, e.y, e.w, e.h);
                line(&mut body, axis_x, ey + h / 2.0, event_x - 4.0, ey + h / 2.0, 2.0, &conn, true);
                arrow(&mut body, event_x, ey + h / 2.0, 1.0, 0.0, 2.0, &conn);
                ey += h + 10.0;
            }
            y += row;
        } else {
            // sections after the last period that hold none
            for e in shown_section.map_or(0, |p| p + 1)..doc.sections.len() {
                if !sections_done[e] {
                    if !first {
                        y += ROW_GAP;
                    }
                    band(&mut body, &mut bd, &mut y, e);
                    y -= SECTION_GAP;
                    first = false;
                }
            }
        }
    }
    let axis_end = y + 40.0;
    line(&mut axis, axis_x, top - 5.0, axis_x, axis_end, 2.0, &conn, false);
    arrow(&mut axis, axis_x, axis_end, 0.0, 1.0, 2.0, &conn);
    bd.rect(axis_x - 5.0, top - 5.0, 10.0, axis_end - top + 10.0);
    if let Some(t) = &doc.title {
        title_text(&mut body, &mut bd, tt, look, t, x0, top - 30.0);
    }
    let (x, y, w, h) = bd.fixed();
    open_svg(&mut o, look, (x - padding, y - padding, w + 2.0 * padding, h + 2.0 * padding), FONT, &doc.acc_title, &doc.acc_descr);
    o.push_str(&axis);
    o.push_str(&body);
    o.push_str("</svg>");
    let _ = BOLD;
    o
}
