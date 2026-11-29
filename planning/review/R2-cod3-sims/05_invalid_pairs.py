import numpy as np


# Candidate-only engine departure loses the difficult seeds. Those payoffs are
# visible to this known-answer oracle, not available to the production scorer.
gain = np.tile([1.0] * 20 + [-12.0] * 4, (2, 12, 1))
complete = gain.mean(axis=2)
valid = gain > -12.0
available_case = np.sum(gain * valid, axis=2) / np.sum(valid, axis=2)
fixed_denominator_zero_fill = (gain * valid).mean(axis=2)
assert np.all(complete < 0) and np.all(fixed_denominator_zero_fill > 0.5)
print(f"per-cell means: complete {complete[0,0]:+.3f}, drop invalid {available_case[0,0]:+.3f}, zero-fill {fixed_denominator_zero_fill[0,0]:+.3f}")
print(f"both-run cells above 0.5 exactly: complete={(complete >= 0.5).all(axis=0).sum()}, drop={(available_case >= 0.5).all(axis=0).sum()}")
print(f"locked contract: {valid.shape[1]} cells retained, missing pairs={(~valid).sum()}, affected rank withheld")
