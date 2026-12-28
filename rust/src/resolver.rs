//! The resolver has workflow authority, not truth authority: it decides whether the loop
//! reached a justified termination state.
//!
//! Core invariant: stability without adequate challenge coverage is not convergence.

use std::collections::HashSet;

use crate::text;
use crate::types::{Challenge, Convergence, Coverage, Decision, Outcome, Round, Severity, TaskType};

/// Everything the loop knows when it stops.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct Evidence {
    pub original: String,
    pub current: String,
    pub task_type: TaskType,
    pub tier: u8,
    pub rounds: Vec<Round>,
    pub convergence: Convergence,
    pub coverage: Coverage,
}

/// Whether an issue verified in one round was verified again in a later one.
pub fn has_oscillation(rounds: &[Round]) -> bool {
    let mut seen = HashSet::new();
    rounds.iter().any(|round| {
        let came_back = round.accepted().any(|c| seen.contains(c.issue_key.as_str()));
        seen.extend(round.accepted().map(|c| c.issue_key.as_str()));
        came_back
    })
}

fn decide(e: &Evidence, verified: &[&Challenge]) -> Decision {
    let adequate = e.coverage.coverage_adequate;
    let changed = e.current != e.original;
    if e.convergence.is_stable && !adequate {
        return Decision::Escalate;
    }
    if e.convergence.is_oscillating || e.convergence.budget_exceeded {
        return Decision::Escalate;
    }
    if verified.is_empty() && adequate {
        return Decision::Approve;
    }
    if verified.iter().any(|c| c.severity == Severity::High) {
        if matches!(e.task_type, TaskType::Schema | TaskType::Policy) || e.tier == 3 {
            return Decision::Escalate;
        }
        if !changed {
            return Decision::Reject;
        }
    }
    let last_revision = e.rounds.last().and_then(|r| r.revision.as_ref());
    if last_revision.is_some_and(|r| !r.unresolvable.is_empty()) {
        return Decision::Revise;
    }
    if changed && e.convergence.is_stable { Decision::Narrow } else { Decision::Revise }
}

fn confidence_in(decision: Decision, verified: &[&Challenge]) -> f64 {
    let points: u32 = verified
        .iter()
        .map(|c| match c.severity {
            Severity::High => 3,
            Severity::Medium => 2,
            Severity::Low => 1,
        })
        .sum();
    let points = f64::from(points);
    match decision {
        Decision::Approve => 0.9,
        Decision::Narrow => (0.88 - points * 0.04).max(0.62),
        Decision::Revise => (0.68 - points * 0.05).max(0.3),
        Decision::Escalate => (0.6 - points * 0.04).max(0.25),
        Decision::Reject => (0.55 - points * 0.04).max(0.2),
    }
}

/// Decides, and explains the decision.
pub fn resolve(evidence: Evidence) -> Outcome {
    let e = evidence;
    let verified: Vec<_> = e.rounds.iter().flat_map(Round::accepted).collect();
    let decision = decide(&e, &verified);
    let confidence = confidence_in(decision, &verified);

    let mut reasons = Vec::new();
    if verified.is_empty() && e.coverage.coverage_adequate {
        reasons.push("No verified challenge survived. Draft is stable under adequate coverage.".into());
    }
    reasons.extend(
        verified.iter().map(|c| {
            format!("Verified challenge [{}]: {}", c.issue_key, text::clip(&c.counterargument, 100))
        }),
    );
    if !e.coverage.coverage_adequate {
        reasons.push(format!(
            "Stability without adequate challenge coverage is not convergence. Coverage notes: {}",
            e.coverage.coverage_notes.join("; ")
        ));
    }
    if e.convergence.is_oscillating {
        reasons.push("Oscillation detected: same issueKey reappeared after revision.".into());
    }
    if e.convergence.budget_exceeded {
        reasons.push("Budget exceeded: maximum rounds reached without convergence.".into());
    }

    Outcome {
        decision,
        confidence,
        output: (decision != Decision::Reject).then_some(e.current),
        reasons,
        rounds: e.rounds,
        tier: e.tier,
        convergence: e.convergence,
        coverage: e.coverage,
        should_ship: matches!(decision, Decision::Approve | Decision::Narrow),
    }
}
