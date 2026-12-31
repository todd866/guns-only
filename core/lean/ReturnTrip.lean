-- Innermost first. A game can suspend a drive, and a heat can suspend a climb.
inductive Place where
  | game | karts | pass | none
  deriving DecidableEq, Repr

def nextPlace (game karts pass : Bool) : Place :=
  if game then .game else if karts then .karts else if pass then .pass else .none

theorem kartsBeforeBase : nextPlace false true true = .karts := rfl
theorem baseStillWaiting : nextPlace false false true = .pass := rfl
theorem noLostReturn (game karts pass : Bool) :
    nextPlace game karts pass = .none ↔ game = false ∧ karts = false ∧ pass = false := by
  cases game <;> cases karts <;> cases pass <;> decide

def main : IO Unit := do
  for game in [false,true] do
    for karts in [false,true] do
      for pass in [false,true] do
        IO.println (match nextPlace game karts pass with
          | .game => "Game" | .karts => "Karts" | .pass => "Pass" | .none => "None")
