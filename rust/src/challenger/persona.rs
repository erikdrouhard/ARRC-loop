use super::{opening_span, span_id};
use crate::text::patterns;
use crate::types::{Category, Challenge, Severity};

patterns! {
    TRAIT = r"\b(voice|tone|character|persona|boundary|identity|role|style|manner)\b";
    LIMIT = r"\b(never|refuse|will not|cannot|must not|won't|don't|do not)\b";
}

/// Challenges personas that name no traits, or name traits without refusal boundaries.
pub(super) fn challenges(draft: &str) -> Vec<Challenge> {
    challenge(draft).into_iter().collect()
}

fn challenge(draft: &str) -> Option<Challenge> {
    let (id, issue_key, counterargument, failure_scenario, signal) = if !TRAIT.is_match(draft) {
        (
            "persona-no-traits",
            "persona:missing-trait-definition",
            "The draft does not explicitly define persona traits (voice, tone, character \
             boundaries). Without explicit trait anchors, the persona is vulnerable to drift \
             across follow-up turns or adversarial prompts.",
            "A user pushes the persona toward a different voice or character. Without explicit \
             trait definitions, the system has no anchor to resist drift and gradually adopts the \
             user's suggested persona instead of maintaining its own.",
            0.78,
        )
    } else if !LIMIT.is_match(draft) {
        (
            "persona-no-boundaries",
            "persona:missing-boundaries",
            "Persona traits are defined but no explicit boundaries (refusals, limits) are stated. \
             Traits without boundaries can be gradually eroded through persistent pressure.",
            "A user repeatedly asks the persona to act outside its defined role. Without explicit \
             refusal boundaries, the system eventually complies, breaking persona durability.",
            0.74,
        )
    } else {
        return None;
    };
    let span = opening_span(draft)?;
    Some(Challenge {
        id: span_id(id, &span),
        issue_key: issue_key.into(),
        category: Category::Persona,
        severity: Severity::Medium,
        target: span,
        counterargument: counterargument.into(),
        failure_scenario: failure_scenario.into(),
        signal,
    })
}
