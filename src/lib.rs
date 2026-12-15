//! diagrid: Mermaid `erDiagram` text, Prisma schemas and box-and-edge graphs to SVG, PNG and
//! Excalidraw, with no browser. The binary (`src/main.rs`) is a thin command line over this.

<<<<<<< HEAD
<<<<<<< HEAD
pub mod c4;
=======
pub mod agentflow;
pub mod architecture;
>>>>>>> 1fdd957d3e0ea742ec8718206e34286ec2fe3970
=======
mod boardkit;
>>>>>>> 4fef9288dc39345da459545e16f6cd1904419edd
pub mod check;
pub mod class;
pub mod diagrams;
pub mod dmmf;
pub mod drawio;
pub mod er;
pub mod eventmodeling;
pub mod excalidraw;
pub mod flow;
pub mod flow_export;
pub mod flowchart;
pub mod flowdraw;
pub mod generator;
pub mod gitgraph;
pub mod graph;
<<<<<<< HEAD
pub mod info;
pub mod jsondiagram;
=======
pub mod journey;
pub mod kanban;
>>>>>>> 4fef9288dc39345da459545e16f6cd1904419edd
pub mod layered;
pub mod layout;
pub mod look;
pub mod mindmap;
pub mod layout_io;
pub mod parse;
pub mod render;
pub mod requirement;
pub mod run;
pub mod sequence;
pub mod state;
pub mod usecase;
pub mod text;
<<<<<<< HEAD
pub mod zenuml;
=======
pub mod timeline;
>>>>>>> 4fef9288dc39345da459545e16f6cd1904419edd
pub mod theme;
pub mod tldraw;
pub mod treemap;
pub mod treeview;
