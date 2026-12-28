//! The types every stage shares. Their JSON is the wire format of the TypeScript package.

use std::fmt;

use serde::{Deserialize, Serialize};

/// What the loop decided about a draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    /// Nothing verified against the draft. Ship it.
    Approve,
    /// The draft needs a rewrite.
    Revise,
    /// Scoped repairs held. Ship the revised output.
    Narrow,
    /// A person or a stronger process has to decide.
    Escalate,
    /// The draft can't be used.
    Reject,
}

/// The kind of work the draft does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs)]
pub enum TaskType {
    #[default]
    General,
    Reasoning,
    Persona,
    Policy,
    Schema,
    Support,
}

/// A dimension along which a draft can be challenged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs)]
pub enum Category {
    Factual,
    Logical,
    Schema,
    Persona,
    Policy,
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Factual => "factual",
            Self::Logical => "logical",
            Self::Schema => "schema",
            Self::Persona => "persona",
            Self::Policy => "policy",
        })
    }
}

/// How much damage a challenge does if it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs)]
pub enum Severity {
    Low,
    Medium,
    High,
}

/// What the caller knows about the risk of a draft.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[allow(missing_docs)]
pub struct TriggerContext {
    pub used_tools: bool,
    pub low_confidence: bool,
    pub agent_disagreement: bool,
    pub high_stakes: bool,
    pub has_strict_schema: bool,
    pub requires_persona_durability: bool,
    pub user_requested_verification: bool,
}

/// A draft and what is known about it. Only the draft is required.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Input {
    /// The text to challenge.
    pub draft: String,
    /// The kind of work the draft does.
    #[serde(default)]
    pub task_type: TaskType,
    /// What was asked for. Not used by the built-in stages.
    #[serde(default)]
    pub task_description: String,
    /// Background for the draft. Not used by the built-in stages.
    #[serde(default)]
    pub context: String,
    /// What the draft has to cover.
    #[serde(default)]
    pub rubric: Vec<String>,
    /// The caller's risk signals.
    #[serde(default)]
    pub metadata: TriggerContext,
    /// The most rounds to run, at least 1. The tier may allow fewer.
    #[serde(default = "default_max_rounds")]
    pub max_rounds: u64,
}

fn default_max_rounds() -> u64 {
    2
}

impl Input {
    /// An input with only a draft, and defaults for the rest.
    pub fn new(draft: impl Into<String>) -> Self {
        Self {
            draft: draft.into(),
            task_type: TaskType::default(),
            task_description: String::new(),
            context: String::new(),
            rubric: Vec::new(),
            metadata: TriggerContext::default(),
            max_rounds: default_max_rounds(),
        }
    }
}

/// A half-open range of UTF-8 byte offsets in a draft, and the text it covers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct Span {
    pub text: String,
    pub start: usize,
    pub end: usize,
}

impl Span {
    /// The first occurrence of `text` in `draft`.
    pub(crate) fn find(draft: &str, text: &str) -> Option<Self> {
        let start = draft.find(text)?;
        Some(Self { text: text.to_owned(), start, end: start + text.len() })
    }
}

/// How vulnerable the classifier thinks a draft is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub struct Assessment {
    pub score: f64,
    pub flagged_dimensions: Vec<Category>,
    pub recommended_tier: u8,
    pub reasons: Vec<String>,
}

/// A specific argument against a specific span of the draft.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Challenge {
    /// Identifies this challenge.
    pub id: String,
    /// Identifies the issue. It stays the same when the issue is raised again.
    pub issue_key: String,
    /// The dimension challenged.
    pub category: Category,
    /// How much damage it does if it holds.
    pub severity: Severity,
    /// The text challenged.
    pub target: Span,
    /// Why the text may be wrong.
    pub counterargument: String,
    /// What goes wrong if it is.
    pub failure_scenario: String,
    /// The challenger's confidence, from 0 to 1.
    pub signal: f64,
}

/// Whether a challenge is locally valid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Verification {
    /// Whether the challenge stands.
    pub accepted: bool,
    /// The verifier's confidence, from 0 to 1.
    pub confidence: f64,
    /// Why.
    pub rationale: String,
    /// What the verifier saw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    /// Set when the verifier could not judge the challenge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abstained: Option<bool>,
}

/// One scoped repair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub struct Change {
    pub issue_key: String,
    pub original_span: Span,
    pub revised_span: Span,
    pub reason: String,
}

/// The draft after a round of repairs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Revision {
    /// The repaired draft.
    pub output: String,
    /// The repairs, in draft order.
    pub changes: Vec<Change>,
    /// Whether `output` equals the draft it started from.
    pub unchanged: bool,
    /// The issue keys no scoped repair could address.
    pub unresolvable: Vec<String>,
}

/// Whether the draft was challenged enough for stability to mean anything.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub struct Coverage {
    pub dimensions_attempted: Vec<Category>,
    pub dimensions_abstained: Vec<Category>,
    pub admissible_challenges_produced: usize,
    pub verified_challenges_produced: usize,
    pub coverage_adequate: bool,
    pub coverage_notes: Vec<String>,
}

/// How the rounds ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub struct Convergence {
    pub is_stable: bool,
    pub is_oscillating: bool,
    pub budget_exceeded: bool,
    pub rounds_completed: usize,
}

/// One pass of the loop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Round {
    /// The round's number, from 1.
    pub round: u64,
    /// The challenges raised.
    pub challenges: Vec<Challenge>,
    /// `verifications[i]` answers `challenges[i]`.
    pub verifications: Vec<Verification>,
    /// The repairs, when they changed the draft.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<Revision>,
}

impl Round {
    /// The challenges that verification accepted.
    pub fn accepted(&self) -> impl Iterator<Item = &Challenge> {
        accepted(&self.challenges, &self.verifications)
    }
}

pub(crate) fn accepted<'a>(
    challenges: &'a [Challenge],
    verifications: &'a [Verification],
) -> impl Iterator<Item = &'a Challenge> {
    challenges.iter().zip(verifications).filter(|(_, v)| v.accepted).map(|(c, _)| c)
}

/// What the loop decided, and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// The decision.
    pub decision: Decision,
    /// Confidence in the decision, from 0 to 1.
    pub confidence: f64,
    /// The draft after repairs, unless it was rejected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    /// Why, for people to read.
    pub reasons: Vec<String>,
    /// Every round that ran.
    pub rounds: Vec<Round>,
    /// The tier used, from 0 (bypassed) to 3 (deep).
    pub tier: u8,
    /// How the rounds ended.
    pub convergence: Convergence,
    /// How well the draft was challenged.
    pub coverage: Coverage,
    /// Whether `output` can be used as it is.
    pub should_ship: bool,
}
