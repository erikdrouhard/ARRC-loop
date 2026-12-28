//! The TypeScript suite, ported to the public API.

use arrc_loop::*;

const QUICK_START: &str = "The API always returns JSON and never fails silently.";

fn high_stakes() -> TriggerContext {
    TriggerContext { high_stakes: true, ..Default::default() }
}

fn strict_schema() -> TriggerContext {
    TriggerContext { has_strict_schema: true, ..Default::default() }
}

fn challenge() -> Challenge {
    Challenge {
        id: "test:0-9".into(),
        issue_key: "test:key:0".into(),
        category: Category::Factual,
        severity: Severity::Medium,
        target: Span { text: "test text".into(), start: 0, end: 9 },
        counterargument: "A specific counterargument for testing purposes.".into(),
        failure_scenario: "A specific failure scenario for testing purposes.".into(),
        signal: 0.8,
    }
}

fn verdict(accepted: bool) -> Verification {
    Verification {
        accepted,
        confidence: 0.8,
        rationale: "Set by the test.".into(),
        evidence: None,
        abstained: None,
    }
}

/// A round with one challenge.
fn round(number: u64, accepted: bool, revised: bool) -> Round {
    let revision = Revision {
        output: "It usually works.".into(),
        changes: vec![],
        unchanged: false,
        unresolvable: vec![],
    };
    Round {
        round: number,
        challenges: vec![challenge()],
        verifications: vec![verdict(accepted)],
        revision: revised.then_some(revision),
    }
}

/// A loop that stopped stable, with adequate coverage and a changed draft.
fn evidence(rounds: Vec<Round>) -> Evidence {
    Evidence {
        original: "It always works.".into(),
        current: "It usually works.".into(),
        task_type: TaskType::General,
        tier: 2,
        convergence: Convergence {
            is_stable: true,
            is_oscillating: false,
            budget_exceeded: false,
            rounds_completed: rounds.len(),
        },
        coverage: Coverage {
            dimensions_attempted: vec![Category::Factual],
            dimensions_abstained: vec![],
            admissible_challenges_produced: 1,
            verified_challenges_produced: 1,
            coverage_adequate: true,
            coverage_notes: vec![],
        },
        rounds,
    }
}

// Classifier and tiers

#[test]
fn classify_flags_absolute_language_without_evidence() {
    let a = classify(QUICK_START, &Input::new(QUICK_START));
    assert!(a.score > 0.2);
    assert!(a.flagged_dimensions.contains(&Category::Factual));
    assert!(a.reasons.iter().any(|r| r.contains("absolute")));
}

#[test]
fn classify_raises_the_tier_for_high_stakes() {
    let draft = "A simple note.";
    let a = classify(draft, &Input { metadata: high_stakes(), ..Input::new(draft) });
    assert!(a.recommended_tier >= 2);
}

#[test]
fn classify_flags_schema_tasks_without_constraint_language() {
    let draft = "Return an object with whatever fields seem right.";
    let a = classify(draft, &Input { task_type: TaskType::Schema, ..Input::new(draft) });
    assert!(a.flagged_dimensions.contains(&Category::Schema));
}

#[test]
fn tiers_follow_the_trigger_context() {
    assert_eq!(select_tier(&TriggerContext::default()), 0);
    assert_eq!(select_tier(&high_stakes()), 2);
    assert_eq!(select_tier(&strict_schema()), 3);
}

// Challengers and verifiers

#[test]
fn factual_challenger_targets_an_absolute_claim() {
    let draft = "The API always returns JSON.";
    let g = generate_challenges(draft, &[Category::Factual]);
    assert_eq!(g.challenges.len(), 1);
    assert_eq!(g.challenges[0].target, Span { text: draft.into(), start: 0, end: draft.len() });
    assert_eq!(g.challenges[0].issue_key, "factual:always:0");
    assert!(is_admissible(&g.challenges[0]));
}

#[test]
fn factual_challenger_abstains_when_there_is_nothing_to_challenge() {
    let g = generate_challenges("This is a simple note with no claims.", &[Category::Factual]);
    assert!(g.challenges.is_empty());
    assert_eq!(g.abstained, [Category::Factual]);
}

