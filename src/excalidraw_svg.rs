//! `.excalidraw.svg`: eel's own SVG with the Excalidraw scene embedded, the way Excalidraw's
//! "Embed scene" export does it. The picture is the normal rendering; dropping the file on
//! excalidraw.com (or opening it in the VS Code or Obsidian Excalidraw tools) loads the scene.
//!
//! Upstream format (excalidraw/excalidraw, packages/excalidraw), at commit 0d01218:
//! * `scene/export.ts` `encodeSvgBase64Payload` (~L1249): the payload goes in a `<metadata>`
//!   element as `<!-- payload-type:application/vnd.excalidraw+json -->`, `<!-- payload-version:2 -->`,
//!   `<!-- payload-start -->`, base64 text, `<!-- payload-end -->`. The base64 is of
//!   `JSON.stringify(encode({text}))`, taken as a byte string (version 2: no UTF-8 re-encoding).
//! * `data/encode.ts` `encode` (~L113): `{version:"1", encoding:"bstring", compressed:true,
//!   encoded}` where `encoded` is the zlib (pako `deflate`) bytes of the scene JSON, one char per
//!   byte (so each byte >= 0x80 is a code point U+0080..U+00FF).
//! * `data/encode.ts` `decodeSvgBase64Payload` (~L443) reads it back: finds the markers anywhere
//!   in the text, so eel's own `<metadata id="erd-layout">` block can sit beside it.

use serde_json::json;

const MIME: &str = "application/vnd.excalidraw+json";
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { B64[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

fn unbase64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for b in s.bytes().filter(|b| !b.is_ascii_whitespace() && *b != b'=') {
        acc = acc << 6 | B64.iter().position(|&c| c == b)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// the text Excalidraw puts between `payload-start` and `payload-end` for this scene JSON
fn payload(scene_json: &str) -> String {
    let deflated = miniz_oxide::deflate::compress_to_vec_zlib(scene_json.as_bytes(), 9);
    // a byte string: every byte is one char (U+0000..U+00FF)
    let bstring: String = deflated.iter().map(|&b| b as char).collect();
    let encoded = json!({"version": "1", "encoding": "bstring", "compressed": true, "encoded": bstring});
    // JSON.stringify output goes through btoa as a byte string (payload-version 2): one byte per
    // char, so U+0080..U+00FF are single bytes here, not UTF-8 pairs
    let text = serde_json::to_string(&encoded).expect("payload json");
    let bytes: Vec<u8> = text.chars().map(|c| c as u32 as u8).collect();
    base64(&bytes)
}

/// `svg` with the Excalidraw scene `scene_json` (an `.excalidraw` file's text) embedded
pub fn embed(svg: &str, scene_json: &str) -> String {
    let block = format!("<metadata><!-- payload-type:{MIME} --><!-- payload-version:2 --><!-- payload-start -->{}<!-- payload-end --></metadata>", payload(scene_json));
    // right after the opening <svg ...> tag
    match svg.find("<svg").and_then(|i| svg[i..].find('>').map(|j| i + j + 1)) {
        Some(at) => format!("{}{}{}", &svg[..at], block, &svg[at..]),
        None => format!("{svg}{block}"),
    }
}

/// the scene JSON embedded in an `.excalidraw.svg`, decoded the way `decodeSvgBase64Payload` does
pub fn extract(svg: &str) -> Result<String, String> {
    if !svg.contains(&format!("payload-type:{MIME}")) {
        return Err("no Excalidraw payload".into());
    }
    let start = svg.find("<!-- payload-start -->").ok_or("no payload-start")? + "<!-- payload-start -->".len();
    let end = start + svg[start..].find("<!-- payload-end -->").ok_or("no payload-end")?;
    let version = svg.split("<!-- payload-version:").nth(1).and_then(|s| s.split(' ').next()).unwrap_or("1");
    let bytes = unbase64(svg[start..end].trim()).ok_or("bad base64")?;
    // version 1 is the base64 of UTF-8 text re-encoded; only 2 is written here
    if version != "2" {
        return Err(format!("payload-version {version} is not read here"));
    }
    // atob gives a byte string; JSON.parse reads it as is, so each byte is one char
    let text: String = bytes.iter().map(|&b| b as char).collect();
    let outer: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let encoded = outer["encoded"].as_str().ok_or("no encoded field")?;
    let raw: Vec<u8> = encoded.chars().map(|c| c as u32 as u8).collect();
    if outer["compressed"].as_bool() != Some(true) {
        return String::from_utf8(raw).map_err(|e| e.to_string());
    }
    let inflated = miniz_oxide::inflate::decompress_to_vec_zlib(&raw).map_err(|e| format!("{e:?}"))?;
    String::from_utf8(inflated).map_err(|e| e.to_string())
}

pub fn is_path(path: &str) -> bool {
    path.ends_with(".excalidraw.svg")
}
