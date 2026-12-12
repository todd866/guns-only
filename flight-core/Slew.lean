import Std

-- Integer control law, after the host quantises time and travel.
def full : Int := 10000000
def clip (lo hi x : Int) := max lo (min hi x)
def slew (x y d : Int) :=
  let step := clip 0 (2 * full) d
  x + clip (-step) step (y - x)
def lever (x travel : Int) := clip 0 full (clip 0 full x + travel)

theorem moves_toward (x y d : Int) :
    min x y ≤ slew x y d ∧ slew x y d ≤ max x y ∧
    -(max 0 d) ≤ slew x y d - x ∧ slew x y d - x ≤ max 0 d := by
  simp only [slew, clip, full]
  omega

theorem stick_stops (x y d : Int) (hx : -full ≤ x ∧ x ≤ full)
    (hy : -full ≤ y ∧ y ≤ full) :
    -full ≤ slew x y d ∧ slew x y d ≤ full := by
  have h := moves_toward x y d
  omega

theorem spring_return (x d : Int) (hx : -full ≤ x ∧ x ≤ full) (hd : d ≥ 0) :
    max (slew x 0 d) (-(slew x 0 d)) = max 0 (max x (-x) - d) := by
  simp only [slew, clip]
  omega

theorem lever_stops (x d : Int) : 0 ≤ lever x d ∧ lever x d ≤ full := by
  unfold lever clip full
  omega

theorem lever_holds (x : Int) (hx : 0 ≤ x ∧ x ≤ full) : lever x 0 = x := by
  unfold lever clip
  omega

-- Executable conformance vectors cover stops, reversals and saturation.
def main : IO Unit := do
  for x in [-full, -1, 0, 1, full / 2, full] do
    for y in [-full, -1, 0, 1, full] do
      for d in [-1, 0, 1, full / 3, full, 2 * full] do
        IO.println s!"{x} {y} {d} {slew x y d} {lever x y}"
