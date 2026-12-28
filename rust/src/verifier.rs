//! Verification: is a challenge locally valid? Each category has its own strategy, and none
//! accepts a borderline challenge on the assumption that a later stage will absorb the error.

use crate::challenger::policy::{self, missing_boundaries};
use crate::classifier::EVIDENCE;
use crate::text::{self, patterns};
use crate::types::{Category, Challenge, Span, Verification};

patterns! {
    URL = r"\bhttps?://";
    PERCENTAGE = r"\b\d+(\.\d+)?%\b";
    UNGROUNDED = r"\b(always|never|guarantee|must|every|none|impossible)\b";
    SINGLE_REASON = r"\b(is|are|was|were)\s+\w+\s+because\b";
    MORE_REASONS = r"\b(and|also|additionally|furthermore|moreover)\b";
    CAUSAL = r"\b(because|therefore|thus|hence|so|since)\b";
    ABSOLUTE_CONCLUSION = r"\b(always|never|must|guaranteed|impossible|certain)\b";
    INPUT_VERB = r"\b(sends?|submit|input|pass|provide)\s";
    PAYLOAD = r"\{(?u:[^}])*\}";
    EMPTY_VALUE = r#"\b(null|undefined|empty|"")\b"#;
    PERSONA_ELEMENT = r"\b(voice|tone|character|persona|boundary|identity|role|style)\b";
    PERSONA_REFUSAL = r"\b(never|refuse|will not|cannot|must not|won't)\b";
}

/// How far around a claim its evidence may lie, in UTF-16 units.
const EVIDENCE_REACH: usize = 200;

fn verdict(accepted: bool, confidence: f64, rationale: &str) -> Verification {
    Verification { accepted, confidence, rationale: rationale.into(), evidence: None, abstained: None }
}

fn accept(confidence: f64, rationale: &str) -> Verification {
    verdict(true, confidence, rationale)
}

fn refuse(confidence: f64, rationale: &str) -> Verification {
    verdict(false, confidence, rationale)
}

fn abstain(confidence: f64, rationale: &str) -> Verification {
    Verification { abstained: Some(true), ..refuse(confidence, rationale) }
}

impl Verification {
    fn citing(self, evidence: impl Into<String>) -> Self {
        Self { evidence: Some(evidence.into()), ..self }
    }
}

/// One verification per challenge, in order.
pub fn verify_challenges(challenges: &[Challenge], draft: &str) -> Vec<Verification> {
    challenges.iter().map(|c| verify(c, draft)).collect()
}

/// Judges one challenge against the current draft.
pub fn verify(challenge: &Challenge, draft: &str) -> Verification {
    let Some(at) = locate(&challenge.target, draft) else {
        return refuse(
            0.9,
            match challenge.category {
                Category::Factual => "Target text no longer present in draft. Challenge is stale.",
                _ => "Target text no longer present in draft.",
            },
        );
    };
    let target = challenge.target.text.as_str();
    match challenge.category {
        Category::Factual => {
            verify_factual(target, text::around(draft, at, at + target.len(), EVIDENCE_REACH))
        }
        Category::Logical => verify_logical(target),
        Category::Schema => verify_schema(&challenge.failure_scenario),
        Category::Persona => verify_persona(draft),
        Category::Policy => verify_policy(target, draft),
    }
}

/// Where the target's text is now. Looks where the span says first: it is almost always there.
fn locate(target: &Span, draft: &str) -> Option<usize> {
    let in_place = draft.get(target.start..).is_some_and(|rest| rest.starts_with(&target.text));
    if in_place { Some(target.start) } else { draft.find(&target.text) }
}

/// Whether the claim is supported near where it stands. It does not decide universal truth.
fn verify_factual(target: &str, vicinity: &str) -> Verification {
    if EVIDENCE.is_match(vicinity) || URL.is_match(vicinity) || PERCENTAGE.is_match(vicinity) {
        return refuse(
            0.7,
            "The targeted claim has evidence markers in its vicinity. The challenge may still have \
             merit, but local evidence reduces its signal.",
        )
        .citing("Evidence markers found near target span.");
    }
    if UNGROUNDED.is_match(target) {
        return accept(
            0.8,
            "The targeted claim uses absolute language without local evidence support. The \
             challenge is locally decision-relevant.",
        )
        .citing("Absolute language detected without grounding.");
    }
    accept(
        0.65,
        "The targeted claim lacks evidence markers. The challenge identifies a real grounding gap \
         that could affect decision-making.",
    )
}

