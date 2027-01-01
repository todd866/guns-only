-- Controller policy for a TV frame. Only a placeholder may be discarded.
def route (shared exploring menu paired untouched active : Bool) : Bool × Bool :=
  (shared || exploring || menu || paired, !paired && untouched && active)

-- Explorer seats persist through the planner and games away from the base.
def capacity (exploring : Bool) : Nat := if exploring then 2 else 4
theorem no_hidden_explorer (i : Nat) (h : i < capacity true) : i = 0 ∨ i = 1 := by
  simp [capacity] at h
  omega

theorem paired_stable (s e m u a : Bool) : route s e m true u a = (true, false) := by
  simp [route]

theorem first_input (s e m : Bool) : (route s e m false true true).2 = true := by
  simp [route]

theorem keep_owner (s e m p a : Bool) : (route s e m p false a).2 = false := by
  simp [route]

-- Pause has one command source. Consume every reader's edge even if it loses.
def winner (a b : Bool) : Nat := if a then 1 else if b then 2 else 0
theorem simultaneous : winner true true = 1 := rfl
theorem either_can_play (a b : Bool) : (winner a b = 0) ↔ (a = false ∧ b = false) := by
  cases a <;> cases b <;> decide

def routing : IO Unit := do
  let bs := [false, true]
  for s in bs do
    for e in bs do
      for m in bs do
        for p in bs do
          for u in bs do
            for a in bs do
              let (protect, clear) := route s e m p u a
              IO.println s!"{protect} {clear} {capacity e} {winner u a}"

namespace Pause
-- The pause page, in anything that is played: never more than five lines, each with its picture, RESUME first and
-- SETTINGS last, with the main menu before it: the way to something else is in the same place whatever is played. `drive`
-- puts the player on the road in the car that was last driven, where it was left. The rest of
-- what stood there is in settings, in the part for what is being played.
inductive Kind where
  | wheels | fight | other
  deriving DecidableEq, Repr

inductive Row where
  | resume | again | car | map | drive | newFight | home | settings
  deriving DecidableEq, Repr
open Row

def rows : Kind → List Row
  | Kind.wheels => [resume, car, map, home, settings]
  | Kind.fight => [resume, newFight, drive, home, settings]
  | Kind.other => [resume, again, drive, home, settings]

theorem five_lines (k : Kind) :
  (rows k).length = 5 ∧ (rows k).head? = some resume ∧ (rows k).getLast? = some settings ∧ (rows k)[3]? = some home := by
  cases k <;> decide

-- The old page at the wheel, by the old rules, to show that nothing on it is lost: `before` is what stood there.
inductive Old where
  | resume | restart | car | map | rally | weather | radio | settings | home
  | swap | solo
  deriving DecidableEq, Repr

def before (game two : Bool) : List Old :=
  if two then
    [Old.resume, Old.car, Old.restart, Old.radio, Old.settings, Old.swap, Old.solo, Old.home]
  else
    [Old.resume, Old.car, Old.map, if game then Old.restart else Old.rally, Old.weather, Old.radio, Old.settings, Old.home]

/-- Still on the page. --/
def onPage : Old → Bool
  | Old.resume | Old.car | Old.map | Old.home | Old.settings => true
  | _ => false

/-- In settings, in the part for this game. --/
def inSettings : Old → Bool
  | Old.restart | Old.rally | Old.weather | Old.radio | Old.swap | Old.solo => true
  | _ => false

theorem nothing_lost (_g _p : Bool) (r : Old) (h : r ∈ before _g _p) : onPage r ∨ inSettings r := by
  cases _g <;> cases _p <;> simp [before] at h <;> rcases h with h | h | h | h | h | h | h | h <;>
    simp [h, onPage, inSettings]

-- The seats and leaving, two lines before, are one line in settings.
def players (before : List Old) : Bool := before.any (· ∈ [Old.swap, Old.solo])

theorem players_once (g p : Bool) : players (before g p) = p := by
  cases g <;> cases p <;> simp [before, players]

def cursor (last current : Nat) (up down : Bool) : Nat :=
  min last ((if up then current - 1 else current) + (if down then 1 else 0))

theorem bounded (last current : Nat) (u d : Bool) : cursor last current u d ≤ last :=
  Nat.min_le_left _ _

def label : Row → String
  | resume => "Resume"
  | again => "Start again"
  | car => "Car"
  | map => "Map"
  | home => "Main menu"
  | drive => "Drive"
  | newFight => "New fight"
  | settings => "Settings"

def fixtures : IO Unit := do
  -- At the wheel, in a fight and anywhere else. In a game or not, with one player or with two, the page is the same.
  for k in [Kind.wheels, Kind.fight, Kind.other] do
    let lines := rows k
    IO.println (String.intercalate " " (lines.map label))
    for i in [:lines.length] do
      IO.println s!"{cursor (lines.length - 1) i true false} {cursor (lines.length - 1) i false true}"
    -- On the line of the car a turn is taken, and says which way, and the light stays where it is.
    if let some n := lines.idxOf? car then
      IO.println s!"1 0 {n}"
      IO.println s!"1 2 {n}"
end Pause

namespace Seats

/-- What the one line about two players does: change seats, or one of them leaves. --/
inductive Act where
  | swap | solo
  deriving DecidableEq, Repr

-- A paired session can use either physical controller as P1. Identity stays
-- attached to the player through settings, the front door and a restart.
-- Losing a device does not remove its reservation. Replacing a device with
-- a new ID is handled by Couch::stranger, outside this model.
structure Seats where
  first : Nat
  second : Option Nat
  deriving DecidableEq, Repr

