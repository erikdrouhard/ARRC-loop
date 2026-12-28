use super::span_id;
use crate::classifier::ABSOLUTE;
use crate::text::{self, patterns};
use crate::types::{Category, Challenge, Severity, Span};

patterns! {
    CERTAIN_CLAIM = r"\b(is|are|was|were|will|does|do)\s+(always|never|the only|the best|guaranteed|certain)\b";
}

/// The word that makes a sentence an ungrounded claim.
fn find_claim(sentence: &str) -> Option<&str> {
    let absolute = ABSOLUTE.find(sentence).map(|m| m.as_str());
    absolute.or_else(|| Some(CERTAIN_CLAIM.captures(sentence)?.get(2)?.as_str()))
}

/// Challenges sentences that assert facts in absolute terms.
pub(super) fn challenges(draft: &str) -> Vec<Challenge> {
    text::sentences(draft).filter_map(|sentence| challenge(draft, sentence)).collect()
}

fn challenge(draft: &str, sentence: &str) -> Option<Challenge> {
    let term = find_claim(sentence)?;
    let claim = text::trim(sentence);
    let span = Span::find(draft, claim)?;
    Some(Challenge {
        id: span_id("factual", &span),
        issue_key: format!("factual:{}:{}", term.to_lowercase(), span.start),
        category: Category::Factual,
        severity: Severity::Medium,
        counterargument: format!(
            "The claim \"{claim}\" uses \"{term}\" without citing evidence. Real-world systems \
             exhibit exceptions — error states, edge cases, or environmental variation can produce \
             outcomes contradicting this absolute assertion."
        ),
        failure_scenario: "A consumer trusts this claim literally. When an exception occurs \
             (e.g., network timeout, malformed input, unexpected state), the system behavior \
             contradicts the stated guarantee, causing silent failure or incorrect downstream \
             decisions."
            .into(),
        signal: 0.82,
        target: span,
    })
}
