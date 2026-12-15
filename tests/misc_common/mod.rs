//! Checks shared by the render tests of the small diagram types (info, json, zenuml).
#![allow(dead_code)]

/// a number written as NaN or inf (a standalone word whose neighbours are not letters, so labels
/// and ids such as "info" and "infra" do not count)
pub fn non_finite(svg: &str) -> bool {
    let b = svg.as_bytes();
    ["NaN", "inf"].iter().any(|w| {
        svg.match_indices(w).any(|(i, _)| {
            let before = i.checked_sub(1).map(|j| b[j]);
            let after = b.get(i + w.len()).copied();
            let word = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_alphanumeric());
            !word(before) && !word(after) && matches!(before, Some(b'=' | b'"' | b',' | b' ' | b'-' | b'M' | b'L' | b'Q' | b'V' | b'H') | None) && matches!(after, Some(b'"' | b',' | b' ' | b'L' | b'Q' | b'V' | b'H' | b'Z') | None)
        })
    })
}

fn attr(tag: &str, name: &str) -> Option<f64> {
    let key = format!(" {name}=\"");
    let at = tag.find(&key)? + key.len();
    let end = tag[at..].find('"')? + at;
    tag[at..end].parse().ok()
}

/// the SVG is valid XML (resvg reads it), has no NaN, and every drawn element's coordinates lie
/// inside the viewBox (a small tolerance for strokes). Returns the problem, if any.
pub fn check_svg(svg: &str) -> Option<String> {
    if non_finite(svg) {
        return Some("non-finite number in the SVG".into());
    }
    let opt = resvg::usvg::Options::default();
    if let Err(e) = resvg::usvg::Tree::from_str(svg, &opt, &Default::default()) {
        return Some(format!("invalid svg: {e}"));
    }
    let head = &svg[..svg.find('>')?];
    let vb = head.find("viewBox=\"").map(|i| &head[i + 9..]).and_then(|r| r.split('"').next());
    let v: Vec<f64> = vb?.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    if v.len() != 4 || !v.iter().all(|x| x.is_finite()) || v[2] <= 0.0 || v[3] <= 0.0 {
        return Some(format!("bad viewBox {vb:?}"));
    }
    let (x0, y0, x1, y1) = (v[0] - 2.0, v[1] - 2.0, v[0] + v[2] + 2.0, v[1] + v[3] + 2.0);
    let mut at = 0;
    while let Some(p) = svg[at..].find('<') {
        let start = at + p;
        let Some(q) = svg[start..].find('>') else { break };
        let tag = &svg[start..start + q];
        at = start + q + 1;
        if tag.starts_with("<svg") || tag.starts_with("</") || tag.starts_with("<marker") || tag.starts_with("<pattern") {
            continue;
        }
        if tag.starts_with("<path") {
            // a path of straight lines only: every point inside
            if let Some(d) = tag.find(" d=\"").map(|i| &tag[i + 4..]).and_then(|r| r.split('"').next()) {
                if d.bytes().all(|c| c.is_ascii_digit() || matches!(c, b'M' | b'L' | b'Z' | b'.' | b',' | b'-' | b' ')) {
                    let nums: Vec<f64> = d.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect();
                    for xy in nums.chunks(2) {
                        if xy.len() == 2 && (xy[0] < x0 || xy[0] > x1 || xy[1] < y0 || xy[1] > y1) {
                            return Some(format!("path point {xy:?} outside the viewBox in {tag}"));
                        }
                    }
                }
            }
            continue;
        }
        if tag.starts_with("<g ") {
            if let Some(i) = tag.find("translate(") {
                let nums: Vec<f64> = tag[i + 10..].split(')').next().unwrap_or("").split([',', ' ']).filter_map(|x| x.parse().ok()).collect();
                if nums.len() == 2 && (nums[0] < x0 || nums[0] > x1 || nums[1] < y0 || nums[1] > y1) {
                    return Some(format!("group at {nums:?} outside the viewBox"));
                }
            }
            continue;
        }
        for k in ["x", "x1", "x2", "cx"] {
            if let Some(a) = attr(tag, k) {
                if a < x0 || a > x1 {
                    return Some(format!("{k}={a} outside the viewBox in {tag}"));
                }
            }
        }
        for k in ["y", "y1", "y2", "cy"] {
            if let Some(a) = attr(tag, k) {
                if a < y0 || a > y1 {
                    return Some(format!("{k}={a} outside the viewBox in {tag}"));
                }
            }
        }
        if tag.starts_with("<rect") {
            if let (Some(x), Some(w)) = (attr(tag, "x"), attr(tag, "width")) {
                if x + w > x1 {
                    return Some(format!("rect right edge {} outside the viewBox in {tag}", x + w));
                }
            }
            if let (Some(y), Some(h)) = (attr(tag, "y"), attr(tag, "height")) {
                if y + h > y1 {
                    return Some(format!("rect bottom edge {} outside the viewBox in {tag}", y + h));
                }
            }
        }
    }
    None
}
