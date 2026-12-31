-- An occupied buggy entering the end of its own route earns one arrival.
def reached (before driver inside : Bool) : Bool :=
  before || (driver && inside)

theorem parkedCannotFinish (before inside : Bool) :
    reached before false inside = before := by cases before <;> rfl

theorem keepArrival (driver inside : Bool) :
    reached true driver inside = true := rfl

theorem bothNeeded (a b x y : Bool) :
    (reached false a x && reached false b y) = true ↔
    a = true ∧ x = true ∧ b = true ∧ y = true := by
  cases a <;> cases b <;> cases x <;> cases y <;> decide

inductive Leg where
  | off | climbing | summit | descending | valley
  deriving DecidableEq, Repr

def arrive (leg : Leg) (first second : Bool) : Leg :=
  if first && second then
    match leg with
    | .climbing => .summit
    | .descending => .valley
    | other => other
  else leg

theorem neitherAlone (leg : Leg) (a b : Bool) (h : a = false ∨ b = false) :
    arrive leg a b = leg := by rcases h with h | h <;> simp [arrive,h]

theorem oneTurnPerLeg (leg : Leg) (a b : Bool) :
    arrive (arrive leg true true) a b = arrive leg true true := by
  cases leg <;> cases a <;> cases b <;> rfl

def main : IO Unit := do
  for before in [false,true] do
    for driver in [false,true] do
      for inside in [false,true] do
        IO.println (reached before driver inside)
  for leg in [Leg.off, .climbing, .summit, .descending, .valley] do
    for first in [false,true] do
      for second in [false,true] do
        IO.println (match arrive leg first second with
          | .off => "Off"
          | .climbing => "Climbing"
          | .summit => "Summit"
          | .descending => "Descending"
          | .valley => "Valley")
