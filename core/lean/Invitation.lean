-- A guest can always explicitly pass. Accept only on foot or with driving suspended.
-- The host can withdraw at any time.
inductive Reply where
  | wait | pass | join
  deriving DecidableEq

def reply (eligible withdraw decline accept : Bool) : Reply :=
  if withdraw || decline then .pass else if eligible && accept then .join else .wait

theorem pedals_are_free (accept : Bool) :
    reply false false false accept = .wait := rfl

theorem pass_while_driving (accept : Bool) :
    reply false false true accept = .pass := rfl

theorem join_requires_consent (f w d a : Bool) :
    reply f w d a = .join ↔ f = true ∧ w = false ∧ d = false ∧ a = true := by
  cases f <;> cases w <;> cases d <;> cases a <;> decide

-- Only explicit asks from open lists count. A boarding press is not an ask.
def agreed (first second same : Bool) : Bool := first && second && same

theorem agreement_requires_both_choices (a b same : Bool) :
    agreed a b same = true ↔ a = true ∧ b = true ∧ same = true := by
  cases a <;> cases b <;> cases same <;> decide

-- Zero means no single sender. One and two name the only sender.
def sender (first second : Bool) : Nat :=
  if first == second then 0 else if first then 1 else 2

theorem no_seat_priority (both : Bool) : sender both both = 0 := by
  cases both <;> rfl

theorem only_one_asks (a b : Bool) :
    sender a b ≠ 0 ↔ a ≠ b := by
  cases a <;> cases b <;> decide

-- The second hand acts on the offer it saw before the first hand boarded.
def canBoard (pressed offered unchanged : Bool) : Bool :=
  pressed && offered && unchanged

theorem no_substitution (p o : Bool) : canBoard p o false = false := by
  cases p <;> cases o <;> rfl

theorem independent_cars : canBoard true true true = true := rfl

-- Only a driver already confirming the offered selection can join with A.
def parkedConfirm (matching car stopped pressed : Bool) : Bool :=
  matching && car && stopped && pressed

theorem confirm_requires_parked_choice (m c s p : Bool) :
    parkedConfirm m c s p = true ↔ m = true ∧ c = true ∧ s = true ∧ p = true := by
  cases m <;> cases c <;> cases s <;> cases p <;> decide

-- Outside the list, Down joins and A stays available to get out.
def parkedPress (pad stopped car down : Bool) : Bool :=
  pad && stopped && car && down

theorem moving_driver_keeps_control (pad car down : Bool) :
    parkedPress pad false car down = false := by cases pad <;> rfl

theorem parked_needs_down (p s c d : Bool) :
    parkedPress p s c d = true ↔ p = true ∧ s = true ∧ c = true ∧ d = true := by
  cases p <;> cases s <;> cases c <;> cases d <;> decide

-- On a stopped car, a fresh remote Left wins over a simultaneous Down.
theorem remote_pass_wins (down : Bool) :
    reply true false (parkedPress true true true true) down = .pass := rfl

theorem steering_does_not_decline (fresh : Bool) :
    reply false false (parkedPress true false true fresh) false = .wait := rfl

theorem held_ring_at_stop_does_not_decline :
    reply true false (parkedPress true true true false) false = .wait := rfl

-- A Down press on either edge of an invitation must not also recover a car.
def reserveRemoteDown (car before after : Bool) : Bool :=
  car && (before || after)

theorem remote_recovery_outside_offer (car : Bool) :
    reserveRemoteDown car false false = false := by cases car <;> rfl

theorem remote_offer_edges (b : Bool) :
    reserveRemoteDown true true b && reserveRemoteDown true b true := by cases b <;> decide

def showPartner (first second free browsing offer : Bool) :=
  first && second && free && !browsing && !offer

theorem partnerSymmetry (a b f m o : Bool) :
    showPartner a b f m o = showPartner b a f m o := by
  cases a <;> cases b <;> rfl

theorem menuHasPriority (a b f o : Bool) : showPartner a b f true o = false := by
  simp [showPartner]

-- On the frame the partner disappears, keep the old button meaning.
def menuOwnsAction (browsing offered sender walking : Bool) : Bool :=
  browsing || (offered && (sender || walking))

theorem askCannotBoard (o s w : Bool) : menuOwnsAction true o s w = true := rfl

theorem joinCannotBoard (s : Bool) : menuOwnsAction false true s true = true := by
  cases s <;> rfl

theorem invitedDriverCanExit : menuOwnsAction false true false false = false := rfl

-- Either player's list or a pending offer owns both ends of the frame.
def allowTripShortcuts (before after : Bool) : Bool := !before && !after

-- The caller has already excluded pilots, boats and moving browsers.
-- A fresh Y can highlight the pass, never confirm the trip.
def selectPass (base walking browsing padY : Bool) : Bool :=
  base && (walking || browsing) && padY

theorem drivingKeepsVehicleChoice (base padY : Bool) :
    selectPass base false false padY = false := by cases base <;> rfl

theorem noNestedPass (walking browsing padY : Bool) :
    selectPass false walking browsing padY = false := rfl

