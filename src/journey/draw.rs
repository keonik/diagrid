//! A user journey as SVG, laid out as Mermaid 13 lays it out: a legend of the actors at the left,
//! a band for each section above its tasks, a box for each task with a dot for each actor in it, a
//! dashed line from each task down to a face that stands at its score, and an arrow along the
//! bottom of the boxes.

use std::fmt::Write;

use super::{Document, parse_with};
use crate::boardkit::draw::{Bounds, Rendered, Tm, attr, config_of, esc, font_data, ms, num, open_svg, plain, text_block, tint, wrap};
use crate::look::Look;
use crate::text::Metrics;

const FONT: f32 = 14.0;
const TITLE_FONT: f32 = 28.0;
const LH: f32 = FONT * 1.15;
/// bands and tasks are drawn in one of this many colours
const SLOTS: usize = 8;
const RADIUS: f32 = 3.0;
const FACE_R: f32 = 15.0;

struct Cfg {
    margin_x: f32,
    margin_y: f32,
    left: f32,
    max_label: f32,
    width: f32,
    height: f32,
    gap: f32,
    pad: f32,
}

impl Cfg {
    fn new(src: &str) -> Cfg {
        let all = config_of(src);
        let j = all.get("journey").and_then(|v| v.as_object());
        let get = |k: &str, d: f32| j.and_then(|m| m.get(k)).and_then(|v| v.as_f64()).filter(|v| (0.0..=10_000.0).contains(v)).map_or(d, |v| v as f32);
        Cfg {
            margin_x: get("diagramMarginX", 50.0),
            margin_y: get("diagramMarginY", 10.0),
            left: get("leftMargin", 150.0),
            max_label: get("maxLabelWidth", 360.0),
            width: get("width", 150.0),
            height: get("height", 50.0),
            gap: get("taskMargin", 50.0),
            pad: get("boxTextMargin", 5.0),
        }
    }
}

/// the score a face is drawn at: the middle for NaN, the rest clamped to 0..5
fn drawn(score: Option<f64>) -> f32 {
    match score {
        None => 3.0,
        Some(s) => s.clamp(0.0, 5.0) as f32,
    }
}

/// `d` of a smile or a frown: a half ring open towards the face's centre
fn arc_band(o: &mut String, cx: f32, cy: f32, up: bool) {
    let (outer, inner) = (FACE_R / 2.0, FACE_R / 2.2);
    let from = if up { 1.0 } else { -1.0 };
    o.push('M');
    num(o, cx + from * outer);
    o.push(',');
    num(o, cy);
    o.push('A');
    num(o, outer);
    o.push(',');
    num(o, outer);
    o.push_str(" 0 1,1 ");
    num(o, cx - from * outer);
    o.push(',');
    num(o, cy);
    o.push('L');
    num(o, cx - from * inner);
    o.push(',');
    num(o, cy);
    o.push('A');
    num(o, inner);
    o.push(',');
    num(o, inner);
    o.push_str(" 0 1,0 ");
    num(o, cx + from * inner);
    o.push(',');
    num(o, cy);
    o.push('Z');
}

/// parse, lay out and draw a user journey. `theme` is a preset name or a theme file (see
/// [`crate::look`]), with the diagram's own `themeVariables` on top. `fast` changes nothing: the
/// layout is linear already.
pub fn render(src: &str, theme: &str, _fast: bool) -> Result<Rendered, String> {
    let t0 = crate::clock::Instant::now();
    let look = Look::resolve(Some(theme), Some(src), "paper")?;
    let doc = parse_with(src, usize::MAX, usize::MAX)?;
    let cfg = Cfg::new(src);
    let metrics = Metrics::new(font_data());
    let tm = Tm::new(&metrics, FONT);
    let tt = Tm::new(&metrics, TITLE_FONT);
    let t1 = t0.elapsed();
    let svg = draw(&doc, &cfg, &look, &tm, &tt);
    let t2 = t0.elapsed();
    let mut notes = Vec::new();
    let bad = doc.tasks.iter().filter(|t| t.score_value().is_none_or(|s| !(0.0..=5.0).contains(&s))).count();
    if bad > 0 {
        notes.push(format!("{bad} scores are outside 0 to 5 (or not numbers): their faces are drawn at the nearest end, or at 3"));
    }
    Ok(Rendered { svg, notes, phases: (ms(t1), 0.0, ms(t2 - t1)) })
}

