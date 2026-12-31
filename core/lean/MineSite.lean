import Std

/- Mine Link, a dry separator at a metal-rich near-Earth analogue.
   Plant mass in grams, feed in kg, energy in kJ. No claim about ore purity. -/
namespace MineSite

inductive Body where
  | primary
  | companion (id : Fin 4)
  deriving DecidableEq, Repr

inductive District where
  | apron | shaft | chamber (id : Fin 3) | hoist | vent | claim (id : Fin 4)
  deriving DecidableEq, Repr

def body : District → Body
  | .claim id => .companion id
  | _ => .primary

inductive Port where
  | home | ship | rig | freight
  deriving DecidableEq, Repr

abbrev Seat := Fin 2

inductive Custody where
  | free | lost | hold (pilot : Seat) | received (port : Port) | sorted (port : Port)
  deriving DecidableEq, Repr

def capture (state : Custody) (seat : Seat) (held kg : Nat) : Custody :=
  if state = .free ∧ held + kg ≤ 240 then .hold seat else state

def receive (state : Custody) (pilot : Seat) (port : Port) : Custody :=
  if state = .hold pilot then .received port else state

theorem exclusive (a b : Seat) (held kg other : Nat) (h : held + kg ≤ 240) :
    capture (capture .free a held kg) b other kg = .hold a := by
  simp [capture,h]

theorem fullHold (s : Seat) (held kg : Nat) (h : 240 < held + kg) :
    capture .free s held kg = .free := by
  simp [capture,Nat.not_le.mpr h]

theorem lostStaysLost (s : Seat) (held kg : Nat) :
    capture .lost s held kg = .lost := by simp [capture]

theorem noDoubleReceipt (a b : Seat) (p q : Port) :
    receive (receive (.hold a) a p) b q = .received p := by simp [receive]

theorem wrongSeat (a b : Seat) (p : Port) (h : a ≠ b) :
    receive (.hold a) b p = .hold a := by simp [receive,h]

structure Plant where
  charge : Nat
  heat : Nat
  waiting : Nat
  concentrate : Nat
  residue : Nat
  work : Nat
  deriving Repr, DecidableEq

def mass (s : Plant) := 1000*s.waiting + s.concentrate + s.residue

def second (s : Plant) (lit : Bool) (grade : Nat) : Plant :=
  let q := min 600 (s.charge + if lit then 30 else 0)
  let h := s.heat - 8
  if s.waiting > 0 ∧ q ≥ 144 ∧ h ≤ 108 then
    ⟨q-24,h+12,s.waiting-1,s.concentrate+grade,s.residue+(1000-grade),s.work+24⟩
  else {s with charge := q, heat := h}

theorem conservation (s : Plant) (lit : Bool) (grade : Nat) (g : grade ≤ 1000) :
    mass (second s lit grade) = mass s := by
  cases lit <;> simp [second,mass] <;> split <;> simp <;> omega

theorem safeBus (s : Plant) (lit : Bool) (grade : Nat)
    (reserve : 120 ≤ s.charge) (cool : s.heat ≤ 120) :
    let r := second s lit grade
    120 ≤ r.charge ∧ r.charge ≤ 600 ∧ r.heat ≤ 120 := by
  cases lit <;> simp [second] <;> split <;> simp <;> omega

theorem paidWork (s : Plant) (lit : Bool) (grade : Nat) :
    let r := second s lit grade
    r.work + 24*r.waiting = s.work + 24*s.waiting := by
  cases lit <;> simp [second] <;> split <;> simp <;> omega

theorem reserveStopsFeed (s : Plant) (grade : Nat) (h : s.charge < 144) :
    (second s false grade).waiting = s.waiting := by
  simp [second,show ¬144 ≤ min 600 s.charge by omega]

def twin (s : Plant) (lit : Bool) (grade : Nat) : Plant :=
  second {s with heat := s.heat - 4} lit grade

theorem twinSafe (s : Plant) (lit : Bool) (grade : Nat)
    (reserve : 120 ≤ s.charge) (cool : s.heat ≤ 120) :
    let r := twin s lit grade
    120 ≤ r.charge ∧ r.charge ≤ 600 ∧ r.heat ≤ 120 :=
  safeBus {s with heat := s.heat - 4} lit grade reserve (by simp; omega)

theorem twinConservation (s : Plant) (lit : Bool) (grade : Nat) (g : grade ≤ 1000) :
    mass (twin s lit grade) = mass s :=
  conservation {s with heat := s.heat - 4} lit grade g

def run (s : Plant) (lit : Bool) (grade seconds : Nat) :=
  Nat.repeat (fun p => second p lit grade) seconds s