theorem routesAndFlightNeedClearFrame (before after : Bool) :
    allowTripShortcuts before after = true ↔ before = false ∧ after = false := by
  cases before <;> cases after <;> decide

-- A walker travels alone. A car may only meet another parked driver.
def canMeet (walking otherWalking stopped otherStopped : Bool) : Bool :=
  if walking then otherWalking || otherStopped else !otherWalking && stopped && otherStopped

theorem neverBringCarToWalker (stopped otherStopped : Bool) :
    canMeet false true stopped otherStopped = false := rfl

theorem neverJoinMovingCar (walking stopped : Bool) :
    canMeet walking false stopped false = false := by cases walking <;> cases stopped <;> decide

theorem walkersLeaveCars (s t : Bool) : canMeet true true s t = true := rfl

def catchUp (free eligible apart browsing : Bool) : Bool :=
  free && eligible && apart && browsing

theorem noRaceSkip (parked apart browsing : Bool) :
    catchUp false parked apart browsing = false := rfl

-- Finishing a braking press never shifts gear underneath the guest.
def keepBraking (latched invited moving held : Bool) : Bool :=
  held && (latched || invited && moving)

theorem brakeThroughWithdrawal (invited moving : Bool) :
    keepBraking true invited moving true = true := rfl

theorem releaseClearsBrake (latched invited moving : Bool) :
    keepBraking latched invited moving false = false := rfl

theorem freshPressAtRest (invited held : Bool) :
    keepBraking false invited false held = false := by cases invited <;> cases held <;> rfl

-- Walking leaves the buggy in place. On an unfinished trip only the
-- trailing driver can relocate, while both routes still exist.
def passMeet (walking finished bothActive behind : Bool) : Bool :=
  walking || finished || (bothActive && behind)

theorem noLeapfrog (active : Bool) : passMeet false false active false = false := by
  cases active <;> rfl

theorem noFinishSkip (behind : Bool) : passMeet false false false behind = false := rfl

-- At a ski stop the same condition drives the action and its prompt.
def skiInvite (paired menu free atStop : Bool) : Bool :=
  paired && !menu && free && atStop

theorem ski_invite_requires_free_pair (p m f s : Bool) :
    skiInvite p m f s = true ↔ p = true ∧ m = false ∧ f = true ∧ s = true := by
  cases p <;> cases m <;> cases f <;> cases s <;> decide

def main : IO Unit := do
  for f in [false, true] do
    for w in [false, true] do
      for d in [false, true] do
        for a in [false, true] do
          IO.println (match reply f w d a with | .wait => "Wait" | .pass => "Pass" | .join => "Join")
  for first in [false, true] do
    for second in [false, true] do
      IO.println (sender first second)
  for first in [false,true] do
    for second in [false,true] do
      for same in [false,true] do
        IO.println (agreed first second same)
  for matching in [false,true] do
    for car in [false,true] do
      for stopped in [false,true] do
        for pressed in [false,true] do
          IO.println (parkedConfirm matching car stopped pressed)
  for pressed in [false,true] do
    for offered in [false,true] do
      for unchanged in [false,true] do
        IO.println (canBoard pressed offered unchanged)
  for pad in [false,true] do
    for stopped in [false,true] do
      for car in [false,true] do
        for down in [false,true] do
          IO.println (parkedPress pad stopped car down)
  for car in [false,true] do
    for before in [false,true] do
      for after in [false,true] do
        IO.println (reserveRemoteDown car before after)
  for first in [false,true] do
    for second in [false,true] do
      for free in [false,true] do
        for browsing in [false,true] do
          for offer in [false,true] do
            IO.println (showPartner first second free browsing offer)
  for browsing in [false,true] do
    for offered in [false,true] do
      for host in [false,true] do
        for walking in [false,true] do
          IO.println (menuOwnsAction browsing offered host walking)
  for before in [false,true] do
    for after in [false,true] do
      IO.println (allowTripShortcuts before after)
  for base in [false,true] do
    for walking in [false,true] do
      for browsing in [false,true] do
        for padY in [false,true] do
          IO.println (selectPass base walking browsing padY)
  for free in [false,true] do
    for parked in [false,true] do
      for apart in [false,true] do
        for browsing in [false,true] do
          IO.println (catchUp free parked apart browsing)
  for walking in [false,true] do
    for otherWalking in [false,true] do
      for stopped in [false,true] do
        for otherStopped in [false,true] do
          IO.println (canMeet walking otherWalking stopped otherStopped)
  for latched in [false,true] do
    for invited in [false,true] do
      for moving in [false,true] do
        for held in [false,true] do
          IO.println (keepBraking latched invited moving held)
  for walking in [false,true] do
    for finished in [false,true] do
      for active in [false,true] do
        for behind in [false,true] do
          IO.println (passMeet walking finished active behind)
  for paired in [false,true] do
    for menu in [false,true] do
      for free in [false,true] do
        for atStop in [false,true] do
          IO.println (skiInvite paired menu free atStop)