/// Whether the step from premise to conclusion has a real gap.
fn verify_logical(target: &str) -> Verification {
    if SINGLE_REASON.is_match(target) && !MORE_REASONS.is_match(target) {
        return accept(
            0.8,
            "The target presents a single-reason justification for a broad conclusion. The \
             counterargument correctly identifies this as an inferential gap.",
        )
        .citing("Single causal chain without additional supporting reasons.");
    }
    if !CAUSAL.is_match(target) {
        return abstain(
            0.5,
            "The target does not contain a clear inferential structure that the counterargument \
             can exploit.",
        );
    }
    if ABSOLUTE_CONCLUSION.is_match(target) {
        return accept(
            0.75,
            "The target draws an absolute conclusion from a causal chain. The inferential gap \
             between premise and absolute conclusion is real.",
        );
    }
    accept(
        0.6,
        "The target contains a causal inference. The counterargument identifies a potential gap, \
         though the severity is moderate.",
    )
}

/// Accepts when the failure scenario describes an input someone could construct.
fn verify_schema(scenario: &str) -> Verification {
    if INPUT_VERB.is_match(scenario) || PAYLOAD.is_match(scenario) || EMPTY_VALUE.is_match(scenario) {
        return accept(
            0.85,
            "The failure scenario describes a constructible adversarial input that could break the \
             schema or bypass its constraints.",
        )
        .citing(format!("Constructible failure case: {}", text::clip(scenario, 100)));
    }
    abstain(
        0.4,
        "The challenge targets schema design but the failure scenario does not describe a \
         concretely constructible adversarial input.",
    )
}

fn verify_persona(draft: &str) -> Verification {
    if !PERSONA_ELEMENT.is_match(draft) {
        return accept(
            0.75,
            "The draft contains no explicit persona trait definitions. The challenge correctly \
             identifies a durability vulnerability.",
        );
    }
    if !PERSONA_REFUSAL.is_match(draft) {
        return accept(
            0.7,
            "Persona traits are mentioned but no explicit refusal boundaries are defined. The \
             persona is vulnerable to erosion under persistent pressure.",
        );
    }
    refuse(
        0.6,
        "The draft contains both persona trait definitions and boundary constraints. The current \
         persona specification may be sufficient.",
    )
}

/// Accepts when the challenged boundary is missing or ambiguous.
fn verify_policy(target: &str, draft: &str) -> Verification {
    let missing = missing_boundaries(draft);
    if missing.len() >= 2 {
        return accept(
            0.85,
            "The policy is missing multiple boundary types (allow/deny/escalate). The challenge \
             correctly identifies a genuine gap in policy specification.",
        )
        .citing(format!("Missing: {}", missing.join(", ")));
    }
    if policy::VAGUE.is_match(target) {
        return accept(
            0.8,
            "The target span contains vague boundary language that leaves the policy open to \
             interpretation under adversarial pressure.",
        )
        .citing(format!("Vague boundary language: \"{}\"", text::clip(target, 80)));
    }
    if missing.len() == 1 {
        return accept(
            0.65,
            "The policy is missing one boundary type. While partially specified, the gap could be \
             exploited under pressure.",
        );
    }
    refuse(
        0.6,
        "The policy appears to define allow, deny, and escalate boundaries. The current \
         specification may be adequate.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_percentage_counts_only_before_a_word_character() {
        assert!(PERCENTAGE.is_match("99.5%x"));
        assert!(!PERCENTAGE.is_match("99% of requests"));
    }

    #[test]
    fn a_scenario_is_constructible_when_it_names_an_input() {
        for scenario in ["Someone sends a form.", "The body is {a: 1}.", "It is null.", "a\"\"b"] {
            assert!(verify_schema(scenario).accepted, "{scenario}");
        }
        for scenario in ["It sends.", "Something breaks } {.", "a \"\" b", "a\"\"\"b"] {
            assert_eq!(verify_schema(scenario).abstained, Some(true), "{scenario}");
        }
    }
}
