-- Core Lean 4 specification and proof of the put-back rule in
-- core/crates/guns-app/src/course/run.rs.
-- Proves: (1) being put back never loses a gate; (2) from any state,
-- there is a finite sequence of gate passes that finishes the course.
-- Does not model floating-point rounding or vehicle handling.

structure Run where
  gates : Nat
  next : Nat
  ticks : Nat
  kept : Nat
  place : Nat
  deriving Repr, DecidableEq

def Run.new (gates : Nat) : Run :=
  { gates := gates, next := 0, ticks := 0, kept := 0, place := 0 }

def Run.isOver (r : Run) : Bool :=
  r.next >= r.gates

def Run.pass (r : Run) : Run :=
  let p := r.place + 100
  if r.next >= r.gates then
    { r with place := p }
  else
    { r with next := r.next + 1, kept := p, place := p }

def Run.putBack (r : Run) : Run :=
  { r with place := r.kept }

def Run.tick (r : Run) : Run :=
  let p := r.place + 1
  if r.next >= r.gates then
    { r with place := p }
  else
    { r with ticks := r.ticks + 1, place := p }

def Run.step (r : Run) : Char -> Run
  | '+' => r.pass
  | '!' => r.putBack
  | _   => r.tick

theorem putBack_keeps_gate (r : Run) : (r.putBack).next = r.next := rfl

theorem step_monotone (r : Run) (c : Char) : r.next <= (r.step c).next := by
  unfold Run.step
  split
  · unfold Run.pass
    dsimp
    split <;> dsimp <;> omega
  · unfold Run.putBack
    dsimp
    omega
  · unfold Run.tick
    dsimp
    split <;> dsimp <;> omega

def passN : Nat -> Run -> Run
  | 0, r => r
  | n + 1, r => passN n r.pass

theorem passN_gates (n : Nat) (r : Run) : (passN n r).gates = r.gates := by
  induction n generalizing r with
  | zero => rfl
  | succ k ih =>
    have hg : r.pass.gates = r.gates := by unfold Run.pass; split <;> rfl
    rw [passN, ih, hg]

theorem passN_next (n : Nat) (r : Run) (h : r.next + n <= r.gates) :
    (passN n r).next = r.next + n := by
  induction n generalizing r with
  | zero => simp [passN]
  | succ k ih =>
    have hlt : ¬ (r.next >= r.gates) := by omega
    have hstep : r.pass.next = r.next + 1 := by simp [Run.pass, hlt]
    have hgates : r.pass.gates = r.gates := by simp [Run.pass, hlt]
    have hnext : r.pass.next + k <= r.pass.gates := by omega
    calc
      (passN (k + 1) r).next = (passN k r.pass).next := rfl
      _ = r.pass.next + k := ih r.pass hnext
      _ = r.next + (k + 1) := by omega

theorem always_reachable (r : Run) :
    (passN (r.gates - r.next) r).isOver = true := by
  by_cases h : r.next >= r.gates
  · have hz : r.gates - r.next = 0 := by omega
    rw [hz]
    simp [passN, Run.isOver, h]
  · have hle : r.next + (r.gates - r.next) <= r.gates := by omega
    have heq := passN_next (r.gates - r.next) r hle
    have hga := passN_gates (r.gates - r.next) r
    simp [Run.isOver]
    omega

def trace (gates : Nat) (moves : String) : String :=
  let rec go (r : Run) : List Char -> List String
    | [] => []
    | c :: cs =>
      let r' := r.step c
      s!"{r'.next}@{r'.place}" :: go r' cs
  let out := go (Run.new gates) moves.toList
  s!"{gates} {moves} => " ++ String.intercalate " " out

#eval trace 3 "..!+.!++"
#eval trace 2 "!..+..!.+!"
#eval trace 4 "+..+!..!+.+"
#eval trace 1 "..!+..!+"
#eval trace 3 "+!+!+!"
