//! Small ER diagrams must not be drawn cramped: tables far enough apart that each relation's
//! cardinality markers and label fit on its line, judged by eel's own `--check` report.

use eel::{parse, run};
use serde_json::Value;

const CASES: &[&str] = &[
    // the triangle that used to render with "writes" on its own crow's foot
    "erDiagram
  USER ||--o{ POST : writes
  POST ||--o{ COMMENT : has
  USER ||--o{ COMMENT : leaves
  USER { string id PK
         string email }
  POST { string id PK
         string title }
  COMMENT { string id PK
            string body }",
    "erDiagram
  A ||--o{ B : owns
  B ||--|{ C : contains
  C }o--o| D : refers
  A }|..|{ D : tags
  A { int id }
  B { int id }
  C { int id }
  D { int id }",
    "erDiagram
  CUSTOMER ||--o{ ORDER : places
  ORDER ||--|{ LINE_ITEM : contains
  PRODUCT ||--o{ LINE_ITEM : appears_in",
    "erDiagram
  A ||--o{ B : has
  A ||--o{ C : has
  A ||--o{ D : has",
];

#[test]
fn small_diagrams_have_room_for_markers_and_labels() {
    let dir = std::env::temp_dir().join(format!("eel-small-er-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut problems = vec![];
    for (n, src) in CASES.iter().enumerate() {
        let model = parse::parse(src).unwrap();
        let job = run::Job { output: dir.join(format!("{n}.svg")).to_string_lossy().into_owned(), do_check: true, ..Default::default() };
        let report: Value = serde_json::from_str(&run::run(&model, &job).unwrap().report.unwrap()).unwrap();
        for key in ["overlaps", "through_tables", "label_collisions"] {
            if !report[key].as_array().unwrap().is_empty() {
                problems.push(format!("case {n}: {key}: {}", report[key]));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
