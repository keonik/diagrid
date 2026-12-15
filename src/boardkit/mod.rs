//! What journey, timeline and kanban diagrams share: Mermaid's text preparation (front matter,
//! comments, directives, entities), its small YAML reader and the drawing helpers.
#![allow(dead_code)]

pub(crate) mod draw;
pub(crate) mod entities;
pub(crate) mod js;
pub(crate) mod prep;
pub(crate) mod yaml;
