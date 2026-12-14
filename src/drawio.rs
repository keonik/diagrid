//! `.drawio` export (draw.io / diagrams.net, and anything that imports its files: Confluence,
//! VS Code, Lucidchart, Visio).
//!
//! Every table is one container (a `swimlane` with the table name as its title) holding a cell
//! per row and column, so the rows move with the table. Every relation is an edge between the
//! two containers with draw.io's own ER arrow heads (`ERmandOne`, `ERzeroToOne`, `ERoneToMany`,
//! `ERzeroToMany`), pinned to the points where the route leaves and enters each table and
//! carrying the route's bends as waypoints. The file is plain, uncompressed XML.

use crate::parse::Card;
use crate::render::{Scene, FONT, HEAD_H, ROW_H};
use std::fmt::Write;

const PAD: f32 = 10.0;

/// XML attribute text
fn xml(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\n' | '\r' | '\t' => o.push(' '),
            c if (c as u32) < 0x20 => {}
            c => o.push(c),
        }
    }
    o
}

fn arrow(c: Card) -> &'static str {
    match c {
        Card::One => "ERmandOne",
        Card::ZeroOne => "ERzeroToOne",
        Card::OneMany => "ERoneToMany",
        Card::ZeroMany => "ERzeroToMany",
        Card::None => "none",
        Card::Arrow => "classic",
    }
}

fn r1(v: f32) -> String {
    let v = (v * 10.0).round() / 10.0;
    if v == v.trunc() { format!("{}", v as i64) } else { format!("{v}") }
}

