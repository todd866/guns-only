-- A rematch needs two current votes. An absent controller clears both.
def vote (paired ready pressed : Bool) : Bool := paired && (ready != pressed)

def restart (paired a b x y : Bool) : Bool :=
  vote paired a x && vote paired b y

theorem neither_alone (a b x y : Bool) : restart false a b x y = false := rfl

theorem symmetric (p a b x y : Bool) : restart p a b x y = restart p b a y x := by
  unfold restart
  rw [Bool.and_comm]

theorem guest_must_agree (a x : Bool) : restart true a false x false = false := by
  cases a <;> cases x <;> rfl

-- Zero encodes no move. The starting grid is checkpoint one in the wire format.
def checkpoint (running : Bool) (next : Nat) (pressed : Bool) : Nat :=
  if running && pressed then next else 0

theorem finished_stays_put (r p : Bool) : checkpoint r 0 p = 0 := by
  unfold checkpoint
  simp

theorem countdown_holds (n : Nat) (p : Bool) : checkpoint false n p = 0 := rfl

theorem no_skip (n : Nat) : checkpoint true n true = n := rfl

def waitForRelease (waiting connected held : Bool) : Bool :=
  !connected || (waiting && held)

theorem lost_brakes (w h : Bool) : waitForRelease w false h = true := rfl
theorem held_replacement_brakes : waitForRelease true true true = true := rfl
theorem neutral_rejoins (w : Bool) : waitForRelease w true false = false := by
  cases w <;> rfl

-- Each kart crosses a gate once. The grid starts both clocks on the same tick.
def teamStar (a b : Nat) (bothDriving : Bool) : Bool :=
  bothDriving && decide (a ≤ b + 120 ∧ b ≤ a + 120)

theorem eitherDriverCanLead (a b : Nat) (both : Bool) :
    teamStar a b both = teamStar b a both := by
  simp [teamStar, and_comm]

theorem oneSecondCounts (a : Nat) : teamStar a (a + 120) true = true := by
  simp [teamStar]
  omega

theorem tooLate (a b : Nat) (late : a + 120 < b) : teamStar a b true = false := by
  simp [teamStar, Nat.not_le.mpr late]

theorem noEmptyKart (a b : Nat) : teamStar a b false = false := rfl

def main : IO Unit := do
  for p in [false,true] do
    for a in [false,true] do
      for b in [false,true] do
        for x in [false,true] do
          for y in [false,true] do
            IO.println s!"{vote p a x} {vote p b y} {restart p a b x y}"
  for running in [false,true] do
    for next in [0,1,2,3] do
      for pressed in [false,true] do
        IO.println (checkpoint running next pressed)
  for waiting in [false,true] do
    for connected in [false,true] do
      for held in [false,true] do
        IO.println (waitForRelease waiting connected held)
  for both in [false,true] do
    for a in [0,500] do
      for gap in [0,119,120,121,900] do
        IO.println s!"{teamStar a (a+gap) both} {teamStar (a+gap) a both}"
