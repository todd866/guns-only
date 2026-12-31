-- A lost pad holds only its rider. The shared cable never stops.
def advances (connected onLift : Bool) : Bool := connected || onLift

theorem missing_run_holds : advances false false = false := rfl
theorem cable_moves (connected : Bool) : advances connected true = true := by
  cases connected <;> rfl
theorem present_rider_moves (onLift : Bool) : advances true onLift = true := rfl

def main : IO Unit := do
  for connected in [false, true] do
    for onLift in [false, true] do
      IO.println (advances connected onLift)
