use super::{opening_span, span_id};
use crate::text::patterns;
use crate::types::{Category, Challenge, Severity};

patterns! {
    REQUIRED = r"\brequired\b";
    TYPE = r"\b(type|enum|pattern|minimum|maximum|minLength|maxLength|format)\b";
    ERROR = r"\b(error|invalid|missing|null|undefined|empty|fallback|default)\b";
}

/// Challenges schemas that adversarial input could pass through.
pub(super) fn challenges(draft: &str) -> Vec<Challenge> {
    let Some(span) = opening_span(draft) else { return Vec::new() };
    let challenge =
        |id, issue_key: &str, severity, signal, counterargument: &str, failure_scenario: &str| Challenge {
            id: span_id(id, &span),
            issue_key: issue_key.into(),
            category: Category::Schema,
            severity,
            target: span.clone(),
            counterargument: counterargument.into(),
            failure_scenario: failure_scenario.into(),
            signal,
        };
    let has_required = REQUIRED.is_match(draft);
    let has_types = TYPE.is_match(draft);
    let mut out = Vec::new();

    if !has_required {
        out.push(challenge(
            "schema-no-required",
            "schema:missing-required-constraints",
            Severity::High,
            0.9,
            "The schema does not mark any fields as required. An empty or partial payload would be \
             accepted, potentially causing downstream failures when mandatory data is missing.",
            "A consumer sends {} or {name: null}. The schema accepts it. Downstream code throws a \
             null reference or produces corrupt output because it assumed required fields would be \
             present.",
        ));
    }
    if !has_types {
        out.push(challenge(
            "schema-no-types",
            "schema:missing-type-constraints",
            Severity::High,
            0.88,
            "The schema does not specify field types, enums, or value constraints. Any value shape \
             would be accepted, including types that downstream code cannot handle.",
            "A consumer sends {age: \"not-a-number\"} or {status: \"invented-value\"}. The schema \
             accepts it. Downstream arithmetic or switch/case logic fails silently.",
        ));
    }
    if (has_required || has_types) && !ERROR.is_match(draft) {
        out.push(challenge(
            "schema-no-error",
            "schema:missing-error-handling",
            Severity::Medium,
            0.75,
            "The schema defines constraints but does not specify behavior for invalid or partial \
             input. Consumers have no guidance on what happens when validation fails.",
            "A consumer sends malformed data. The schema rejects it, but no error response format \
             is defined. The consumer receives an opaque failure and cannot recover gracefully.",
        ));
    }
    out
}
