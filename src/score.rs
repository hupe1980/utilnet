//! Evaluate the current inference policy on one held-out group.
use std::{collections::BTreeSet, fmt};

use crate::{LineEnd, Network, QuestionKind, Role};

/// A reason to reject a comparison. No private reference values are included.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScoreError {
    /// A feeder label could reveal the answer.
    Feeder,
    /// An acceptance or separation could hide a finding.
    Reviewed,
    /// Both positive and negative labels for the same unordered pair.
    Contradiction,
}

impl fmt::Display for ScoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Feeder => "forbidden feeder label",
            Self::Reviewed => "score before accepting or separating",
            Self::Contradiction => "contradictory reference",
        })
    }
}
impl std::error::Error for ScoreError {}

/// Aggregate counts for one [inference comparison](Network::score).
/// Pool disjoint groups by summing counts before computing rates.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct InferenceScore {
    /// Inferred pairs confirmed by a positive label.
    pub tp: usize,
    /// Inferred pairs contradicted by a negative label.
    pub fp: usize,
    /// Positive pairs absent from inference.
    pub missed: usize,
    /// Inferred pairs with no reference label.
    pub unknown: usize,
    /// Eligible negative labels, including pairs correctly left apart.
    pub negatives: usize,
    /// Eligible ends with no candidates.
    pub loose: usize,
    /// Eligible ends with unresolved candidates.
    pub ambiguous: usize,
    /// Distinct eligible line ends.
    pub ends: usize,
    /// Recorded pairs, excluded from prediction and label counts.
    pub recorded: usize,
    /// Distinct invalid reference pairs and ends.
    pub excluded: usize,
}

fn ratio(a: f64, b: f64) -> Option<f64> {
    (b > 0.).then(|| a / b)
}
impl InferenceScore {
    /// Precision among judged predictions. Without negative labels this is positive-only.
    pub fn precision(self) -> Option<f64> {
        ratio(self.tp as f64, self.tp as f64 + self.fp as f64)
    }
    /// Fraction of eligible positives inferred.
    pub fn recall(self) -> Option<f64> {
        ratio(self.tp as f64, self.tp as f64 + self.missed as f64)
    }
    /// Fraction of inferred connections with a known label.
    pub fn judged(self) -> Option<f64> {
        let known = self.tp as f64 + self.fp as f64;
        ratio(known, known + self.unknown as f64)
    }
}

impl Network {
    /// Score the current reach against independently labelled pairs and line ends.
    /// Use one clean held-out group per call. Reversed pairs and duplicate ends count once.
    /// Contradictory labels are rejected even for recorded or missing pairs. Recorded pairs
    /// are ignored. Missing ids, self-pairs, containers and ends on non-lines count as excluded.
    /// Leave `ends` empty to skip end evaluation. The drawing and answers are unchanged.
    ///
    /// Returns [ScoreError] for contradictory labels, feeder labels or existing review decisions.
    pub fn score(
        &self,
        positive: &[(&str, &str)],
        negative: &[(&str, &str)],
        ends: &[(&str, LineEnd)],
    ) -> Result<InferenceScore, ScoreError> {
        if !self.accepted.is_empty() || !self.apart.is_empty() {
            return Err(ScoreError::Reviewed);
        }
        if self.elements.iter().any(|e| e.feeder.is_some()) {
            return Err(ScoreError::Feeder);
        }
        fn pairs<'a>(input: &[(&'a str, &'a str)]) -> BTreeSet<(&'a str, &'a str)> {
            input.iter().map(|&(a, b)| (a.min(b), a.max(b))).collect()
        }
        let yes = pairs(positive);
        let no = pairs(negative);
        if !yes.is_disjoint(&no) {
            return Err(ScoreError::Contradiction);
        }
        let inference = self.inference();
        let mut score = InferenceScore { recorded: self.links.len(), ..Default::default() };
        for (labels, expected) in [(yes, true), (no, false)] {
            for (a, b) in labels {
                let (Some(&i), Some(&j)) = (self.by_id.get(a), self.by_id.get(b)) else {
                    score.excluded += 1;
                    continue;
                };
                if i == j || [i, j].iter().any(|&k| self.elements[k].role == Role::Container) {
                    score.excluded += 1;
                    continue;
                }
                let key = (i.min(j), i.max(j));
                if self.pairs.contains_key(&key) {
                    continue;
                }
                if self.elements[i].recorded_only || self.elements[j].recorded_only {
                    score.excluded += 1;
                    continue;
                }
                let predicted = inference.pairs.contains_key(&key);
                if expected {
                    if predicted {
                        score.tp += 1;
                    } else {
                        score.missed += 1;
                    }
                } else {
                    score.negatives += 1;
                    score.fp += usize::from(predicted);
                }
            }
        }
        score.unknown = inference.links.len() - score.tp - score.fp;
        if !ends.is_empty() {
            let mut eligible: BTreeSet<_> = ends.iter().copied().collect();
            let supplied = eligible.len();
            eligible
                .retain(|(id, _)| self.element(id).is_some_and(|e| e.role == Role::Line && !e.recorded_only));
            score.ends = eligible.len();
            score.excluded += supplied - score.ends;
            for q in &inference.questions {
                if let Some(end) = q.end() {
                    if eligible.contains(&(q.elements[0].as_str(), end)) {
                        match q.kind {
                            QuestionKind::LooseEnd { .. } => score.loose += 1,
                            QuestionKind::SeveralCandidates { .. } => score.ambiguous += 1,
                            _ => {}
                        }
                    }
                }
            }
        }
        Ok(score)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Coord, Element};
    #[test]
    fn score_skips_traces() {
        let mut net = Network::new();
        net.add(Element::line("L", "line", vec![Coord::new(0., 0.), Coord::new(1., 0.)])).unwrap();
        assert_eq!(net.score(&[], &[], &[("L", LineEnd::Start)]).unwrap().loose, 1);
        assert!(net.cache.get().is_none());
    }
}
