//! `-o x.excalidraw.svg`: the embedded payload decodes to exactly what `-o x.excalidraw` writes,
//! and the SVG is still the normal picture. Decoding follows Excalidraw's `decodeSvgBase64Payload`.

use std::process::Command;

const ER: &str = "erDiagram\n  USER ||--o{ POST : writes\n  USER { int id PK\n string name }\n  POST { int id PK\n int user_id FK }\n";
const FLOW: &str = "flowchart LR\n  A[Start] --> B{Ok?}\n  B -->|yes| C((Done))\n  B -->|no| A\n";
const CLASS: &str = "classDiagram\n  Animal <|-- Dog\n  Animal : +name\n  Dog : +bark()\n";
const STATE: &str = "stateDiagram-v2\n  [*] --> Idle\n  Idle --> Busy : go\n  Busy --> [*]\n";
const SEQ: &str = "sequenceDiagram\n  A->>B: hi\n";

fn eel(dir: &std::path::Path, src: &str, out: &str) -> Result<String, String> {
    let input = dir.join("in.mmd");
    std::fs::write(&input, src).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_eel")).arg(&input).arg("-o").arg(dir.join(out)).output().unwrap();
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).into_owned());
    }
    Ok(std::fs::read_to_string(dir.join(out)).unwrap())
}

#[test]
fn payload_round_trips_for_every_exportable_type() {
    let dir = std::env::temp_dir().join(format!("eel-excalsvg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (kind, src) in [("er", ER), ("flowchart", FLOW), ("class", CLASS), ("state", STATE)] {
        let combined = eel(&dir, src, "d.excalidraw.svg").unwrap_or_else(|e| panic!("{kind}: {e}"));
        let plain = eel(&dir, src, "d.excalidraw").unwrap();
        let embedded = eel::excalidraw_svg::extract(&combined).unwrap_or_else(|e| panic!("{kind}: {e}"));
        let a: serde_json::Value = serde_json::from_str(&embedded).unwrap();
        let b: serde_json::Value = serde_json::from_str(&plain).unwrap();
        assert_eq!(a, b, "{kind}: embedded scene differs from the .excalidraw output");
        assert_eq!(a["type"], "excalidraw");
        assert!(!a["elements"].as_array().unwrap().is_empty(), "{kind}");
        // still an ordinary SVG, same picture as -o x.svg
        resvg::usvg::roxmltree::Document::parse(&combined).unwrap_or_else(|e| panic!("{kind}: {e}"));
        let svg = eel(&dir, src, "d.svg").unwrap();
        assert_eq!(combined.replace(&combined[combined.find("<metadata><!-- payload-type").unwrap()..combined.find("<!-- payload-end --></metadata>").unwrap() + "<!-- payload-end --></metadata>".len()], ""), svg, "{kind}: picture changed");
    }
    // the ER SVG keeps eel's own layout block
    let er = eel(&dir, ER, "d.excalidraw.svg").unwrap();
    assert!(er.contains("id=\"erd-layout\""));
    std::fs::write(dir.join("keep.excalidraw.svg"), &er).unwrap();
    let again = Command::new(env!("CARGO_BIN_EXE_eel")).arg(dir.join("in.mmd")).arg("-o").arg(dir.join("b.svg")).arg("--layout").arg(dir.join("keep.excalidraw.svg")).output().unwrap();
    assert!(again.status.success(), "--layout reads an .excalidraw.svg");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn types_without_excalidraw_export_say_so() {
    let dir = std::env::temp_dir().join(format!("eel-excalsvg-seq-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let e = eel(&dir, SEQ, "d.excalidraw.svg").unwrap_err();
    assert!(e.contains("no Excalidraw export"), "{e}");
    assert!(!dir.join("d.excalidraw.svg").exists());
    std::fs::remove_dir_all(&dir).ok();
}
