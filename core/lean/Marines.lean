-- A reserved couch seat can survive a controller disconnect. The operator
-- is whoever can act on this frame, without moving the driver to another seat.
def gunner (pair connected : Bool) : Nat := if pair && connected then 1 else 0

theorem takeover (pair : Bool) : gunner pair false = 0 := by cases pair <;> rfl
theorem two_hands : gunner true true = 1 := rfl

-- A driver needs the centre click to set speed, even when taking over the turret.
def remoteFire (separate click up : Bool) : Bool := if separate then click else up

theorem speed_cannot_fire : remoteFire false true false = false := rfl
theorem gunner_click (up : Bool) : remoteFire true true up = true := rfl

def secure (wave : Nat) (alive clear arrived : Bool) : Nat :=
  if wave < 3 && alive && clear && arrived then wave+1 else wave

theorem no_skip (wave : Nat) (a b c : Bool) :
    wave ≤ secure wave a b c ∧ secure wave a b c ≤ wave+1 := by
  unfold secure
  split <;> omega

theorem complete_stays (a b c : Bool) : secure 3 a b c = 3 := rfl
theorem wreck_stays (wave : Nat) (b c : Bool) : secure wave false b c = wave := by simp [secure]

def main : IO Unit := do
  for pair in [false,true] do
    for online in [false,true] do
      IO.println (gunner pair online)
  for separate in [false,true] do
    for click in [false,true] do
      for up in [false,true] do
        IO.println (remoteFire separate click up)
  for wave in [0,1,2,3] do
    for a in [false,true] do
      for b in [false,true] do
        for c in [false,true] do
          IO.println (secure wave a b c)
