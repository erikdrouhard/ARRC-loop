//! Adversarial Rebuttal Relay Convergence: challenge a draft, verify the challenges, repair
//! what they hit, and decide whether the result can ship.
//!
//! ```
//! use arrc_loop::{Decision, Input, TriggerContext, run_arrc};
//!
//! let outcome = run_arrc(&Input {
//!     metadata: TriggerContext { high_stakes: true, ..Default::default() },
//!     ..Input::new("The API always returns JSON and never fails silently.")
//! });
//! assert_eq!(outcome.decision, Decision::Narrow);
//! assert_eq!(
//!     outcome.output.as_deref(),
//!     Some("The API usually returns JSON and rarely fails silently."),
//! );
//! ```
//!
//! [`run_arrc`] runs every stage. Each stage is also public, to use on its own.

mod challenger;
mod classifier;
mod hooks;
mod relay;
mod resolver;
mod reviser;
mod text;
mod types;
mod verifier;

pub use challenger::{Generated, generate_challenges, is_admissible};
pub use classifier::classify;
pub use hooks::{effective_tier, max_rounds_for_tier, select_tier, should_trigger};
pub use relay::{RelayContext, RelayMode, RelayPayload, RelayResult, relay_challenge, relay_revision};
pub use resolver::{Evidence, has_oscillation, resolve};
pub use reviser::revise_draft;
pub use types::*;
pub use verifier::{verify, verify_challenges};

/// Runs the ARRC loop on a draft.
pub fn run_arrc(input: &Input) -> Outcome {
    let draft = text::trim(&input.draft);
    if draft.is_empty() {
        return reject_empty();
    }

    let assessment = classify(draft, input);
    let tier = effective_tier(&input.metadata, &assessment);
    if tier == 0 {
        return bypass(draft);
    }

    let max_rounds = input.max_rounds.max(1).min(max_rounds_for_tier(tier));
    let mut current = draft.to_owned();
    let mut rounds: Vec<Round> = Vec::new();
    // Abstention is judged on the round-1 sweep over every flagged dimension. In later rounds
    // a dimension that yields nothing means the scoped revision held: counting that as
    // abstention would make `Narrow` unreachable.
    let mut abstained = Vec::new();
    let mut cleared = Vec::new();

    for number in 1..=max_rounds {
        let dimensions = match rounds.last() {
            None => assessment.flagged_dimensions.clone(),
            Some(last) => dimensions_to_recheck(last),
        };
        if number > 1 && dimensions.is_empty() {
            break;
        }
        let generated = generate_challenges(&current, &dimensions);
        if number == 1 {
            abstained = generated.abstained;
        } else {
            generated.abstained.into_iter().for_each(|d| push_new(&mut cleared, d));
        }

        // The relay would go here. In v1 it changes nothing, so the verifier reads the challenge.
        let challenges = generated.challenges;
        let verifications = verify_challenges(&challenges, &current);
        let revision = revise_draft(&current, &challenges, &verifications);
        let done = revision.unchanged || !verifications.iter().any(|v| v.accepted);
        let revision = (!revision.unchanged).then_some(revision);
        if let Some(revision) = &revision {
            current.clone_from(&revision.output);
        }
        rounds.push(Round { round: number, challenges, verifications, revision });
        if done {
            break;
        }
    }

    resolve(Evidence {
        original: draft.to_owned(),
        current,
        task_type: input.task_type,
        tier,
        convergence: convergence_of(&rounds, max_rounds),
        coverage: coverage_of(&assessment.flagged_dimensions, abstained, &cleared, &rounds),
        rounds,
    })
}

fn push_new(categories: &mut Vec<Category>, category: Category) {
    if !categories.contains(&category) {
        categories.push(category);
    }
}

