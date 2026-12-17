//! A kanban board as SVG, laid out as Mermaid 13 lays it out: columns side by side, each with
//! its title above a stack of cards; a card is its text with the ticket at the lower left and the
//! assignee at the lower right, and a coloured bar at its left edge for a `Very High`, `High`,
//! `Low` or `Very Low` priority.

use std::fmt::Write;

use super::{Document, Item, parse_with};
use crate::boardkit::draw::{Bounds, Rendered, Tm, attr, config_of, esc, font_data, ms, num, open_svg, plain, text_block, tint, wrap_broken};
use crate::look::{Look, readable};
use crate::text::Metrics;

const FONT: f32 = 14.0;
const LH: f32 = FONT * 1.15;
const TITLE_INSET: f32 = 20.0;
const COLUMN_GAP: f32 = 5.0;
const TITLE_ROW: f32 = 25.0;
const CARD_INSET: f32 = 15.0;
const WRAP_INSET: f32 = 35.0;
const LABEL_INSET: f32 = 10.0;
const CARD_PAD_Y: f32 = 10.0;
const STACK_END: f32 = 30.0;
const STACK_MIN: f32 = 50.0;
const RADIUS: f32 = 5.0;
const BAR_X: f32 = 2.0;
const BAR_W: f32 = 4.0;

/// parse, lay out and draw a kanban board. `theme` is a preset name or a theme file (see
/// [`crate::look`]), with the diagram's own `themeVariables` on top. `fast` changes nothing: the
/// layout is linear already.
pub fn render(src: &str, theme: &str, _fast: bool) -> Result<Rendered, String> {
    let t0 = crate::clock::Instant::now();
    let look = Look::resolve(Some(theme), Some(src), "paper")?;
    let doc = parse_with(src, usize::MAX, usize::MAX)?;
    let all = config_of(src);
    let conf = all.get("kanban").and_then(|v| v.as_object());
    let num_of = |k: &str, d: f32| conf.and_then(|m| m.get(k)).and_then(|v| v.as_f64()).filter(|v| (0.0..=10_000.0).contains(v)).map_or(d, |v| v as f32);
    let section_width = num_of("sectionWidth", 200.0).max(WRAP_INSET + 1.0);
    let padding = num_of("padding", 8.0);
    let base_url = conf.and_then(|m| m.get("ticketBaseUrl")).and_then(|v| v.as_str()).unwrap_or("");
    let metrics = Metrics::new(font_data());
    let tm = Tm::new(&metrics, FONT);
    let t1 = t0.elapsed();
    let svg = draw(&doc, &look, &tm, section_width, padding, base_url);
    let t2 = t0.elapsed();
    let mut notes = Vec::new();
    let icons = doc.items.iter().filter(|i| i.icon.is_some()).count();
    if icons > 0 {
        notes.push(format!("{icons} items have an icon; icons are not drawn"));
    }
    Ok(Rendered { svg, notes, phases: (ms(t1), 0.0, ms(t2 - t1)) })
}

/// `none` for `Medium`, `Very High`, `High`, `Low` and `Very Low` get a bar
fn priority_color(p: &str) -> Option<&'static str> {
    match p {
        "Very High" => Some("#ff0000"),
        "High" => Some("#ffa500"),
        "Low" => Some("#0000ff"),
        "Very Low" => Some("#add8e6"),
        _ => None,
    }
}

/// the link a ticket points to: `ticketBaseUrl` with `#TICKET#` replaced, when it is a web or relative address
fn ticket_url(base: &str, ticket: &str) -> Option<String> {
    if base.is_empty() {
        return None;
    }
    let safe = base.starts_with("http://") || base.starts_with("https://") || base.starts_with('/');
    safe.then(|| base.replace("#TICKET#", ticket))
}

struct Card<'a> {
    item: &'a Item,
    title: Vec<String>,
    ticket: Vec<String>,
    assigned: Vec<String>,
    stacked: bool,
    meta_row: f32,
    h: f32,
}

