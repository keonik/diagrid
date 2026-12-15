use serde::Serialize;

/// The effect: the head of the fish.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Effect {
    pub text: String,
}

/// A cause and the causes under it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cause {
    pub text: String,
    /// Mermaid 12's level: `max(1, indent - baseline + 1)`, not the depth in the tree
    pub level: usize,
    pub causes: Vec<Cause>,
}

/// What Mermaid builds for an ishikawa diagram (without AST ids, ranges and warnings).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Document {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effect: Option<Effect>,
    pub causes: Vec<Cause>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}
