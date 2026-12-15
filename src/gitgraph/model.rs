//! The gitGraph model: what Mermaid 13's parser builds (`GitModel`), minus the AST ids and the
//! warnings. Serialized with `serde` it is the JSON Mermaid's `prepare()` gives.

use serde::{Serialize, Serializer};

/// A commit, merge or cherry-pick.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Commit {
    /// the `id:` value, or a derived `<seq>-<7 hex digits>`
    pub id: String,
    /// whether `id:` gave the id (a non-empty one)
    pub custom_id: bool,
    /// `msg:`, `''` without one; for a merge `merged branch <b> into <c>`, for a cherry-pick
    /// `cherry-picked <source message> into <c>`
    pub message: String,
    /// creation order, from 0
    pub seq: u32,
    /// `NORMAL`, `REVERSE`, `HIGHLIGHT`, `MERGE` or `CHERRY_PICK`
    pub r#type: &'static str,
    /// a merge's `type:`, which it is drawn as
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_type: Option<&'static str>,
    pub tags: Vec<String>,
    /// parent ids: none for a root, the branch head otherwise; a merge adds the merged branch's
    /// head, a cherry-pick its source
    pub parents: Vec<String>,
    /// the branch the commit was made on
    pub branch: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Branch {
    pub name: String,
    /// `order:`, 0 without one
    #[serde(serialize_with = "number")]
    pub order: f64,
    /// the id of the branch's latest commit
    pub head: Option<String>,
}

/// a JavaScript number as JSON: whole numbers without a fraction, no `NaN`/`Infinity` (null)
fn number<S: Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
    if !v.is_finite() {
        s.serialize_none()
    } else if v.fract() == 0.0 && *v >= 0.0 && *v < 18_446_744_073_709_551_616.0 {
        // JSON.stringify writes a whole number below 1e21 in digits, which reads back as an integer
        s.serialize_u64(*v as u64)
    } else if v.fract() == 0.0 && *v < 0.0 && *v >= -9_223_372_036_854_775_808.0 {
        s.serialize_i64(*v as i64)
    } else {
        s.serialize_f64(*v)
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    /// `LR` without one on the header
    pub direction: &'static str,
    /// by `seq`; a commit whose id a later commit reuses is gone
    pub commits: Vec<Commit>,
    /// in drawing order: by `order`, ties in creation order (main first among them)
    pub branches: Vec<Branch>,
    pub main_branch: String,
    /// the branch checked out at the end
    pub current_branch: String,
    /// the id of the commit checked out at the end
    pub head: Option<String>,
    /// the in-text `title` if non-empty, else the front matter's
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub acc_title: String,
    pub acc_descr: String,
}