def start : Plant := ⟨600,0,240,0,0,0⟩
def dark := run start false 600 60
def finished := run dark true 600 400

structure Shuttle where
  remaining : Nat
  loaded : Bool
  delivered : Nat
  deriving Repr, DecidableEq

def accounted (s : Shuttle) := s.remaining + (if s.loaded then 20 else 0) + s.delivered

def sealCassette (s : Shuttle) : Shuttle :=
  if s.loaded || decide (s.remaining < 20) then s else
    { s with remaining := s.remaining - 20, loaded := true }

def unload (s : Shuttle) : Shuttle :=
  if s.loaded then { s with delivered := s.delivered + 20, loaded := false } else s

theorem noDuplicateLoad (s : Shuttle) : sealCassette (sealCassette s) = sealCassette s := by
  unfold sealCassette
  split <;> simp_all

theorem noDuplicateUnload (s : Shuttle) : unload (unload s) = unload s := by
  unfold unload
  split <;> simp_all

theorem sealPreservesMass (s : Shuttle) : accounted (sealCassette s) = accounted s := by
  unfold sealCassette
  split
  · rfl
  · rename_i h
    simp at h
    simp [accounted,h.1]
    omega

theorem unloadPreservesMass (s : Shuttle) : accounted (unload s) = accounted s := by
  unfold unload
  split <;> simp_all [accounted] <;> omega

def campaign := Nat.repeat (fun s => unload (sealCassette s)) 7 (Shuttle.mk 120 false 0)
example : campaign = ⟨0,false,120⟩ := by decide

inductive Run where
  | apron | west | east
  deriving DecidableEq

def reserve (old a b : Option Run) : Option Run :=
  if a ≠ none ∧ b ≠ none ∧ a ≠ b then old
  else match a.orElse (fun _ => b) with
    | none => old
    | some r => if old = some r then none else some r

def routeAt (active : Run) (order : Option Run) (docked loaded : Bool) : Run :=
  if docked && !loaded then order.getD active else active

theorem noSeatPriority (old a b : Option Run) : reserve old a b = reserve old b a := by
  cases a <;> cases b <;> simp [reserve,Option.orElse] <;> grind

theorem preserveDestination (active : Run) (order : Option Run) (d l : Bool)
    (h : d = false ∨ l = true) : routeAt active order d l = active := by
  cases d <;> cases l <;> simp_all [routeAt]

def label : Run → String
  | .apron => "APRON"
  | .west => "WEST"
  | .east => "EAST"

inductive Contact where
  | clear | unknown | confirmedRaider | exercise
  deriving DecidableEq

-- A sealed receiver cannot book the same arriving cassette twice.
def dock (s : Shuttle) (contact : Contact) (repairTicks : Nat) : Shuttle :=
  if contact = .clear ∧ repairTicks = 0 then unload s else s

theorem busyRackKeepsCassette (s : Shuttle) (c : Contact) (t : Nat)
    (busy : c ≠ .clear ∨ t ≠ 0) : dock s c t = s := by
  unfold dock
  split
  · rename_i h
    exact False.elim (busy.elim (fun b => b h.1) (fun b => b h.2))
  · rfl

theorem returningMass (s : Shuttle) (c : Contact) (t : Nat) :
    accounted (dock s c t) = accounted s := by
  unfold dock
  split
  · exact unloadPreservesMass s
  · rfl

theorem oneReceiptAfterAllClear (s : Shuttle) :
    dock (dock s .clear 0) .clear 0 = unload s := by
  simp [dock,noDuplicateUnload]

inductive Response where
  | standby | track | intercept | simulate
  deriving DecidableEq

def response (c : Contact) (clearLane : Bool) : Response :=
  match c with
  | .clear => .standby
  | .exercise => .simulate
  | .confirmedRaider => if clearLane then .intercept else .track
  | .unknown => .track

theorem practiceNeverLive (lane : Bool) :
    response .exercise lane ≠ .intercept := by simp [response]

theorem interceptRequiresBoth (c : Contact) (lane : Bool)
    (h : response c lane = .intercept) : c = .confirmedRaider ∧ lane = true := by
  cases c <;> cases lane <;> simp_all [response]

-- The last tick is interruptible. Resolve pilot fire and occlusion before discharge.
def lockStep (age : Nat) (live lane disrupted : Bool) : Nat × Bool :=
  if live && lane && !disrupted then
    if age + 1 ≥ 360 then (0,true) else (age + 1,false)
  else (0,false)

theorem interruptedLock (age : Nat) (live lane : Bool) :
    lockStep age live lane true = (0,false) := by simp [lockStep]

