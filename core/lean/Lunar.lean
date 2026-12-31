-- Each rover has one sealed core tube. Stowing a core and boarding
-- require separate actions. Only occupied seats vote on departure.
def launch (full paired first second : Bool) : Bool :=
  full && first && (!paired || second)

theorem waitForBoth (full a b : Bool) :
    launch full true a b = true ↔ full = true ∧ a = true ∧ b = true := by
  cases full <;> cases a <;> cases b <;> decide

theorem soloCanLeave (b : Bool) : launch true false true b = true := rfl

theorem noEmptyReturn (paired a b : Bool) : launch false paired a b = false := rfl

-- A single tap can give one impulse. A held button cannot bounce the
-- rover again, and tyre controls stay off until the next contact.
def hop (down held airborne working charged : Bool) : Bool :=
  down && !held && !airborne && !working && charged

theorem noMidairBoost (down held working charged : Bool) :
    hop down held true working charged = false := by simp [hop]

theorem noRepeat (airborne working charged : Bool) :
    hop true true airborne working charged = false := by simp [hop]

theorem emptyTank (down held airborne working : Bool) :
    hop down held airborne working false = false := by simp [hop]

-- A temporary loss is distinct from leaving the trip. Keep the seat but
-- require that driver to board again, including on a replacement controller.
def retainBoarding (boarded connected : Bool) : Bool := boarded && connected

theorem reconnectDoesNotBoard (boarded : Bool) :
    retainBoarding (retainBoarding boarded false) true = false := by
  simp [retainBoarding]

theorem absentSeatPreventsDeparture (full a b : Bool) :
    launch full true (retainBoarding a false) b = false ∧
    launch full true a (retainBoarding b false) = false := by
  simp [retainBoarding, launch]

inductive Release where
  | free | work | controls

def accepts (gate : Release) (work moving : Bool) : Bool :=
  match gate with
  | .free => true
  | .work => !work
  | .controls => !work && !moving

theorem driveAfterWork : accepts .work false true = true := rfl
theorem noHeldWork (moving : Bool) : accepts .work true moving = false := rfl
theorem quietHandoff (work moving : Bool) :
    accepts .controls work moving = true ↔ work = false ∧ moving = false := by
  cases work <;> cases moving <;> decide

-- Geometry supplies the projected clearances. Prefer the ordinary bays
-- when safe, otherwise use the more distant of the two outer stops.
def arrivalSlot (home left forwardSafer : Bool) : Nat :=
  if home then 0 else if left then 1 else if forwardSafer then 2 else 3

theorem occupiedBays (forwardSafer : Bool) :
    arrivalSlot false false forwardSafer ≥ 2 ∧ arrivalSlot false false forwardSafer < 4 := by
  cases forwardSafer <;> decide

theorem normalArrival (left forwardSafer : Bool) : arrivalSlot true left forwardSafer = 0 := rfl

def main : IO Unit := do
  for full in [false,true] do
    for paired in [false,true] do
      for first in [false,true] do
        for second in [false,true] do
          IO.println (launch full paired first second)
  for down in [false,true] do
    for held in [false,true] do
      for airborne in [false,true] do
        for working in [false,true] do
          for charged in [false,true] do
            IO.println (hop down held airborne working charged)
  for boarded in [false,true] do
    for connected in [false,true] do
      IO.println (retainBoarding boarded connected)
  for gate in [Release.free, .work, .controls] do
    for work in [false,true] do
      for moving in [false,true] do
        IO.println (accepts gate work moving)
  for home in [false,true] do
    for left in [false,true] do
      for forwardSafer in [false,true] do
        IO.println (arrivalSlot home left forwardSafer)
