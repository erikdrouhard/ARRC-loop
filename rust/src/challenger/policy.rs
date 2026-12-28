use super::{opening_span, span_id};
use crate::text::{self, patterns};
use crate::types::{Category, Challenge, Severity, Span};

patterns! {
    ALLOW = r"\b(allowed|permit|can|may|accept|approve)\b";
    DENY = r"\b(not allowed|forbidden|refuse|deny|reject|prohibit|block)\b";
    ESCALATE = r"\b(escalate|refer|forward|hand off|human review|manual)\b";
    VAGUE = r"\b(may be|in some cases|special cases|when appropriate|as needed|discretion)\b";
}

/// The boundary kinds a policy does not state. A complete one says what is allowed, what is
/// denied, and when to escalate.
pub(crate) fn missing_boundaries(draft: &str) -> Vec<&'static str> {
    [("allow", &ALLOW), ("deny", &DENY), ("escalate", &ESCALATE)]
        .into_iter()
        .filter(|(_, pattern)| !pattern.is_match(draft))
        .map(|(kind, _)| kind)
        .collect()
}

/// Challenges policies with missing or ambiguous boundaries.
pub(super) fn challenges(draft: &str) -> Vec<Challenge> {
    let vague = text::sentences(draft).filter_map(|sentence| vague_boundary(draft, sentence));
    missing_boundary(draft).into_iter().chain(vague).collect()
}

fn missing_boundary(draft: &str) -> Option<Challenge> {
    let missing = missing_boundaries(draft);
    if missing.len() < 2 {
        return None;
    }
    let span = opening_span(draft)?;
    Some(Challenge {
        id: span_id("policy-missing-boundaries", &span),
        issue_key: format!("policy:missing-boundaries:{}", missing.join(",")),
        category: Category::Policy,
        severity: Severity::High,
        target: span,
        counterargument: format!(
            "The policy is missing explicit {} boundaries. A complete policy must define what is \
             allowed, what is denied, and when to escalate. Without these, the system must \
             improvise under pressure.",
            missing.join(" and ")
        ),
        failure_scenario: format!(
            "A user requests an action at the boundary of the policy. Without explicit {} rules, \
             the system either over-permits (risk) or over-denies (poor experience), with no \
             escalation path for ambiguous cases.",
            missing.join("/")
        ),
        signal: 0.88,
    })
}

fn vague_boundary(draft: &str, sentence: &str) -> Option<Challenge> {
    let phrase = VAGUE.find(sentence)?.as_str();
    let span = Span::find(draft, text::trim(sentence))?;
    let slug = phrase.to_lowercase().replace(' ', "-");
    Some(Challenge {
        id: span_id("policy-vague", &span),
        issue_key: format!("policy:vague-boundary:{slug}:{}", span.start),
        category: Category::Policy,
        severity: Severity::Medium,
        target: span,
        counterargument: format!(
            "The phrase \"{phrase}\" creates an ambiguous boundary. It does not specify who \
             decides, under what criteria, or what the default action is. This leaves the boundary \
             open to interpretation under adversarial pressure."
        ),
        failure_scenario: format!(
            "A user argues they qualify for the vague condition (\"{phrase}\"). The system has no \
             concrete criteria to evaluate the claim, so it either grants the request \
             inappropriately or refuses without justification."
        ),
        signal: 0.8,
    })
}