fn draw(doc: &Document, look: &Look, tm: &Tm, w: f32, padding: f32, base_url: &str) -> String {
    let mut o = String::with_capacity(1024 + doc.items.len() * 700);
    let mut body = String::with_capacity(512 + doc.items.len() * 600);
    let mut bd = Bounds::new();
    let card_w = w - CARD_INSET;
    let wrap_w = w - WRAP_INSET;
    let title_lines: Vec<Vec<String>> = doc.columns.iter().map(|c| wrap_broken(tm, false, &plain(&doc.items[c.item].label), w - TITLE_INSET)).collect();
    let title_row = title_lines.iter().map(|l| (l.len() as f32 * LH + (TITLE_ROW - LH).max(0.0)).max(TITLE_ROW)).fold(TITLE_ROW, f32::max);
    for (k, col) in doc.columns.iter().enumerate() {
        let left = k as f32 * (w + COLUMN_GAP);
        let centre = left + w / 2.0;
        let stack_top = title_row;
        let mut y = stack_top;
        let cards: Vec<Card> = col
            .cards
            .iter()
            .map(|&ci| {
                let item = &doc.items[ci];
                let title = wrap_broken(tm, false, &plain(&item.label), wrap_w);
                let ticket = item.ticket.as_deref().map(|t| wrap_broken(tm, false, &plain(t), wrap_w)).unwrap_or_default();
                let assigned = item.assigned.as_deref().map(|t| wrap_broken(tm, false, &plain(t), wrap_w)).unwrap_or_default();
                let (tw, aw) = (tm.widest(&ticket, false), tm.widest(&assigned, false));
                let stacked = !ticket.is_empty() && !assigned.is_empty() && tw + aw >= card_w - 2.0 * LABEL_INSET;
                let th = ticket.len() as f32 * LH;
                let ah = assigned.len() as f32 * LH;
                let meta_row = if stacked { th + ah } else { th.max(ah) };
                let grow = if stacked { 1.0 } else { 0.5 };
                let h = title.len() as f32 * LH + 2.0 * CARD_PAD_Y + meta_row * grow;
                Card { item, title, ticket, assigned, stacked, meta_row, h }
            })
            .collect();
        let mut card_svg = String::new();
        for c in &cards {
            let cx = centre - card_w / 2.0;
            let top = y;
            card_svg.push_str("<rect");
            attr(&mut card_svg, "x", cx);
            attr(&mut card_svg, "y", top);
            attr(&mut card_svg, "width", card_w);
            attr(&mut card_svg, "height", c.h);
            let _ = write!(card_svg, " rx=\"{RADIUS}\" ry=\"{RADIUS}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>", look.node_fill, look.node_stroke);
            if let Some(p) = c.item.priority.as_deref().and_then(priority_color) {
                let color = readable(p, &look.node_fill, 1.8);
                card_svg.push_str("<line");
                attr(&mut card_svg, "x1", cx + BAR_X);
                attr(&mut card_svg, "y1", top + 2.0);
                attr(&mut card_svg, "x2", cx + BAR_X);
                attr(&mut card_svg, "y2", top + c.h - 2.0);
                let _ = write!(card_svg, " stroke=\"{color}\" stroke-width=\"{BAR_W}\"/>");
            }
            let grow = if c.stacked { 1.0 } else { 0.5 };
            let lift = if c.stacked { 0.0 } else { 0.25 };
            let title_top = top + CARD_PAD_Y - c.meta_row * lift;
            let title_h = c.title.len() as f32 * LH;
            text_block(&mut card_svg, &c.title, cx + LABEL_INSET, title_top + title_h / 2.0, FONT, LH, "start", &look.text, false);
            let meta_top = title_top + title_h;
            if !c.ticket.is_empty() {
                let (x, yy) = (cx + LABEL_INSET, meta_top + c.ticket.len() as f32 * LH / 2.0);
                match c.item.ticket.as_deref().and_then(|t| ticket_url(base_url, t)) {
                    Some(href) => {
                        card_svg.push_str("<a href=\"");
                        esc(&href, &mut card_svg);
                        card_svg.push_str("\" target=\"_blank\" text-decoration=\"underline\">");
                        text_block(&mut card_svg, &c.ticket, x, yy, FONT, LH, "start", &look.text, false);
                        card_svg.push_str("</a>");
                    }
                    None => text_block(&mut card_svg, &c.ticket, x, yy, FONT, LH, "start", &look.text, false),
                }
            }
            if !c.assigned.is_empty() {
                let yy = if c.stacked { meta_top + c.ticket.len() as f32 * LH + c.assigned.len() as f32 * LH / 2.0 } else { meta_top + c.assigned.len() as f32 * LH / 2.0 };
                text_block(&mut card_svg, &c.assigned, cx + card_w - LABEL_INSET, yy, FONT, LH, "end", &look.text, false);
            }
            let _ = grow;
            bd.rect(cx, top, card_w, c.h);
            y += c.h;
        }
        let height = (y - stack_top + STACK_END).max(STACK_MIN) + title_row - TITLE_ROW;
        let col_color = look.series(k);
        let fill = tint(look, &col_color, if look.dark { 0.2 } else { 0.14 });
        body.push_str("<rect");
        attr(&mut body, "x", left);
        attr(&mut body, "y", 0.0);
        attr(&mut body, "width", w);
        attr(&mut body, "height", height);
        let _ = write!(body, " rx=\"{RADIUS}\" ry=\"{RADIUS}\" fill=\"{fill}\" stroke=\"{col_color}\" stroke-width=\"2\"/>");
        bd.rect(left - 1.0, -1.0, w + 2.0, height + 2.0);
        text_block(&mut body, &title_lines[k], centre, (title_lines[k].len() as f32 * LH) / 2.0, FONT, LH, "middle", &look.text, false);
        body.push_str(&card_svg);
    }
    let (x, y, bw, bh) = bd.fixed();
    open_svg(&mut o, look, (x - padding, y - padding, bw + 2.0 * padding, bh + 2.0 * padding), FONT, &doc.acc_title, &doc.acc_descr);
    o.push_str(&body);
    o.push_str("</svg>");
    let _ = num;
    o
}