theorem needsFullSight (age : Nat) (live lane disrupted : Bool)
    (h : (lockStep age live lane disrupted).2 = true) :
    live = true ∧ lane = true ∧ disrupted = false ∧ age + 1 ≥ 360 := by
  cases live <;> cases lane <;> cases disrupted <;> simp_all [lockStep]
  split at h <;> simp_all

inductive Machine where
  | light (i : Fin 8) | hauler (i : Fin 2) | cutter (i : Fin 3)
  | separator | interceptor (i : Fin 4) | battery (i : Fin 2)
  deriving DecidableEq

abbrev Links := Seat → Option Machine

def takeControl (l : Links) (s : Seat) (m : Machine) : Links :=
  if l 0 = some m ∨ l 1 = some m then l
  else fun i => if i = s then some m else l i

def release (l : Links) (s : Seat) : Links :=
  fun i => if i = s then none else l i

theorem noSteal (l : Links) (s : Seat) (m : Machine)
    (busy : l 0 = some m ∨ l 1 = some m) : takeControl l s m = l := by
  simp [takeControl,busy]

theorem linkLoss (l : Links) (s : Seat) : release l s s = none := by
  simp [release]

theorem otherSeatUnaffected (l : Links) (s t : Seat) (m : Machine) (h : s ≠ t) :
    takeControl l s m t = l t := by
  unfold takeControl
  split <;> simp [Ne.symm h]

/-- A shipment changes the lease only with two signatures and an empty
    custody chain. A fully spent survey can be relinquished short of quota. -/
def releaseLease (a b : Bool) (flight hopper product : Nat) (spent : Bool) : Bool :=
  a && b && flight == 0 && hopper == 0 && (decide (product ≥ 96000) || spent)

theorem noAbandonedCargo (a b : Bool) (f h p : Nat) (spent : Bool)
    (ok : releaseLease a b f h p spent = true) :
    a = true ∧ b = true ∧ f + h = 0 := by
  simp [releaseLease] at ok
  obtain ⟨⟨⟨⟨ha,hb⟩,hf⟩,hh⟩,_⟩ := ok
  simp [ha,hb,hf,hh]

def ship (a b : Bool) (f h p shipped : Nat) (spent : Bool) : Nat × Nat :=
  if releaseLease a b f h p spent then (0, shipped+p) else (p, shipped)

theorem productConserved (a b : Bool) (f h p shipped : Nat) (spent : Bool) :
    (ship a b f h p shipped spent).1 + (ship a b f h p shipped spent).2 = p + shipped := by
  unfold ship
  split <;> simp [Nat.add_comm]

theorem receiptOnce (a b : Bool) (f h p shipped : Nat) (spent : Bool) :
    let r := ship a b f h p shipped spent
    ship a b f h r.1 r.2 spent = r := by
  simp only [ship]
  split <;> simp_all
  <;> split <;> simp_all

inductive Departure where
  | releaseControls | parked | flying
  deriving DecidableEq

def input (state : Departure) (command : Bool) : Departure :=
  match state, command with
  | .releaseControls, false => .parked
  | .parked, true => .flying
  | other, _ => other

theorem staleInputCannotLaunch (n : Nat) :
    Nat.repeat (fun s => input s true) n .releaseControls = .releaseControls := by
  induction n with
  | zero => rfl
  | succ n ih => rw [Nat.repeat, ih]; rfl

theorem freshInputLaunches : input (input .releaseControls false) true = .flying := by rfl

def canFly (s : Departure) (c : Bool) : Bool := input s c == .flying

end MineSite

open MineSite

def main : IO Unit := do
  for s in [start, dark, finished] do
    IO.println s!"{s.charge} {s.heat} {s.waiting} {s.concentrate} {s.residue} {s.work}"

  for age in [0,358,359] do
    for live in [false,true] do
      for lane in [false,true] do
        for disrupted in [false,true] do
          let (n,hit) := lockStep age live lane disrupted
          IO.println s!"{n} {hit}"

  let choices : List (Option Run) := [none,some .west,some .east]
  for old in choices do
    for a in choices do
      for b in choices do
        let lane := fun d l => label (routeAt .apron (reserve old a b) d l)
        IO.println s!"{lane false false} {lane true true} {lane true false}"


  for a in [false,true] do
    for b in [false,true] do
      for f in [0,20] do
        for h in [0,1] do
          for p in [95999,96000] do
            for spent in [false,true] do
              IO.println s!"{releaseLease a b f h p spent}"

  for lit in [false,true] do
    let p := Nat.repeat (fun s => twin s lit 600) 60 start
    IO.println s!"{p.charge} {p.heat} {p.waiting} {p.concentrate} {p.residue} {p.work}"

  for s in [Departure.releaseControls, .parked, .flying] do
    for c in [false,true] do
      IO.println s!"{canFly s c}"
