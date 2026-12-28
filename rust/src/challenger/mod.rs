//! Challenge generation. Precision over recall: a dimension with no concrete challenge is
//! reported as abstained rather than faked, and no challenger relies on the verifier to clean up.

mod factual;
mod logical;
mod persona;
pub(crate) mod policy;
mod schema;

use crate::text;
use crate::types::{Category, Challenge, Span};

/// What a sweep over some dimensions produced.
#[derive(Debug, Clone, PartialEq)]
pub struct Generated {
    /// The admissible challenges.
    pub challenges: Vec<Challenge>,
    /// The dimensions that yielded none.
    pub abstained: Vec<Category>,
}

/// Challenges a draft along each dimension.
pub fn generate_challenges(draft: &str, dimensions: &[Category]) -> Generated {
    let mut challenges = Vec::new();
    let mut abstained = Vec::new();
    for &dimension in dimensions {
        let before = challenges.len();
        let found = match dimension {
            Category::Factual => factual::challenges(draft),
            Category::Logical => logical::challenges(draft),
            Category::Schema => schema::challenges(draft),
            Category::Persona => persona::challenges(draft),
            Category::Policy => policy::challenges(draft),
        };
        challenges.extend(found.into_iter().filter(is_admissible));
        if challenges.len() == before {
            abstained.push(dimension);
        }
    }
    Generated { challenges, abstained }
}

const FILLER: [&str; 5] = [
    "this seems wrong",
    "this could be better",
    "this is risky",
    "this feels overconfident",
    "needs improvement",
];

fn is_filler(s: &str) -> bool {
    let s = text::trim(s);
    text::utf16_len(s) < 20 || FILLER.iter().any(|filler| s.eq_ignore_ascii_case(filler))
}

/// Whether a challenge points at real text, has an issue key, and argues something specific.
pub fn is_admissible(c: &Challenge) -> bool {
    !text::trim(&c.target.text).is_empty()
        && !text::trim(&c.issue_key).is_empty()
        && !is_filler(&c.counterargument)
        && !is_filler(&c.failure_scenario)
}

fn span_id(prefix: &str, span: &Span) -> String {
    format!("{prefix}:{}-{}", span.start, span.end)
}

/// The span of the draft's opening, which stands for the draft as a whole.
fn opening_span(draft: &str) -> Option<Span> {
    Span::find(draft, text::opening(draft))
}
