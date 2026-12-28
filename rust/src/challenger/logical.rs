use super::span_id;
use crate::text::{self, patterns};
use crate::types::{Category, Challenge, Severity, Span};

patterns! {
    CAUSAL = r"\b(because|therefore|thus|hence|so|implies|follows that|since|as a result)\b";
    SINGLE_REASON = r"\b(is secure|is safe|is reliable|is correct|is valid|will work|works)\s+because\b";
}

/// Challenges sentences whose conclusion may not follow from the reason they give.
pub(super) fn challenges(draft: &str) -> Vec<Challenge> {
    text::sentences(draft).filter_map(|sentence| challenge(draft, sentence)).collect()
}

fn challenge(draft: &str, sentence: &str) -> Option<Challenge> {
    let connector = CAUSAL.find(sentence)?.as_str();
    let claim = text::trim(sentence);
    let span = Span::find(draft, claim)?;
    let single_reason = SINGLE_REASON.captures(sentence).and_then(|c| c.get(1));

    let (severity, signal, counterargument, failure_scenario) = match single_reason {
        Some(conclusion) => {
            let conclusion = conclusion.as_str();
            (
                Severity::Medium,
                0.8,
                format!(
                    "The claim \"{conclusion}\" is justified by a single reason introduced by \
                     \"{connector}\". This is an inferential gap: the property \"{conclusion}\" \
                     typically depends on multiple independent conditions, not just the one cited."
                ),
                "The single cited reason holds, but the conclusion fails anyway because an uncited \
                 condition is violated. For example, a system \"is secure because it uses \
                 encryption\" can still fail via authentication bypass, injection, or \
                 misconfiguration.",
            )
        }
        None => (
            Severity::Low,
            0.68,
            format!(
                "The causal chain in \"{claim}\" uses \"{connector}\" but the conclusion may not \
                 follow from the stated premise alone. The inferential step assumes unstated \
                 conditions."
            ),
            "A reader accepts the conclusion as proven, but the unstated conditions don't hold in \
             a real scenario, leading to a false sense of validity.",
        ),
    };

    Some(Challenge {
        id: span_id("logical", &span),
        issue_key: format!("logical:{}:{}", connector.to_lowercase(), span.start),
        category: Category::Logical,
        severity,
        target: span,
        counterargument,
        failure_scenario: failure_scenario.into(),
        signal,
    })
}
