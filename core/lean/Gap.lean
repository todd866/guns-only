-- Signed metres along a shared road, positive when this driver leads.
def cue (gap : Int) : Int :=
  if gap ≥ 25 ∨ gap ≤ -25 then gap else 0

theorem oppositeSeats (gap : Int) : cue (-gap) = -(cue gap) := by
  unfold cue
  split <;> split <;> omega

theorem nearby (gap : Int) (lo : -25 < gap) (hi : gap < 25) : cue gap = 0 := by
  unfold cue
  split <;> omega

def main : IO Unit := do
  for metres in [-3000, -25, -24, 0, 24, 25, 3000] do
    IO.println s!"{metres} {cue metres}"
