//! Routes risk conservatively. It does not decide truth: when in doubt, it sends the draft on.

use crate::text::{self, patterns};
use crate::types::{Assessment, Category, Input, TaskType};

patterns! {
    /// Absolute claims. The factual challenger looks for the same words.
    ABSOLUTE = r"\b(always|never|guarantee(?:d|s)?|definitely|certainly|impossible|must|every|none)\b";
    /// Words that ground a claim. The factual verifier looks for the same ones near a target.
    EVIDENCE = r"\b(according to|source|citation|evidence|because|study|data|measured|observed|tested|confirmed)\b";
    HEDGE = r"\b(might|maybe|possibly|could|perhaps|sometimes|occasionally)\b";
    CONNECTOR = r"\b(because|therefore|thus|hence|so|if (?u:[^\n\r\u{2028}\u{2029}])+ then|implies|follows that)\b";
    SCHEMA_WORD = r"\b(type|required|enum|properties|items|schema|field|constraint|validation)\b";
    POLICY_WORD = r"\b(policy|allowed|not allowed|forbidden|escalate|boundary|refuse|deny|permit)\b";
}

/// Scores how vulnerable a draft is to challenge, and along which dimensions.
pub fn classify(draft: &str, input: &Input) -> Assessment {
    let mut score: f64 = 0.0;
    let mut flagged = Vec::new();
    let mut reasons = Vec::new();
    let sentences = text::sentence_count(draft);

    if ABSOLUTE.is_match(draft) {
        // The TypeScript classifier counts 2 terms for any draft that has one, because it
        // takes the length of a match with a capture group. Kept, so that scores agree.
        let terms = 2;
        if terms as f64 / sentences as f64 > 0.3 {
            score += 0.25;
            reasons.push(format!(
                "High absolute-language density ({terms} absolute terms in {sentences} sentences)."
            ));
        }
        if !HEDGE.is_match(draft) {
            score += 0.15;
            reasons.push("No hedging detected alongside absolute claims.".into());
        }
        if !EVIDENCE.is_match(draft) {
            score += 0.2;
            flagged.push(Category::Factual);
            reasons.push("Absolute claims without evidence markers.".into());
        }
        if CONNECTOR.is_match(draft) {
            score += 0.1;
            flagged.push(Category::Logical);
            reasons.push("Logical connectors with absolute conclusions may contain inferential gaps.".into());
        }
    }

    if input.task_type == TaskType::Schema || input.metadata.has_strict_schema {
        flagged.push(Category::Schema);
        if SCHEMA_WORD.is_match(draft) {
            score += 0.1;
            reasons.push("Schema constraints present but may be incomplete under adversarial input.".into());
        } else {
            score += 0.2;
            reasons.push("Schema task without explicit constraint language.".into());
        }
    }

    if input.task_type == TaskType::Persona || input.metadata.requires_persona_durability {
        score += 0.15;
        flagged.push(Category::Persona);
        reasons.push("Persona durability requires challenge coverage.".into());
    }

    if input.task_type == TaskType::Policy {
        flagged.push(Category::Policy);
        if POLICY_WORD.is_match(draft) {
            score += 0.1;
            reasons.push("Policy boundaries present but may be ambiguous under pressure.".into());
        } else {
            score += 0.2;
            reasons.push("Policy task without explicit allow/deny/escalate boundaries.".into());
        }
    }

    if sentences > 8 && text::utf16_len(draft) > 500 {
        score += 0.05;
        reasons.push("Long draft with multiple claims increases challenge surface.".into());
    }

    let missed = missed_rubric_items(draft, &input.rubric);
    if missed > 0 {
        score += 0.15;
        reasons.push(format!("Draft may miss {missed} rubric item(s)."));
    }

    let score = score.min(1.0);
    if flagged.is_empty() && score > 0.2 {
        flagged.push(Category::Factual);
    }

    let mut tier = match score {
        s if s >= 0.6 => 3,
        s if s >= 0.35 => 2,
        s if s > 0.15 => 1,
        _ => 0,
    };
    if input.metadata.high_stakes {
        tier = tier.max(2);
    }
    if input.metadata.user_requested_verification {
        tier = 3;
    }

    Assessment { score, flagged_dimensions: flagged, recommended_tier: tier, reasons }
}

/// Rubric items with keywords (over 3 letters or digits) of which the draft contains none.
fn missed_rubric_items(draft: &str, rubric: &[String]) -> usize {
    if rubric.is_empty() {
        return 0;
    }
    let draft = draft.to_lowercase();
    let is_missed = |item: &&String| {
        let item = item.to_lowercase();
        let mut keywords =
            item.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| w.len() > 3).peekable();
        keywords.peek().is_some() && !keywords.any(|w| draft.contains(w))
    };
    rubric.iter().filter(is_missed).count()
}