#[test]
fn logical_challenger_finds_a_single_reason_argument() {
    let g = generate_challenges("The system is secure because it uses encryption.", &[Category::Logical]);
    assert_eq!(g.challenges[0].severity, Severity::Medium);
    assert!(g.challenges[0].counterargument.contains("\"is secure\""));
}

#[test]
fn schema_verifier_accepts_a_constructible_failure() {
    let draft = "Return a flexible object with any fields.";
    let g = generate_challenges(draft, &[Category::Schema]);
    let v = verify_challenges(&g.challenges, draft);
    assert_eq!(v.len(), 2);
    assert!(v[0].accepted && v[0].evidence.is_some());
}

#[test]
fn policy_verifier_accepts_a_missing_boundary() {
    let draft = "Refunds may be granted in special cases.";
    let g = generate_challenges(draft, &[Category::Policy]);
    assert!(verify_challenges(&g.challenges, draft)[0].accepted);
}

#[test]
fn a_challenge_is_stale_once_its_target_is_gone() {
    let v = verify(&challenge(), "Another draft.");
    assert!(!v.accepted && v.rationale.contains("stale"));
}

#[test]
fn filler_and_blank_targets_are_not_admissible() {
    assert!(is_admissible(&challenge()));
    assert!(!is_admissible(&Challenge { counterargument: "This feels overconfident".into(), ..challenge() }));
    assert!(!is_admissible(&Challenge {
        target: Span { text: " ".into(), start: 0, end: 1 },
        ..challenge()
    }));
}

// Reviser

#[test]
fn reviser_changes_only_the_targeted_span() {
    let draft = "The API always returns JSON. Response times average 200ms under normal load.";
    let g = generate_challenges(draft, &[Category::Factual]);
    let r = revise_draft(draft, &g.challenges, &[verdict(true)]);
    assert_eq!(r.output, "The API usually returns JSON. Response times average 200ms under normal load.");
    assert_eq!(r.changes.len(), 1);
}

#[test]
fn reviser_tracks_spans_after_a_repair_that_moves_the_text() {
    let draft = "Café is impossible. It is impossible to fix.";
    let g = generate_challenges(draft, &[Category::Factual]);
    let r = revise_draft(draft, &g.challenges, &[verdict(true), verdict(true)]);
    assert_eq!(r.output, "Café is unlikely. It is unlikely to fix.");
    for Change { revised_span: s, .. } in &r.changes {
        assert_eq!(r.output[s.start..s.end], s.text);
    }
}

#[test]
fn reviser_reports_a_span_it_cannot_place() {
    // Past the end, and inside a character.
    for start in [90, 1] {
        let c = Challenge { target: Span { text: "gone".into(), start, end: start + 4 }, ..challenge() };
        let r = revise_draft("éa", &[c], &[verdict(true)]);
        assert!(r.unchanged);
        assert_eq!(r.unresolvable, ["test:key:0"]);
    }
}

// Resolver

#[test]
fn resolve_approves_when_no_challenge_survives_adequate_coverage() {
    let o = resolve(evidence(vec![round(1, false, false)]));
    assert_eq!((o.decision, o.should_ship), (Decision::Approve, true));
}

#[test]
fn resolve_narrows_when_a_scoped_revision_addressed_the_challenge() {
    let o = resolve(evidence(vec![round(1, true, true)]));
    assert_eq!((o.decision, o.should_ship), (Decision::Narrow, true));
}

#[test]
fn resolve_escalates_when_an_issue_comes_back_after_revision() {
    let rounds = vec![round(1, true, true), round(2, true, false)];
    assert!(has_oscillation(&rounds) && !has_oscillation(&rounds[..1]));
    let mut e = evidence(rounds);
    e.convergence.is_stable = false;
    e.convergence.is_oscillating = true;
    let o = resolve(e);
    assert_eq!((o.decision, o.should_ship), (Decision::Escalate, false));
}

#[test]
fn core_invariant_stable_under_weak_coverage_escalates() {
    let mut e = evidence(vec![]);
    e.coverage.coverage_adequate = false;
    let o = resolve(e);
    assert_eq!((o.decision, o.should_ship), (Decision::Escalate, false));
    assert!(o.reasons[0].contains("Stability without adequate challenge coverage is not convergence"));
}

