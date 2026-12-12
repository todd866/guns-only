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

def padScore (cm : Int) : Int :=
  if cm < 0 then -1 else 100 - clip 0 1000 (cm - 100) / 10

def tier (ms : Int) : Int :=
  if ms < 5000 then 0 else if ms < 15000 then 1 else if ms < 30000 then 2 else 3

def finalScore (ok f s c : Int) : Int :=
  let cost := max (f - 23500) (23500 - f) + 20 * max 0 (s - 100) + 4 * max c (-c)
  if ok = 1 then 100 - min 100 ((cost + 99) / 200) else -1

theorem pad_order (a b : Int) (h : 0 ≤ a) (k : a ≤ b) :
    0 ≤ padScore b ∧ padScore b ≤ padScore a ∧ padScore a ≤ 100 := by
  unfold padScore clip
  omega

theorem longer_hover (a b : Int) (h : a ≤ b) : tier a ≤ tier b := by
  unfold tier
  omega

theorem no_credit (ok f s c : Int) (h : ok ≠ 1) : finalScore ok f s c = -1 := by
  simp [finalScore, h]

theorem valid_score (f s c : Int) : 0 ≤ finalScore 1 f s c ∧ finalScore 1 f s c ≤ 100 := by
  simp only [finalScore, ite_true]
  omega

theorem centreline (s : Int) (h : s ≤ 100) : finalScore 1 23500 s 0 = 100 := by
  simp only [finalScore, ite_true]
  omega

def circuitRank (ms cm : Int) : Int :=
  min (tier ms) (if cm < 0 then 0 else if cm ≤ 100 then 3 else
    if cm ≤ 300 then 2 else if cm ≤ 500 then 1 else 0)

theorem circuit_credit (ms cm : Int) :
    0 < circuitRank ms cm ↔ 5000 ≤ ms ∧ 0 ≤ cm ∧ cm ≤ 500 := by
  unfold circuitRank tier
  repeat' split
  all_goals omega

theorem circuit_gold (ms cm : Int) :
    circuitRank ms cm = 3 ↔ 30000 ≤ ms ∧ 0 ≤ cm ∧ cm ≤ 100 := by
  unfold circuitRank tier
  repeat' split
  all_goals omega

-- Executable conformance vectors cover stops, reversals and saturation.
def main : IO Unit := do
  for x in [-full, -1, 0, 1, full / 2, full] do
    for y in [-full, -1, 0, 1, full] do
      for d in [-1, 0, 1, full / 3, full, 2 * full] do
        IO.println s!"{x} {y} {d} {slew x y d} {lever x y}"
  for x in ([-2147483648, -1, 0, 100, 109, 110, 1099, 1100, 4999, 5000, 14999, 15000, 29999, 30000, 2147483647] : List Int) do
    IO.println s!"pad {x} {padScore x} {tier x}"
  for ms in ([-1, 4999, 5000, 14999, 15000, 29999, 30000] : List Int) do
    for cm in ([-1, 0, 100, 101, 300, 301, 500, 501] : List Int) do
      IO.println s!"rank {ms} {cm} {circuitRank ms cm}"
  for ok in ([0, 1] : List Int) do
    for f in ([-2147483648, 23399, 23400, 23500, 23601, 27500] : List Int) do
      for s in ([0, 100, 101, 2147483647] : List Int) do
        for c in ([-2147483648, -25, 0, 25] : List Int) do
          IO.println s!"final {ok} {f} {s} {c} {finalScore ok f s c}"