pub fn write(s: &Scene) -> String {
    let t = s.theme;
    let (mut w, mut h) = (0.0f32, 0.0f32);
    for (i, b) in s.boxes.iter().enumerate() {
        w = w.max(s.pos[i].0 + b.size.w);
        h = h.max(s.pos[i].1 + b.size.h);
    }
    for e in s.edges {
        for p in &e.pts {
            w = w.max(p.0);
            h = h.max(p.1);
        }
    }
    let mut o = String::new();
    let _ = write!(o, "<mxfile host=\"diagrid\" version=\"1\" type=\"device\"><diagram id=\"erd\" name=\"ERD\"><mxGraphModel dx=\"{}\" dy=\"{}\" grid=\"0\" gridSize=\"10\" guides=\"1\" tooltips=\"1\" connect=\"1\" arrows=\"1\" fold=\"1\" page=\"0\" pageScale=\"1\" pageWidth=\"{}\" pageHeight=\"{}\" background=\"{}\" math=\"0\" shadow=\"0\"><root><mxCell id=\"0\"/><mxCell id=\"1\" parent=\"0\"/>", r1(w + 40.0), r1(h + 40.0), r1(w + 40.0), r1(h + 40.0), t.bg);

    // relations first, so the tables are drawn over their ends
    for (k, (e, r)) in s.edges.iter().zip(&s.model.rels).enumerate() {
        let (a, b) = (r.a, r.b);
        let pin = |i: usize, p: (f32, f32)| {
            let (x, y) = s.pos[i];
            let bx = &s.boxes[i];
            (((p.0 - x) / bx.size.w).clamp(0.0, 1.0), ((p.1 - y) / bx.size.h).clamp(0.0, 1.0))
        };
        let (ex, ey) = pin(a, e.pts[0]);
        let (nx, ny) = pin(b, *e.pts.last().unwrap());
        let mut style = format!(
            "edgeStyle=none;html=1;rounded=0;strokeColor={};strokeWidth=1.5;fontColor={};fontSize=12;labelBackgroundColor={};startArrow={};endArrow={};startFill=0;endFill=0;startSize=14;endSize=14;exitX={:.4};exitY={:.4};exitDx=0;exitDy=0;exitPerimeter=0;entryX={:.4};entryY={:.4};entryDx=0;entryDy=0;entryPerimeter=0;",
            t.line,
            t.ink,
            t.label_bg,
            arrow(r.ca),
            arrow(r.cb),
            ex,
            ey,
            nx,
            ny
        );
        if r.dashed {
            style.push_str("dashed=1;");
        }
        let _ = write!(o, "<mxCell id=\"r{k}\" value=\"{}\" style=\"{style}\" edge=\"1\" parent=\"1\" source=\"e{a}\" target=\"e{b}\"><mxGeometry relative=\"1\" as=\"geometry\">", xml(&r.label));
        // the route's bends; its first and last points are the pinned ends
        if e.pts.len() > 2 {
            o.push_str("<Array as=\"points\">");
            for p in &e.pts[1..e.pts.len() - 1] {
                let _ = write!(o, "<mxPoint x=\"{}\" y=\"{}\"/>", r1(p.0), r1(p.1));
            }
            o.push_str("</Array>");
        }
        o.push_str("</mxGeometry></mxCell>");
    }

    for (i, e) in s.model.entities.iter().enumerate() {
        let (b, (x, y)) = (&s.boxes[i], s.pos[i]);
        let tone = t.tone_for(i, e);
        let _ = write!(
            o,
            "<mxCell id=\"e{i}\" value=\"{}\" style=\"swimlane;html=1;fontStyle=1;fontSize={};horizontal=1;startSize={};collapsible=0;whiteSpace=wrap;fillColor={};strokeColor={};fontColor={};swimlaneFillColor={};strokeWidth={};\" vertex=\"1\" parent=\"1\"><mxGeometry x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" as=\"geometry\"/></mxCell>",
            xml(&e.name),
            FONT as i32,
            HEAD_H as i32,
            tone.head,
            tone.stroke,
            tone.ink,
            tone.body,
            tone.width,
            r1(x),
            r1(y),
            r1(b.size.w),
            r1(b.size.h)
        );
        // one cell per row and column; `mark` and `comment` columns only where the table has them
        let cols = [("type", 0.0, b.col_type), ("name", b.col_type, b.col_name), ("mark", b.col_type + b.col_name, b.col_mark), ("comment", b.col_type + b.col_name + b.col_mark, b.col_comment)];
        for (k, a) in e.attrs.iter().enumerate() {
            let fill = if k % 2 == 1 { &tone.stripe } else { &tone.body };
            for (name, cx, cw) in cols {
                if cw <= 0.0 {
                    continue;
                }
                let value = match name {
                    "type" => &a.ty,
                    "name" => &a.name,
                    "mark" => &a.marks,
                    _ => &a.comment,
                };
                let (color, extra) = match name {
                    "mark" => (&tone.mark, format!("fontStyle=1;fontSize={};", (FONT - 2.0) as i32)),
                    "comment" => (&tone.ink, format!("opacity=70;fontSize={};", FONT as i32)),
                    _ => (&tone.ink, format!("fontSize={};", FONT as i32)),
                };
                let _ = write!(
                    o,
                    "<mxCell id=\"e{i}-{k}-{name}\" value=\"{}\" style=\"text;html=1;strokeColor=none;fillColor={fill};align=left;verticalAlign=middle;spacingLeft={};spacingRight=4;overflow=hidden;whiteSpace=nowrap;fontColor={color};{extra}\" vertex=\"1\" parent=\"e{i}\"><mxGeometry x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" as=\"geometry\"/></mxCell>",
                    xml(value),
                    PAD as i32,
                    r1(cx),
                    r1(HEAD_H + ROW_H * k as f32),
                    r1(cw),
                    r1(ROW_H)
                );
            }
        }
        // the vertical dividers between columns, as loose lines inside the table
        if !e.attrs.is_empty() {
            let mut xs = vec![];
            if b.col_name > 0.0 && (b.col_type > 0.0) {
                xs.push(b.col_type);
            }
            if b.col_mark > 0.0 || b.col_comment > 0.0 {
                xs.push(b.col_type + b.col_name);
            }
            if b.col_mark > 0.0 && b.col_comment > 0.0 {
                xs.push(b.col_type + b.col_name + b.col_mark);
            }
            for (d, dx) in xs.iter().enumerate() {
                let _ = write!(
                    o,
                    "<mxCell id=\"e{i}-div{d}\" value=\"\" style=\"endArrow=none;html=1;strokeColor={};strokeWidth=0.75;\" edge=\"1\" parent=\"e{i}\"><mxGeometry relative=\"1\" as=\"geometry\"><mxPoint x=\"{}\" y=\"{}\" as=\"sourcePoint\"/><mxPoint x=\"{}\" y=\"{}\" as=\"targetPoint\"/></mxGeometry></mxCell>",
                    tone.stroke,
                    r1(*dx),
                    r1(HEAD_H),
                    r1(*dx),
                    r1(b.size.h)
                );
            }
        }
    }
    o.push_str("</root></mxGraphModel></diagram></mxfile>");
    o
}
