//! Scoped repair: verified challenges change their own span and nothing else. What cannot be
//! repaired locally is reported as unresolvable instead of getting a partial fix.

use std::borrow::Cow;

use crate::text::patterns;
use crate::types::{Category, Challenge, Change, Revision, Span, Verification, accepted};

patterns! {
    ALWAYS = r"\balways\b";
    NEVER = r"\bnever\b";
    GUARANTEE = r"\bguaranteed?\b";
    GUARANTEES = r"\bguarantees\b";
    DEFINITELY = r"\bdefinitely\b";
    CERTAINLY = r"\bcertainly\b";
    IMPOSSIBLE = r"\bimpossible\b";
    MUST = r"\bmust\b";
    SINGLE_REASON = r"\b(is|are)\s+(\w+)\s+because\b";
    VAGUE_BOUNDARY = r"\b(may be|in some cases|special cases|when appropriate)\b";
}

/// `text`, with absolute words swapped for defensible ones.
fn soften(text: &str) -> String {
    let mut text = text.to_owned();
    for (pattern, softer) in [
        (&ALWAYS, "usually"),
        (&NEVER, "rarely"),
        (&GUARANTEE, "likely"),
        (&GUARANTEES, "strongly suggests"),
        (&DEFINITELY, "likely"),
        (&CERTAINLY, "with reasonable confidence"),
        (&IMPOSSIBLE, "unlikely"),
        (&MUST, "should"),
    ] {
        if let Cow::Owned(softened) = pattern.replace_all(&text, softer) {
            text = softened;
        }
    }
    text
}

/// The repaired text and the reason for it, or `None` when no local repair is safe.
fn repair(text: &str, category: Category) -> Option<(String, &'static str)> {
    let (repaired, reason) = match category {
        Category::Factual => (
            soften(text),
            "Softened absolute language to reflect defensible confidence within targeted span.",
        ),
        Category::Logical => (
            soften(&SINGLE_REASON.replace(text, "${1} partially ${2} because")),
            "Qualified inferential conclusion to acknowledge gap between premise and conclusion.",
        ),
        Category::Policy => (
            VAGUE_BOUNDARY.replace_all(text, "${1} (criteria to be specified)").into_owned(),
            "Marked vague policy boundary for explicit criteria specification.",
        ),
        Category::Schema | Category::Persona => return None,
    };
    (repaired != text).then_some((repaired, reason))
}

/// Applies every accepted challenge, in draft order. `verifications[i]` answers `challenges[i]`.
pub fn revise_draft(draft: &str, challenges: &[Challenge], verifications: &[Verification]) -> Revision {
    let mut accepted: Vec<_> = accepted(challenges, verifications).collect();
    accepted.sort_by_key(|c| c.target.start);

    let mut output = draft.to_owned();
    let mut changes = Vec::new();
    let mut unresolvable = Vec::new();
    // How far earlier repairs moved the text after them.
    let mut shift: isize = 0;

    for challenge in accepted {
        let target = &challenge.target;
        let fix = target
            .start
            .checked_add_signed(shift)
            .filter(|&start| output.get(start..).is_some_and(|rest| rest.starts_with(&target.text)))
            .and_then(|start| Some((start, repair(&target.text, challenge.category)?)));
        let Some((start, (repaired, reason))) = fix else {
            unresolvable.push(challenge.issue_key.clone());
            continue;
        };
        output.replace_range(start..start + target.text.len(), &repaired);
        shift += repaired.len() as isize - target.text.len() as isize;
        changes.push(Change {
            issue_key: challenge.issue_key.clone(),
            original_span: target.clone(),
            revised_span: Span { start, end: start + repaired.len(), text: repaired },
            reason: reason.into(),
        });
    }

    Revision { unchanged: output == draft, output, changes, unresolvable }
}
