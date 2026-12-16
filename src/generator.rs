//! Prisma generator protocol: newline-delimited JSON-RPC 2.0, requests on stdin,
//! responses on **stderr** (that is where `@prisma/generator-helper` writes them
//! and where the CLI reads them; stdout is free for logs).

use crate::{dmmf, run};
use serde_json::{json, Value};
use std::io::BufRead;

fn respond(v: Value) {
    eprintln!("{v}");
}

fn flag(config: &Value, key: &str) -> bool {
    config.get(key).and_then(Value::as_str) == Some("true")
}

fn opts(config: &Value) -> dmmf::Opts {
    dmmf::Opts {
        table_only: flag(config, "tableOnly"),
        ignore_enums: flag(config, "ignoreEnums"),
        ignore_views: flag(config, "ignoreViews"),
        ignore_patterns: config
            .get("ignorePattern")
            .and_then(Value::as_str)
            .map(|p| p.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
            .unwrap_or_default(),
        include_relation_from_fields: flag(config, "includeRelationFromFields"),
        sort_fields: flag(config, "sortFields"),
        use_prisma_names: flag(config, "usePrismaNames"),
        show_unique: flag(config, "showIndexes"),
    }
}

fn generate(params: &Value) -> Result<(), String> {
    let config = params.pointer("/generator/config").cloned().unwrap_or(Value::Null);
    if flag(&config, "disabled") || std::env::var("DISABLE_ERD").as_deref() == Ok("true") {
        println!("ERD generator is disabled");
        return Ok(());
    }
    let output = params.pointer("/generator/output/value").and_then(Value::as_str).unwrap_or("./prisma/ERD.svg").to_string();
    let ext = std::path::Path::new(&output).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !matches!(ext.as_str(), "svg" | "png" | "excalidraw" | "drawio" | "tldr" | "md") {
        return Err(format!("eel writes .svg, .png, .excalidraw, .drawio, .tldr and .md, not \".{ext}\". Change `output`."));
    }
    let datamodel = params.pointer("/dmmf/datamodel").ok_or("Datamodel is missing from generator options")?;
    let schema = params.get("datamodel").and_then(Value::as_str).unwrap_or("");
    let model = dmmf::model_from_dmmf(datamodel, schema, &opts(&config));
    if model.entities.is_empty() {
        return Err("no models to draw (everything was filtered out?)".into());
    }
    if ext == "md" {
        crate::markdown::write(&crate::markdown::er(&model), &output)?;
        println!("{} entities, {} relations", model.entities.len(), model.rels.len());
        return Ok(());
    }
    let job = run::Job {
        output,
        // pin positions from a file you edited; write the layout out to keep or hand to a tool
        layout_in: config.get("layout").and_then(Value::as_str).map(String::from),
        json_out: config.get("layoutOut").and_then(Value::as_str).map(String::from),
        do_check: false,
        // unset means forest, what prisma-erd-generator has always drawn
        theme: Some(config.get("theme").and_then(Value::as_str).unwrap_or("forest").to_string()),
        source: None,
        scale: config.get("scale").and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).map(|v| v as f32),
        fast: config.get("fast").map_or(false, |v| v.as_bool() == Some(true) || v.as_str() == Some("true")),
    };
    let done = run::run(&model, &job)?;
    println!("{}", done.summary);
    Ok(())
}

pub fn serve() {
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(req) = serde_json::from_str::<Value>(&line) else { continue };
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        match req.get("method").and_then(Value::as_str) {
            Some("getManifest") => respond(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "manifest": {
                    "defaultOutput": "ERD.svg",
                    "prettyName": "Entity-relationship-diagram (eel)",
                    "requiresGenerators": [],
                    "requiresEngines": []
                } }
            })),
            Some("generate") => match generate(req.get("params").unwrap_or(&Value::Null)) {
                Ok(()) => respond(json!({ "jsonrpc": "2.0", "id": id, "result": null })),
                Err(message) => respond(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32000, "message": message, "data": { "stack": message } } })),
            },
            _ => {}
        }
    }
}