fn draw(doc: &Document, cfg: &Cfg, look: &Look, tm: &Tm, tt: &Tm) -> String {
    let mut o = String::with_capacity(1024 + doc.tasks.len() * 900);
    let mut b = Bounds::new();
    let n = doc.tasks.len();

    // actors, in the order of the sorted list, each with a colour
    let slot_of = |a: &str| doc.actors.iter().position(|x| x == a).unwrap_or(0);
    let actors: Vec<(usize, &String)> = doc.actors.iter().enumerate().filter(|(_, a)| !a.is_empty()).collect();
    let legend: Vec<Vec<String>> = actors.iter().map(|(_, a)| wrap(tm, false, &plain(a), cfg.max_label)).collect();
    let widest = legend.iter().map(|l| tm.widest(l, false)).fold(0.0, f32::max);
    let inset = 2.0 * cfg.pad;
    let left = if actors.is_empty() { cfg.left } else { cfg.left.max(40.0 + inset + widest + inset) };

    // task widths: a task is as wide as its text needs, at least `width`; a section wider than
    // its tasks spreads the extra over them
    let names: Vec<Vec<String>> = doc.tasks.iter().map(|t| wrap(tm, false, &plain(&t.name), cfg.width)).collect();
    let mut widths: Vec<f32> = names.iter().map(|l| tm.widest(l, false).max(cfg.width)).collect();
    // runs of tasks in a section of the same name
    let mut runs: Vec<(usize, usize)> = vec![];
    let mut last = "";
    for (i, t) in doc.tasks.iter().enumerate() {
        if t.section == last {
            continue;
        }
        last = &t.section;
        let mut e = i + 1;
        while doc.tasks.get(e).is_some_and(|x| x.section == t.section) {
            e += 1;
        }
        runs.push((i, e));
    }
    let mut run_text: Vec<Vec<String>> = Vec::with_capacity(runs.len());
    for &(i, e) in &runs {
        let mut w = (e - i - 1) as f32 * cfg.gap;
        w += widths[i..e].iter().sum::<f32>();
        let lines = wrap(tm, false, &plain(&doc.tasks[i].section), w);
        let extra = (tm.widest(&lines, false) - w) / (e - i) as f32;
        if extra > 0.0 {
            for x in &mut widths[i..e] {
                *x += extra;
            }
        }
        run_text.push(lines);
    }
    let h_of = |lines: &[String]| (lines.len() as f32 * LH).max(0.0);
    let band_grow = run_text.iter().map(|l| (h_of(l) - cfg.height).max(0.0)).fold(0.0, f32::max);
    let name_grow = names.iter().map(|l| (h_of(l) - cfg.height).max(0.0)).fold(0.0, f32::max);
    let drop_tasks = band_grow;
    let drop_faces = band_grow + name_grow;
    let task_y = 2.0 * cfg.height + cfg.margin_y + drop_tasks;

    // legend
    let mut body = String::with_capacity(512 + n * 800);
    let mut y = 60.0;
    for ((slot, a), lines) in actors.iter().zip(&legend) {
        let col = look.series(*slot);
        let _ = write!(body, "<circle");
        attr(&mut body, "cx", 20.0);
        attr(&mut body, "cy", y);
        attr(&mut body, "r", 7.0);
        let _ = write!(body, " fill=\"{col}\" stroke=\"{}\" stroke-width=\"1\"/>", look.text);
        let _ = a;
        text_block(&mut body, lines, 40.0 + inset, y + 0.0, FONT, LH, "start", &look.text, false);
        let h = h_of(lines).max(20.0);
        b.rect(13.0, y - 7.0, 27.0 + inset + tm.widest(lines, false), 14.0);
        y += h.max(20.0);
    }

    // bands
    let mut x = left;
    let mut slot = 0usize;
    let mut xs: Vec<f32> = Vec::with_capacity(n);
    let mut slots: Vec<usize> = Vec::with_capacity(n);
    let mut band_i = 0usize;
    let mut run = 0usize;
    for (i, t) in doc.tasks.iter().enumerate() {
        if run < runs.len() && runs[run].0 == i {
            let (s, e) = runs[run];
            slot = band_i % SLOTS;
            band_i += 1;
            let mut w = (e - s - 1) as f32 * cfg.gap;
            w += widths[s..e].iter().sum::<f32>();
            let h = cfg.height.max(h_of(&run_text[run]));
            let col = look.series(slot);
            let fill = tint(look, &col, 0.13);
            o_rect(&mut body, x, 50.0, w, h, &fill, &look.node_stroke);
            text_block(&mut body, &run_text[run], x + w / 2.0, 50.0 + h / 2.0, FONT, LH, "middle", &look.text, false);
            b.rect(x, 50.0, w, h);
            run += 1;
        }
        xs.push(x);
        slots.push(slot);
        x += widths[i] + cfg.gap;
        let _ = t;
    }

    // tasks
    for (i, t) in doc.tasks.iter().enumerate() {
        let (x, w) = (xs[i], widths[i]);
        let h = cfg.height.max(h_of(&names[i]));
        let cx = x + w / 2.0;
        let col = look.series(slots[i]);
        let fill = tint(look, &col, 0.13);
        let score = t.score_value();
        let fy = 300.0 + drop_faces + (5.0 - drawn(score)) * 30.0;
        let line_end = (300.0 + drop_faces + 5.0 * 30.0).max(task_y);
        // task line
        let _ = write!(body, "<line");
        attr(&mut body, "x1", cx);
        attr(&mut body, "y1", task_y);
        attr(&mut body, "x2", cx);
        attr(&mut body, "y2", line_end);
        let _ = write!(body, " stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"4 2\"/>", look.text);
        // face
        let _ = write!(body, "<circle");
        attr(&mut body, "cx", cx);
        attr(&mut body, "cy", fy);
        attr(&mut body, "r", FACE_R);
        let _ = write!(body, " fill=\"{}\" stroke=\"{}\" stroke-width=\"2\"/>", look.node_fill, look.line);
        for side in [-1.0f32, 1.0] {
            let _ = write!(body, "<circle");
            attr(&mut body, "cx", cx + side * FACE_R / 3.0);
            attr(&mut body, "cy", fy - FACE_R / 3.0);
            attr(&mut body, "r", 1.5);
            let _ = write!(body, " fill=\"{0}\" stroke=\"{0}\" stroke-width=\"2\"/>", look.text);
        }
        match score {
            Some(s) if s > 3.0 => {
                let _ = write!(body, "<path d=\"");
                arc_band(&mut body, cx, fy + 2.0, true);
                let _ = write!(body, "\" fill=\"{0}\" stroke=\"{0}\" stroke-width=\"1\"/>", look.text);
            }
            Some(s) if s < 3.0 => {
                let _ = write!(body, "<path d=\"");
                arc_band(&mut body, cx, fy + 7.0, false);
                let _ = write!(body, "\" fill=\"{0}\" stroke=\"{0}\" stroke-width=\"1\"/>", look.text);
            }
            _ => {
                let _ = write!(body, "<path d=\"M");
                num(&mut body, cx - 5.0);
                body.push(',');
                num(&mut body, fy + 7.0);
                body.push('L');
                num(&mut body, cx + 5.0);
                body.push(',');
                num(&mut body, fy + 7.0);
                let _ = write!(body, "\" fill=\"none\" stroke=\"{}\" stroke-width=\"1\"/>", look.text);
            }
        }
        b.rect(cx - FACE_R - 1.0, fy - FACE_R - 1.0, 2.0 * FACE_R + 2.0, 2.0 * FACE_R + 2.0);
        b.rect(cx, task_y, 0.0, line_end - task_y);
        // box and its text
        o_rect(&mut body, x, task_y, w, h, &fill, &look.node_stroke);
        b.rect(x, task_y, w, h);
        let mut k = 0;
        for p in &t.people {
            if p.is_empty() {
                continue;
            }
            let c = look.series(slot_of(p));
            let _ = write!(body, "<circle");
            attr(&mut body, "cx", x + 14.0 + k as f32 * 10.0);
            attr(&mut body, "cy", task_y);
            attr(&mut body, "r", 7.0);
            let _ = write!(body, " fill=\"{c}\" stroke=\"{}\" stroke-width=\"1\"><title>", look.text);
            esc(p, &mut body);
            body.push_str("</title></circle>");
            b.rect(x + 7.0 + k as f32 * 10.0, task_y - 7.0, 14.0, 14.0);
            k += 1;
        }
        text_block(&mut body, &names[i], cx, task_y + h / 2.0, FONT, LH, "middle", &look.text, false);
    }

    // the activity arrow
    let end = xs.last().zip(widths.last()).map_or(left, |(x, w)| x + w);
    let tip = end + cfg.gap;
    let ay = 4.0 * cfg.height + drop_faces;
    let x2 = tip - 4.0;
    let _ = write!(body, "<line");
    attr(&mut body, "x1", left);
    attr(&mut body, "y1", ay);
    attr(&mut body, "x2", x2);
    attr(&mut body, "y2", ay);
    let _ = write!(body, " stroke=\"{}\" stroke-width=\"4\"/>", look.text);
    let _ = write!(body, "<path d=\"M");
    num(&mut body, x2 - 20.0);
    body.push(',');
    num(&mut body, ay - 8.0);
    body.push('L');
    num(&mut body, x2 - 20.0);
    body.push(',');
    num(&mut body, ay + 8.0);
    body.push('L');
    num(&mut body, tip);
    body.push(',');
    num(&mut body, ay);
    let _ = write!(body, "Z\" fill=\"{}\"/>", look.text);
    b.rect(left, ay - 8.0, tip - left, 16.0);

    // the title
    if let Some(title) = &doc.title {
        let lines = wrap(tt, true, &plain(title), f32::INFINITY);
        let lines = if lines.is_empty() { vec![] } else { lines };
        let last = lines.len().saturating_sub(1) as f32;
        for (i, l) in lines.iter().enumerate() {
            let _ = write!(body, "<text");
            attr(&mut body, "x", left);
            attr(&mut body, "y", 25.0 + (i as f32 - last) * TITLE_FONT * 1.15);
            let _ = write!(body, " font-size=\"{TITLE_FONT}\" font-weight=\"bold\" fill=\"{}\">", look.text);
            esc(l, &mut body);
            body.push_str("</text>");
        }
        b.rect(left, 25.0 - last * TITLE_FONT * 1.15 - TITLE_FONT * 0.85, tt.widest(&lines, true), (last + 1.0) * TITLE_FONT * 1.15);
    }

    let (bx, by, bw, bh) = b.fixed();
    let view = (bx - cfg.margin_x, by - cfg.margin_y, bw + 2.0 * cfg.margin_x, bh + 2.0 * cfg.margin_y);
    open_svg(&mut o, look, view, FONT, &doc.acc_title, &doc.acc_descr);
    o.push_str(&body);
    o.push_str("</svg>");
    o
}

fn o_rect(o: &mut String, x: f32, y: f32, w: f32, h: f32, fill: &str, stroke: &str) {
    o.push_str("<rect");
    attr(o, "x", x);
    attr(o, "y", y);
    attr(o, "width", w);
    attr(o, "height", h);
    let _ = write!(o, " rx=\"{RADIUS}\" ry=\"{RADIUS}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1\"/>");
}
