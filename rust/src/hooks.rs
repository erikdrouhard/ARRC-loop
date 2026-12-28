//! Tier selection: how hard the loop challenges a draft.
//!
//! - 0 bypasses the loop, 1 is one light pass, 2 is the standard loop.
//! - 3 is the deep loop: broader coverage and stricter escalation, not lower proof standards.

use crate::types::{Assessment, TriggerContext};

/// The tier the caller's context asks for.
pub fn select_tier(context: &TriggerContext) -> u8 {
    let c = context;
    if c.user_requested_verification || c.has_strict_schema || c.requires_persona_durability {
        3
    } else if c.high_stakes || c.used_tools || c.agent_disagreement || c.low_confidence {
        2
    } else {
        0
    }
}

/// The higher of the context's tier and the classifier's.
pub fn effective_tier(context: &TriggerContext, assessment: &Assessment) -> u8 {
    select_tier(context).max(assessment.recommended_tier)
}

/// Whether the loop should run at all.
pub fn should_trigger(context: &TriggerContext, assessment: &Assessment) -> bool {
    effective_tier(context, assessment) > 0
}

/// A tier allows as many rounds as its number.
pub fn max_rounds_for_tier(tier: u8) -> u64 {
    tier.into()
}
