import numpy as np


regime = np.repeat([0, 1], 6)
single_nulls = np.where(regime[None, :] == np.arange(2)[:, None], 10.0, 0.0)
auxiliary_half_width = 0.05
any_dominator = (single_nulls[:, None] - single_nulls[None, :] > auxiliary_half_width).any(axis=2).any(axis=0)
assert any_dominator.all()
print(f"crossing nulls: static baselines with a certified local dominator = {any_dominator.sum()}/2")

# In the first fixture the public opening observation separates the regimes.
# In the second fixture it never separates them. The same scorer may not use
# the latent regime to pick the comparator in the second fixture.
for label, observation in (("observable", regime), ("hidden", np.zeros_like(regime))):
    policy = np.array([np.argmax(single_nulls[:, observation == o].mean(axis=1)) for o in np.unique(observation)])
    chosen = single_nulls[policy[observation], np.arange(regime.size)]
    dominated = ((single_nulls - chosen) > auxiliary_half_width).any()
    expected_dominated = label == "hidden"
    assert dominated == expected_dominated
    print(f"{label}: frozen policy values {chosen[0]:.0f}/{chosen[-1]:.0f}, certified local dominator={dominated}")
    if not dominated:
        hurdle = 0.05 * 6.0
        equal_forward = int(np.count_nonzero(chosen - chosen >= hurdle))
        better_forward = int(np.count_nonzero(chosen + 2 - chosen >= hurdle))
        print(f"both-run forwards vs frozen policy: identical {equal_forward}/12, +2 candidate {better_forward}/12")
