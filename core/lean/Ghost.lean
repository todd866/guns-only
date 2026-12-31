-- Each driver starts with the same road and initial car. The steering
-- and pedals are quantised *before* either car receives the inputs.
namespace Ghost

variable {Car Input : Type}
def run (tick : Car → Input → Car) (start : Car) (inputs : List Input) :=
  inputs.foldl tick start

-- For every prefix, including the crossing tick. Free steering after
-- the finish lies outside the recording.
theorem sameRun (tick : Car → Input → Car) (start : Car)
    (live saved : List Input) (same : live = saved) (n : Nat) :
    run tick start (live.take n) = run tick start (saved.take n) := by
  rw [same]

-- Replay input from an older model must never change the result for
-- the current model. The lifetime score is tracked independently.
def keep (prior : Option Nat) (ticks : Nat) :=
  match prior with
  | none => ticks
  | some t => min t ticks

def selectRun (record : Option Nat) (model current ticks : Nat) :=
  keep (if model = current then record else none) ticks

theorem fresh (record : Option Nat) (model current ticks : Nat) (h : model ≠ current) :
    selectRun record model current ticks = ticks := by
  simp [selectRun, h, keep]

theorem faster (model prior ticks : Nat) :
    selectRun (some prior) model model ticks ≤ prior ∧
    selectRun (some prior) model model ticks ≤ ticks := by
  simp [selectRun, keep]
  omega

theorem preserve (historical current : Nat) (h : historical ≤ current) :
    keep (some historical) current = historical := by
  exact Nat.min_eq_left h

-- A checkpoint due now has either been consumed on this tick, or the
-- recording must leave the race. An exhausted schedule can coast.
def overdue (now : Nat) (pending : List Nat) : Bool :=
  match pending with
  | [] => false
  | due :: _ => decide (now ≥ due)

theorem dueNow (t : Nat) (rest : List Nat) : overdue t (t :: rest) = true := by
  simp [overdue]

theorem notYet (now due : Nat) (rest : List Nat) (h : now < due) :
    overdue now (due :: rest) = false := by
  simp [overdue, h]

end Ghost
