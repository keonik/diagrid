//! diagrid: Mermaid `erDiagram` text, Prisma schemas and box-and-edge graphs to SVG, PNG and
//! Excalidraw, with no browser. The binary (`src/main.rs`) is a thin command line over this.

pub mod check;
pub(crate) mod chartkit;
pub mod class;
pub mod dmmf;
pub mod drawio;
pub mod er;
pub mod excalidraw;
pub mod flow;
pub mod flow_export;
pub mod flowchart;
pub mod flowdraw;
pub mod generator;
pub mod graph;
pub mod layered;
pub mod layout;
pub mod look;
pub mod layout_io;
pub mod parse;
pub mod render;
pub mod pie;
pub mod radar;
pub mod quadrant;
pub mod run;
pub mod state;
pub mod text;
pub mod theme;
pub mod tldraw;
pub mod xychart;
