//! The packet model: what Mermaid 13's parser builds (fields with their resolved bits, the rows
//! they split into, the title and accessibility text), minus AST ids and warnings.

use serde::Serialize;

use crate::sankey::model::num;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Field {
    /// the first bit
    #[serde(serialize_with = "num")]
    pub start: f64,
    /// the last bit, inclusive
    #[serde(serialize_with = "num")]
    pub end: f64,
    #[serde(serialize_with = "num")]
    pub bits: f64,
    /// the label with its quotes removed and `\x` read as `x`; a markdown string keeps its backticks
    pub label: String,
    /// the label was written as a markdown string
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub markdown: bool,
}

/// One piece of a field in one row: a field longer than its row is split at each row's end.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Piece {
    /// an index into [`Document::fields`]
    pub field: usize,
    #[serde(serialize_with = "num")]
    pub start: f64,
    #[serde(serialize_with = "num")]
    pub end: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub fields: Vec<Field>,
    /// the rows from the top, at most 10,000
    pub rows: Vec<Vec<Piece>>,
    /// the `packet.bitsPerRow` the rows were split with
    pub bits_per_row: usize,
    /// the in-text `title`, else the front matter's
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub acc_title: String,
    pub acc_descr: String,
}

/// Mermaid's cap on rows: rows past it are dropped
pub const MAX_ROWS: usize = 10_000;

/// Splits fields into rows as Mermaid's `populate` does, up to its row cap.
pub(crate) struct RowSplitter {
    pub fields: Vec<Field>,
    done: Vec<Vec<Piece>>,
    word: Vec<Piece>,
    row: f64,
    capped: bool,
    bits_per_row: f64,
}

impl RowSplitter {
    pub(crate) fn new(bits_per_row: usize) -> Self {
        RowSplitter { fields: Vec::new(), done: Vec::new(), word: Vec::new(), row: 1.0, capped: false, bits_per_row: bits_per_row as f64 }
    }

    /// Add `field`'s pieces. A field none of whose pieces fit is left out of `fields`.
    pub(crate) fn add(&mut self, field: Field) {
        let index = self.fields.len();
        let bpr = self.bits_per_row;
        let mut start = field.start;
        let mut placed = false;
        loop {
            if self.done.len() >= MAX_ROWS {
                self.capped = true;
                break;
            }
            let row_end = self.row * bpr - 1.0;
            let end = field.end.min(row_end);
            // JavaScript's Math.min is NaN when either is; the fields' bits are never NaN
            self.word.push(Piece { field: index, start, end });
            placed = true;
            if end == row_end {
                self.done.push(std::mem::take(&mut self.word));
                self.row += 1.0;
            }
            if end == field.end {
                break;
            }
            start = end + 1.0;
        }
        if placed {
            self.fields.push(field);
        }
    }

    /// every row, the one being filled included
    pub(crate) fn finish(mut self) -> (Vec<Field>, Vec<Vec<Piece>>) {
        if !self.word.is_empty() {
            self.done.push(std::mem::take(&mut self.word));
        }
        (self.fields, self.done)
    }
}
