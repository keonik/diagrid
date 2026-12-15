//! What every diagram front end reads the same way: Mermaid's text preprocessing (`prep`: front
//! matter, comment and directive removal, the `;` and entity rewrites), the front matter's YAML
//! reader (`yaml`) and the `#name;` entity decoder (`entities`). Each diagram's own `prep` holds
//! only what is particular to it (detectors, settings, span maps) and builds on these.

pub(crate) mod entities;
pub(crate) mod prep;
pub(crate) mod yaml;
