"""R5 A-03: nondimensionalized Newton merit, trust region and stopping (P5 §43.3).

Numpy-only. Run: python3 -I planning/review/R5-sims/P5/a03_newton_scaling.py

1. The review's merit example: a trial moving the residual from (1, 1000 Pa) to (0.5, 1100 Pa)
   is rejected by raw phi = 1/2||F||^2 in Pa, accepted in MPa, and accepted identically in both
   units once the residual is scaled by D_F.
2. Constant row scaling leaves the exact Newton direction unchanged (so the concern is
   globalization, stopping and conditioning, not the exact step).
3. Raw infinity-norm stopping and a raw step norm depend on the unit; scaled ones do not.
"""
import numpy as np


def phi(F):
    return 0.5 * float(F @ F)


def part1():
    print("== 1. Armijo merit decision under a change of unit")
    old_pa = np.array([1.0, 1000.0])
    new_pa = np.array([0.5, 1100.0])
    to_mpa = np.array([1.0, 1e-6])
    old_mpa, new_mpa = old_pa * to_mpa, new_pa * to_mpa
    print(f"raw, Pa : phi {phi(old_pa)!r} -> {phi(new_pa)!r}  improves = {phi(new_pa) < phi(old_pa)}")
    print(f"raw, MPa: phi {phi(old_mpa)!r} -> {phi(new_mpa)!r}  improves = {phi(new_mpa) < phi(old_mpa)}")
    assert phi(old_pa) == 500000.5 and phi(new_pa) == 605000.125
    assert np.isclose(phi(old_mpa), 0.5000005) and np.isclose(phi(new_mpa), 0.125000605)
    assert phi(new_pa) > phi(old_pa) and phi(new_mpa) < phi(old_mpa)
    DF_pa = np.array([1.0, 1000.0])          # reference scale: 1000 Pa for the pressure-type block
    DF_mpa = DF_pa * to_mpa                  # the same physical scale expressed in MPa
    s_old_pa, s_new_pa = old_pa / DF_pa, new_pa / DF_pa
    s_old_mpa, s_new_mpa = old_mpa / DF_mpa, new_mpa / DF_mpa
    print(f"scaled, Pa : phi {phi(s_old_pa):.6g} -> {phi(s_new_pa):.6g}")
    print(f"scaled, MPa: phi {phi(s_old_mpa):.6g} -> {phi(s_new_mpa):.6g}")
    assert np.isclose(phi(s_old_pa), 1.0) and np.isclose(phi(s_new_pa), 0.73)
    assert np.isclose(phi(s_old_pa), phi(s_old_mpa)) and np.isclose(phi(s_new_pa), phi(s_new_mpa))


def part2():
    print("\n== 2. Exact Newton direction is invariant under constant row scaling")
    rng = np.random.default_rng(20261128)
    worst = 0.0
    for _ in range(200):
        n = 6
        J = rng.normal(size=(n, n)) + n * np.eye(n)
        F = rng.normal(size=n)
        D = np.diag(10.0 ** rng.uniform(-6, 6, size=n))
        d0 = -np.linalg.solve(J, F)
        d1 = -np.linalg.solve(D @ J, D @ F)
        worst = max(worst, np.max(np.abs(d1 - d0)) / np.max(np.abs(d0)))
    print(f"max relative difference over 200 random systems, row scales 1e-6..1e6: {worst:.1e}")
    assert worst < 1e-6


def part3():
    print("\n== 3. Stopping and step tests: raw norms depend on units, scaled norms do not")
    F_pa = np.array([2e-9, 5e-7])        # [mass block kg/s, momentum block Pa]
    F_mpa = F_pa * np.array([1.0, 1e-6])
    tau = 1e-8
    print(f"raw ||F||inf <= {tau:g}: Pa -> {np.max(np.abs(F_pa)) <= tau}, MPa -> {np.max(np.abs(F_mpa)) <= tau}")
    DF_pa = np.array([1.0, 1e3])
    DF_mpa = DF_pa * np.array([1.0, 1e-6])
    sc_pa = np.max(np.abs(F_pa / DF_pa))
    sc_mpa = np.max(np.abs(F_mpa / DF_mpa))
    print(f"scaled ||D_F^-1 F||inf: Pa {sc_pa:.3g}, MPa {sc_mpa:.3g} -> same decision {sc_pa <= tau} / {sc_mpa <= tau}")
    assert (np.max(np.abs(F_pa)) <= tau) != (np.max(np.abs(F_mpa)) <= tau)
    assert np.isclose(sc_pa, sc_mpa)
    dx_pa = np.array([3.0, 2.0e4])       # [mass flow kg/s, pressure Pa]
    dx_mpa = dx_pa * np.array([1.0, 1e-6])
    Dx_pa = np.array([max(1.0, 0.0), 1e5])   # absolute floors: 1 kg/s, 0.1 MPa
    Dx_mpa = Dx_pa * np.array([1.0, 1e-6])
    print(f"raw step inf-norm: Pa {np.max(np.abs(dx_pa)):.3g}, MPa {np.max(np.abs(dx_mpa)):.3g}; "
          f"scaled: {np.max(np.abs(dx_pa / Dx_pa)):.3g} / {np.max(np.abs(dx_mpa / Dx_mpa)):.3g}")
    assert np.isclose(np.max(np.abs(dx_pa / Dx_pa)), np.max(np.abs(dx_mpa / Dx_mpa)))


if __name__ == "__main__":
    part1()
    part2()
    part3()
    print("\nALL ASSERTIONS PASSED")
