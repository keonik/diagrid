//! `treemap.valueFormat` against d3-format: every specifier of Mermaid's table formats every
//! value of it as d3-format does (with Mermaid 13's `$` rules). Regenerate the file with
//! `scripts/mermaid_oracle_treemap_format.mjs`.

use serde_json::Value;

#[test]
fn value_format_matches_d3_format() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/treemap-value-format.json")).unwrap();
    let t: Value = serde_json::from_str(&text).unwrap();
    let values: Vec<f64> = t["values"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| match v {
            Value::String(s) => s.parse::<f64>().unwrap(),
            n => n.as_f64().unwrap(),
        })
        .collect();
    let mut bad = vec![];
    let mut n = 0;
    for s in t["specifiers"].as_array().unwrap() {
        let spec = s.as_str().unwrap();
        let want = t["expected"][spec].as_array().unwrap();
        let f = diagrid::treemap::Format::value_format(spec);
        for (i, &v) in values.iter().enumerate() {
            n += 1;
            let got = f.format(v);
            if got != want[i].as_str().unwrap() {
                bad.push(format!("{spec:?} {v}: {got:?} != {:?}", want[i]));
            }
        }
    }
    eprintln!("{n} formats, {} differ", bad.len());
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
}