def distinct (s : Seats) : Prop := s.second ≠ some s.first

def choose (s : Seats) (row : Act) (bySecond : Bool) : Seats :=
  match row, s.second with
  | Act.swap, some b => ⟨b, some s.first⟩
  | Act.solo, some b => ⟨if bySecond then b else s.first, none⟩
  | _, _ => s

theorem swap_twice (s : Seats) (a b : Bool) : choose (choose s Act.swap a) Act.swap b = s := by
  rcases s with ⟨x, _ | y⟩ <;> rfl

theorem solo_keeps_actor (x y : Nat) (b : Bool) :
    choose ⟨x, some y⟩ Act.solo b = ⟨if b then y else x, none⟩ := rfl

theorem unique_step (s : Seats) (r : Act) (b : Bool) (h : distinct s) :
    distinct (choose s r b) := by
  rcases s with ⟨x, _ | y⟩ <;> cases r <;> simp_all [distinct, choose, ne_comm]

def follow (s : Seats) : List (Act × Bool) → Seats
  | [] => s
  | (r, b) :: more => follow (choose s r b) more

theorem unique_after_any_path (s : Seats) (steps : List (Act × Bool)) (h : distinct s) :
    distinct (follow s steps) := by
  induction steps generalizing s with
  | nil => exact h
  | cons pair rest ih =>
    rcases pair with ⟨r,b⟩
    exact ih _ (unique_step s r b h)

end Seats

-- The map can close during a frame. The partner's press still belongs to that frame.
def planner (wasOpen stillOpen owner partner : Bool) : Bool × Bool :=
  (stillOpen && !owner && partner, partner && !wasOpen && !stillOpen)

theorem dismiss_on_loss (wasOpen : Bool) : planner wasOpen true false true = (true, false) := by
  cases wasOpen <;> rfl

theorem no_press_through_map (before after owner partner : Bool)
    (h : before || after) : (planner before after owner partner).2 = false := by
  cases before <;> cases after <;> cases partner <;> simp_all [planner]

def raceStep (started moving occupied : Bool) : Bool × Bool :=
  (started || moving, (started || moving) && occupied)

theorem parked_cannot_score (s m : Bool) : (raceStep s m false).2 = false := by
  cases s <;> cases m <;> rfl

theorem same_clock (s m a b : Bool) : (raceStep s m a).1 = (raceStep s m b).1 := rfl

theorem no_pause_by_parking (m : Bool) : raceStep true m false = (true, false) := rfl

-- One highlight for both drivers. A simultaneous choice commits only once.
def mapDriver (first second : Bool) : Nat :=
  if first then 0 else if second then 1 else 2

theorem partner_can_choose : mapDriver false true = 1 := rfl
theorem one_choice : mapDriver true true = 0 := rfl

def plannerFixtures : IO Unit := do
  let bs := [false, true]
  for a in bs do
    for b in bs do
      for c in bs do
        for d in bs do
          let (dismiss, play) := planner a b c d
          IO.println s!"{dismiss} {play}"

  for a in bs do
    for b in bs do
      IO.println s!"{mapDriver a b}"
  for s in bs do
    for m in bs do
      for o in bs do
        let (advance, score) := raceStep s m o
        IO.println s!"{advance} {score}"

def uniqueReturn (missing arriving : Nat) : Bool :=
  missing == 1 && arriving == 1

theorem ambiguous_waits (missing arriving : Nat) (h : missing ≠ 1 ∨ arriving ≠ 1) :
    uniqueReturn missing arriving = false := by
  rcases h with h | h <;> simp [uniqueReturn, h]

-- A fresh match has priority over a spare unless players are choosing sides.
def reserveReturn (choosing : Bool) (model missing arriving : Nat) : Bool :=
  !choosing && model != 0 && uniqueReturn missing arriving

theorem reserveUnique (model : Nat) (h : model ≠ 0) :
    reserveReturn false model 1 1 = true := by simp [reserveReturn, uniqueReturn, h]

theorem noReservationDuringChoice (model missing arriving : Nat) :
    reserveReturn true model missing arriving = false := by simp [reserveReturn]

theorem unknownModelWaits (missing arriving : Nat) :
    reserveReturn false 0 missing arriving = false := by simp [reserveReturn]

-- A double loss starts a choice. One claim leaves the other side unchanged.
def choicePending (start pending paired missing : Bool) : Bool :=
  paired && missing && (start || pending)

theorem keepRemainingChoice (start : Bool) : choicePending start true true true = true := by
  cases start <;> rfl

theorem clearAfterRecovery (start pending paired : Bool) :
    choicePending start pending paired false = false := by simp [choicePending]

-- A and X identify the left and right seats during this choice.
def sideChoice (a x : Bool) : Nat :=
  if a == x then 0 else if a then 1 else 2

theorem noChord (b : Bool) : sideChoice b b = 0 := by cases b <;> rfl

theorem oppositeSides (a x : Bool) (h : a ≠ x) :
    sideChoice a x ≠ sideChoice x a := by
  cases a <;> cases x <;> simp_all [sideChoice]

def main (args : List String) : IO Unit :=
  if args == ["planner"] then plannerFixtures
  else if args == ["drive"] then Pause.fixtures else do
    routing
    for missing in [:4] do
      for arriving in [:4] do
        for choosing in [false, true] do
          for model in [1, 0] do
            IO.println (reserveReturn choosing model missing arriving)
    for a in [false, true] do
      for x in [false, true] do
        IO.println (sideChoice a x)
    let flags := [false, true]
    for start in flags do
      for pending in flags do
        for paired in flags do
          for missing in flags do
            IO.println (choicePending start pending paired missing)