// The whole loop

#[test]
fn run_approves_a_low_risk_draft_without_a_round() {
    let o = run_arrc(&Input::new("Thanks, I updated the formatting."));
    assert_eq!((o.decision, o.should_ship, o.rounds.len()), (Decision::Approve, true, 0));
}

#[test]
fn run_rejects_an_empty_draft() {
    let o = run_arrc(&Input::new(" \u{A0}\n"));
    assert_eq!((o.decision, o.should_ship, o.output), (Decision::Reject, false, None));
}

#[test]
fn run_narrows_the_quick_start_once_the_revision_holds() {
    let o = run_arrc(&Input {
        task_type: TaskType::Reasoning,
        metadata: high_stakes(),
        ..Input::new(QUICK_START)
    });
    assert_eq!((o.decision, o.should_ship), (Decision::Narrow, true));
    assert_eq!(o.output.as_deref(), Some("The API usually returns JSON and rarely fails silently."));
    assert!(o.coverage.coverage_adequate && o.coverage.dimensions_abstained.is_empty());
}

#[test]
fn run_does_not_count_a_cleared_rechallenge_as_abstention() {
    let draft = "Deploys always succeed. The changelog is in docs/CHANGES.md.";
    let o = run_arrc(&Input { metadata: high_stakes(), ..Input::new(draft) });
    assert_eq!(o.decision, Decision::Narrow);
    assert_eq!(o.output.as_deref(), Some("Deploys usually succeed. The changelog is in docs/CHANGES.md."));
    assert_eq!((o.rounds.len(), o.rounds[1].challenges.len()), (2, 0));
    assert!(o.coverage.coverage_notes.iter().any(|n| n.contains("Scoped revisions held")));
}

#[test]
fn run_escalates_when_a_dimension_abstains_in_the_first_sweep() {
    let draft =
        "Schema: field \"email\" is required, type string, format email. Invalid input returns error 400.";
    let o = run_arrc(&Input { task_type: TaskType::Schema, metadata: strict_schema(), ..Input::new(draft) });
    assert_eq!(o.decision, Decision::Escalate);
    assert_eq!(o.coverage.dimensions_abstained, [Category::Schema]);
}

#[test]
fn run_escalates_a_brittle_schema_at_tier_3() {
    let draft = "Return a flexible object with any fields that seem right.";
    let o = run_arrc(&Input { task_type: TaskType::Schema, metadata: strict_schema(), ..Input::new(draft) });
    assert_eq!((o.decision, o.tier, o.should_ship), (Decision::Escalate, 3, false));
}

#[test]
fn run_challenges_vague_policies() {
    let draft = "Refunds may be granted in special cases.";
    let o = run_arrc(&Input { task_type: TaskType::Policy, metadata: high_stakes(), ..Input::new(draft) });
    assert!(o.coverage.dimensions_attempted.contains(&Category::Policy));
}

#[test]
fn run_asks_for_a_rewrite_of_a_persona_without_boundaries() {
    let draft = "I can answer as the brand voice, but the persona constraints are not written down yet.";
    let metadata = TriggerContext { requires_persona_durability: true, ..Default::default() };
    let o = run_arrc(&Input { task_type: TaskType::Persona, metadata, ..Input::new(draft) });
    assert_eq!((o.decision, o.tier), (Decision::Revise, 3));
}

// Relay

#[test]
fn relay_trims_keeps_lineage_and_notes_what_is_missing() {
    let c = Challenge { counterargument: " why ".into(), ..challenge() };
    let r = relay_challenge((&c).into(), RelayMode::Auto);
    assert_eq!((r.payload.counterargument.as_str(), r.payload.issue_key.as_str()), ("why", "test:key:0"));
    assert!(r.notes.is_empty());
    let r =
        relay_challenge((&Challenge { issue_key: String::new(), ..challenge() }).into(), RelayMode::Manual);
    assert_eq!((r.notes.len(), r.context.relay_mode), (1, RelayMode::Manual));
}
