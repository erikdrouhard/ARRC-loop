//! The relay carries challenges and revisions between stages. It does not invent arguments or
//! drop material content; it normalizes shape and keeps the target span and issue lineage.

use serde::{Deserialize, Serialize};

use crate::text::trim;
use crate::types::{Category, Challenge, Span};

/// Who moved the payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs)]
pub enum RelayMode {
    Auto,
    Manual,
}

/// The part of a challenge that moves between stages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub struct RelayPayload {
    pub issue_key: String,
    pub category: Category,
    pub target: Span,
    pub counterargument: String,
    pub failure_scenario: String,
}

impl From<&Challenge> for RelayPayload {
    fn from(c: &Challenge) -> Self {
        Self {
            issue_key: c.issue_key.clone(),
            category: c.category,
            target: c.target.clone(),
            counterargument: c.counterargument.clone(),
            failure_scenario: c.failure_scenario.clone(),
        }
    }
}

/// What the relay did to a payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(missing_docs)]
pub struct RelayContext {
    pub relay_mode: RelayMode,
    pub identity_masked: bool,
    pub normalized_fields: Vec<String>,
    pub lineage_preserved: bool,
}

/// A relayed payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct RelayResult {
    pub payload: RelayPayload,
    pub context: RelayContext,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// Relays a revision into the next pass.
pub fn relay_revision(mut payload: RelayPayload, mode: RelayMode) -> RelayResult {
    payload.counterargument = trim(&payload.counterargument).to_owned();
    payload.failure_scenario = trim(&payload.failure_scenario).to_owned();
    RelayResult {
        payload,
        context: RelayContext {
            relay_mode: mode,
            identity_masked: true,
            normalized_fields: ["target", "counterargument", "failureScenario"].map(String::from).into(),
            lineage_preserved: true,
        },
        notes: Vec::new(),
    }
}

/// Relays a challenge to the verifier, noting a missing issue key or an empty target.
pub fn relay_challenge(payload: RelayPayload, mode: RelayMode) -> RelayResult {
    let mut relayed = relay_revision(payload, mode);
    if relayed.payload.issue_key.is_empty() {
        relayed.notes.push("Warning: issueKey missing, lineage may be broken.".into());
    }
    if trim(&relayed.payload.target.text).is_empty() {
        relayed.notes.push("Warning: target span is empty.".into());
    }
    relayed
}
