//! How fast is the flowchart front end? Generates flowcharts of N nodes (chains with labels in
//! every bracket shape, fan-outs, subgraphs, classes and styles), parses each many times and
//! prints the mean time. Run it in release mode:
//!
//!   cargo run --release --example bench_flowchart              # 100, 1,000 and 10,000 nodes
//!   cargo run --release --example bench_flowchart -- --write DIR   # also save the .mmd texts,
//!       for `scripts/bench_flowchart_mermaid.mjs DIR`, which times Mermaid 13 on the same texts

use std::fmt::Write;
use std::time::Instant;

use diagrid::flowchart::{self, Limits};

/// a flowchart with `n` nodes (`n0` … `n{n-1}`)
fn generate(n: usize) -> String {
    let mut s = String::with_capacity(n * 60);
    s.push_str("flowchart TD\n  classDef hot fill:#f96,stroke:#333,stroke-width:2px\n  classDef cold fill:#9cf,stroke:#039\n");
    let shapes = [("[", "]"), ("(", ")"), ("{", "}"), ("([", "])"), ("((", "))"), ("[[", "]]")];
    for i in 0..n {
        let (o, c) = shapes[i % shapes.len()];
        // every node is declared once with a label, then linked
        let _ = writeln!(s, "  n{i}{o}\"Node number {i}\"{c}");
    }
    let mut i = 0;
    while i + 1 < n {
        if i % 10 == 0 && i + 3 < n {
            // a fan-out
            let _ = writeln!(s, "  n{i} -->|fan {i}| n{} & n{} & n{}", i + 1, i + 2, i + 3);
        } else {
            let arrow = ["-->", "---", "-.->", "==>", "--o"][i % 5];
            let _ = writeln!(s, "  n{i} {arrow} n{}", i + 1);
        }
        if i % 7 == 0 {
            let _ = writeln!(s, "  n{i} -- text {i} --> n{}", (i + 5).min(n - 1));
        }
        if i % 20 == 0 {
            let _ = writeln!(s, "  class n{i} hot");
        }
        if i % 33 == 0 {
            let _ = writeln!(s, "  style n{i} fill:#bbf,stroke:#33f,color:#000");
        }
        i += 1;
    }
    // subgraphs of five nodes, one nested
    let mut k = 0;
    let mut a = 0;
    while a + 6 < n {
        let _ = writeln!(s, "  subgraph sg{k} [Group {k}]\n    direction LR\n    n{a} --> n{}\n    subgraph inner{k}\n      n{} --> n{}\n    end\n  end", a + 1, a + 2, a + 3);
        k += 1;
        a += 50;
    }
    s
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let write_to = args.iter().position(|a| a == "--write").and_then(|i| args.get(i + 1)).cloned();
    println!("{:>8} {:>10} {:>9} {:>9} {:>9} {:>12}", "nodes", "bytes", "vertices", "edges", "reps", "mean parse");
    for n in [100usize, 1_000, 10_000] {
        let src = generate(n);
        if let Some(dir) = &write_to {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(format!("{dir}/flow_{n}.mmd"), &src).unwrap();
        }
        // the generated texts are over Mermaid's default limits (50,000 characters, 5,000 edges)
        let limits = Limits { max_source_length: usize::MAX, max_edges: usize::MAX, ..Limits::MERMAID };
        let doc = flowchart::parse_with(&src, &limits).expect("the generated flowchart parses");
        // warm up, then time for about a second
        for _ in 0..3 {
            std::hint::black_box(flowchart::parse_with(&src, &limits).unwrap());
        }
        let start = Instant::now();
        let mut reps = 0u32;
        while start.elapsed().as_secs_f64() < 1.0 {
            std::hint::black_box(flowchart::parse_with(std::hint::black_box(&src), &limits).unwrap());
            reps += 1;
        }
        let mean = start.elapsed().as_secs_f64() / reps as f64;
        let human = if mean < 1e-3 { format!("{:.1} us", mean * 1e6) } else { format!("{:.2} ms", mean * 1e3) };
        println!("{:>8} {:>10} {:>9} {:>9} {:>9} {:>12}", n, src.len(), doc.vertices.len(), doc.edges.len(), reps, human);
    }
}