/// The categories a round revised, then those it could not resolve.
fn dimensions_to_recheck(last: &Round) -> Vec<Category> {
    let mut out = Vec::new();
    let Some(revision) = &last.revision else { return out };
    for change in &revision.changes {
        if let Some(c) = last.challenges.iter().find(|c| c.issue_key == change.issue_key) {
            push_new(&mut out, c.category);
        }
    }
    for c in last.challenges.iter().filter(|c| revision.unresolvable.contains(&c.issue_key)) {
        push_new(&mut out, c.category);
    }
    out
}

fn convergence_of(rounds: &[Round], max_rounds: u64) -> Convergence {
    let last = rounds.last();
    let open = last.is_some_and(|r| r.accepted().next().is_some());
    let revised = last.is_some_and(|r| r.revision.is_some());
    Convergence {
        is_stable: !revised || !open,
        is_oscillating: has_oscillation(rounds),
        budget_exceeded: open && rounds.len() as u64 >= max_rounds,
        rounds_completed: rounds.len(),
    }
}

fn names(categories: &[Category]) -> String {
    categories.iter().map(Category::to_string).collect::<Vec<_>>().join(", ")
}

/// Coverage is adequate when under half the flagged dimensions abstained and at least one
/// challenge was admissible.
fn coverage_of(
    flagged: &[Category],
    abstained: Vec<Category>,
    cleared: &[Category],
    rounds: &[Round],
) -> Coverage {
    let admissible = rounds.iter().map(|r| r.challenges.len()).sum();
    let adequate = abstained.len() * 2 < flagged.len() && admissible > 0;

    let mut notes = Vec::new();
    if flagged.is_empty() {
        notes.push("No dimensions were flagged for challenge.".into());
    }
    if !abstained.is_empty() {
        notes.push(format!(
            "Abstained on dimensions: {}. Challenger could not produce concrete challenges for these.",
            names(&abstained)
        ));
    }
    if !cleared.is_empty() {
        notes.push(format!(
            "Re-challenge of revised dimensions produced no admissible challenges: {}. Scoped revisions held.",
            names(cleared)
        ));
    }
    if admissible == 0 && !flagged.is_empty() {
        notes.push("Flagged dimensions produced zero admissible challenges.".into());
    }
    if !adequate && !flagged.is_empty() {
        notes.push("Coverage is inadequate. Stability under weak coverage is not convergence.".into());
    }

    Coverage {
        dimensions_attempted: flagged.iter().copied().filter(|d| !abstained.contains(d)).collect(),
        dimensions_abstained: abstained,
        admissible_challenges_produced: admissible,
        verified_challenges_produced: rounds.iter().map(|r| r.accepted().count()).sum(),
        coverage_adequate: adequate,
        coverage_notes: notes,
    }
}

/// An outcome that never entered the loop.
fn without_rounds(
    decision: Decision,
    confidence: f64,
    output: Option<String>,
    reason: &str,
    note: &str,
) -> Outcome {
    let ship = decision == Decision::Approve;
    Outcome {
        decision,
        confidence,
        output,
        reasons: vec![reason.into()],
        rounds: Vec::new(),
        tier: 0,
        convergence: Convergence {
            is_stable: ship,
            is_oscillating: false,
            budget_exceeded: false,
            rounds_completed: 0,
        },
        coverage: Coverage {
            dimensions_attempted: Vec::new(),
            dimensions_abstained: Vec::new(),
            admissible_challenges_produced: 0,
            verified_challenges_produced: 0,
            coverage_adequate: ship,
            coverage_notes: vec![note.into()],
        },
        should_ship: ship,
    }
}

fn reject_empty() -> Outcome {
    let reason = "An empty draft cannot survive challenge or ship safely.";
    without_rounds(Decision::Reject, 0.2, None, reason, "Empty draft.")
}

fn bypass(draft: &str) -> Outcome {
    let reason = "ARRC bypassed. Classifier and trigger context do not indicate meaningful rebuttal risk.";
    without_rounds(Decision::Approve, 0.91, Some(draft.into()), reason, "Low-risk draft bypassed full loop.")
}
