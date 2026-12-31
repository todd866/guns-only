-- Ray length from suspension mount to a supporting plane. In the exact
-- model distances are mm and direction cosines are in thousandths.
-- Keep the result multiplied by axis alignment until the last division.
def project (probe gap vertical alignment : Int) :=
  probe * alignment + gap * vertical

-- If the sampled point lies on the same plane, shifting the probe
-- along the suspension cannot alter the resulting spring length.
theorem samePlane (a b ga gb ny alignment : Int)
    (h : (ga - gb) * ny = (b - a) * alignment) :
    project a ga ny alignment = project b gb ny alignment := by
  unfold project
  grind

-- Only the difference between reach and compression is used to sample.
theorem withinTravel (radius reach press : Int) (hr : 0 ≤ reach) :
    let d := radius + reach - max 0 (min reach press)
    radius ≤ d ∧ d ≤ radius + reach := by
  omega

-- Angular rate of one gravel ripple in radians per second. The
-- compliant tyre transmits less of a very fast vertical input.
-- Keep numerator and denominator separate until the Rust division.
def response (w : Int) := 484 * w
def divisor (w : Int) := 484 + w*w

private theorem squared (x : Int) : 0 ≤ x*x := by
  by_cases h : 0 ≤ x
  · exact Int.mul_nonneg h h
  · have hn : 0 ≤ -x := by omega
    have := Int.mul_nonneg hn hn
    grind

theorem boundedRipple (w : Int) :
    0 < divisor w ∧ -11 * divisor w ≤ response w ∧ response w ≤ 11 * divisor w := by
  have := squared w
  have hp := squared (w + 22)
  have hm := squared (w - 22)
  unfold divisor response
  grind

theorem reverseRipple (w : Int) :
    response (-w) = -response w ∧ divisor (-w) = divisor w := by
  unfold divisor response
  grind

-- Clearance in millimetres. A tyre can need recovery independently
-- of whether the driver has pitch control over the whole chassis.
def lifted (gap : Int) : Bool := decide (25 < gap)

theorem pitchRequiresEveryCorner (a b c d : Int) :
    lifted (min (min a b) (min c d)) = (lifted a && lifted b && lifted c && lifted d) := by
  apply Bool.eq_iff_iff.mpr
  simp only [lifted, Bool.and_eq_true, decide_eq_true_eq]
  omega

-- Each corner remembers its largest gap in millimetres. On contact,
-- the valve recovers 4 mm per 240 Hz substep regardless of wheel load.
def landingGap (previous gap : Int) :=
  if 0 ≤ gap then min 280 (max previous gap) else max 0 (previous - 4)

theorem landingBounded (previous gap : Int) (h : 0 ≤ previous ∧ previous ≤ 280) :
    0 ≤ landingGap previous gap ∧ landingGap previous gap ≤ 280 := by
  unfold landingGap
  split <;> omega

theorem noFalseLanding (previous gap : Int) (h : 0 ≤ previous ∧ previous ≤ 25)
    (ripple : gap ≤ 25) : landingGap previous gap ≤ 25 := by
  unfold landingGap
  split <;> omega

def recoverGap (previous : Int) : Nat → Int
  | 0 => previous
  | n+1 => landingGap (recoverGap previous n) (-1)

theorem bleedsOff (previous : Int) (hp : 0 ≤ previous) (n : Nat) :
    recoverGap previous n = max 0 (previous - 4 * (n : Int)) := by
  induction n with
  | zero => simp [recoverGap] <;> omega
  | succ n ih =>
    simp [recoverGap, ih, landingGap]
    omega

theorem fullyOpen (previous : Int) (h : 0 ≤ previous ∧ previous ≤ 280) :
    recoverGap previous 70 = 0 := by
  rw [bleedsOff previous h.1]
  omega

-- The tyre may gain only the unused drive impulse and lose only
-- what it has given the road. All speeds share a fixed scale.
def drivenSpin (wanted excess gain loss : Int) :=
  max (min wanted (excess + gain)) (excess - loss)

theorem boundedSpin (wanted excess gain loss : Int)
    (hw : 0 ≤ wanted) (he : 0 ≤ excess) (hg : 0 ≤ gain) (hl : 0 ≤ loss) :
    0 ≤ drivenSpin wanted excess gain loss ∧
    drivenSpin wanted excess gain loss ≤ excess + gain ∧
    excess - loss ≤ drivenSpin wanted excess gain loss ∧
    min wanted excess ≤ drivenSpin wanted excess gain loss ∧
    drivenSpin wanted excess gain loss ≤ max wanted excess := by
  unfold drivenSpin
  omega

-- Road impulse is signed and expressed as an equivalent change of
-- tread speed. After contact the brake may approach zero from either side.
def heldRim (old road brake : Int) :=
  let v := old - road
  v + max (-brake) (min brake (-v))

theorem leverBudget (old road brake : Int) (hb : 0 ≤ brake) :
    let v := old - road
    let r := heldRim old road brake
    min 0 v ≤ r ∧ r ≤ max 0 v ∧ v - brake ≤ r ∧ r ≤ v + brake ∧
    (r = 0 ↔ -brake ≤ v ∧ v ≤ brake) ∧
    heldRim (-old) (-road) brake = -r := by
  simp only [heldRim]
  omega

theorem noOvershoot (old roll road brake : Int) (hb : 0 ≤ brake)
    (h : let d := heldRim old 0 brake - roll
         min 0 d ≤ road ∧ road ≤ max 0 d) :
    let free := heldRim old 0 brake
    let r := heldRim old road brake
    min free roll ≤ r ∧ r ≤ max free roll := by
  simp only [heldRim, Int.sub_zero] at *
  omega

-- Shared lever and independent service brake in hundredths.
def serviceDemand (go brake : Int) := max 0 (min 100 (max (-go) brake))

theorem leftFoot (go brake : Int) (hl : 0 ≤ brake) (hh : brake ≤ 100) :
    brake ≤ serviceDemand go brake ∧ serviceDemand go brake ≤ 100 ∧
    (0 ≤ go → serviceDemand go brake = brake) ∧
    (brake = 0 → serviceDemand go brake = max 0 (min 100 (-go))) := by
  unfold serviceDemand
  omega

def spinReserve (drive delivered brake : Int) := max 0 (drive - delivered - brake)

theorem brakeCannotAddSpin (drive delivered a b : Int) (h : a ≤ b) :
    spinReserve drive delivered b ≤ spinReserve drive delivered a ∧
    (drive ≤ delivered + b → spinReserve drive delivered b = 0) := by
  unfold spinReserve
  omega

-- Pressure and authority in hundredths. At most two points of
-- drive correction can return per point of pressure released.
def splitShare (p : Int) := max 0 (min 100 (100 - 2*p))

theorem progressiveSplit (a b : Int) (h : a ≤ b) :
    0 ≤ splitShare b ∧ splitShare b ≤ splitShare a ∧ splitShare a ≤ 100 ∧
    splitShare a - splitShare b ≤ 2*(b-a) ∧
    (a = 0 → splitShare a = 100) ∧ (50 ≤ b → splitShare b = 0) := by
  unfold splitShare
  omega

def brakedTread (old loss requested : Int) := max (old-loss) (-requested)

theorem treadCrossing (old loss requested : Int) (hl : 0 ≤ loss) (hr : 0 ≤ requested) :
    let s := brakedTread old loss requested
    old - loss ≤ s ∧ -requested ≤ s ∧ s ≤ max 0 old ∧
    (loss ≤ old → s = old-loss) ∧ (old ≤ loss → s ≤ 0) := by
  unfold brakedTread
  omega

def main : IO Unit := do
  IO.println "// Generated by core/lean/Tread.lean."
  IO.println "#[test]"
  IO.println "fn projected_lengths() {"
  for (probe,gap,ny,alignment) in [(820,-100,960,1000),(724,0,960,1000),(400,338,920,970),
      (740,-52,1000,800),(700,55,840,300),(350,0,780,299),(610,-14,900,920)] do
    let expected := project probe gap ny alignment
    IO.println s!"    assert!((plane_length({probe}.0, {gap}.0, {ny}.0, {alignment}.0) - {expected}.0/{alignment}.0).abs() < 1e-8);"
  IO.println "}"
  IO.println "#[test]"
  IO.println "fn ripple_response() {"
  for w in ([-220,-44,-22,-1,0,1,22,44,220] : List Int) do
    IO.println s!"    assert!((ripple(0., {w}.0).1 - {response w}.0/{divisor w}.0).abs() < 1e-10);"
  IO.println "}"

  IO.println "#[test]"
  IO.println "fn clear_of_washboard() {"
  for gap in ([-10,0,12,24,25,26,200] : List Int) do
    let neg := if lifted gap then "" else "!"
    IO.println s!"    assert!({neg}clear_of_road({gap}.0 / 1000.));"
  IO.println "}"

  IO.println "#[test]"
  IO.println "fn landing_valve_recovers() {"
  for (m,g) in ([(0,10),(25,24),(25,26),(180,0),(128,215),(0,460),(280,-1),(4,-12),(2,-3),(0,-1)] : List (Int × Int)) do
    IO.println s!"    assert!((landing_gap({m}.0/1000.,{g}.0/1000.) - {landingGap m g}.0/1000.).abs() < 1e-12);"
  IO.println "    let mut gap = 0.28;"
  IO.println "    for _ in 0..70 { gap = landing_gap(gap, -0.1); }"
  IO.println "    assert!(gap.abs() < 1e-12);"
  IO.println "}"

  IO.println "#[test]"
  IO.println "fn powered_tread_impulses() {"
  for (w,e,g,l) in [(14,0,1,0),(14,10,1,3),(14,27,1,0),(0,27,0,2),(0,1,0,3),(4,4,2,3),(2,4,0,5),(0,0,0,0)] do
    IO.println s!"    assert_eq!(driven_spin({w}.0,{e}.0,{g}.0,{l}.0),{drivenSpin w e g l}.0);"
  IO.println "}"

  IO.println "#[test]"
  IO.println "fn lever_impulses() {"
  for (v,r,b) in ([(20,-1,3),(-20,1,3),(20,1,3),(3,0,3),(1,-2,3),(0,-4,3),
      (0,4,3),(0,0,0),(10,1,0),(-2,-1,3),(0,2,3)] : List (Int × Int × Int)) do
    IO.println s!"    assert_eq!(held_rim({v}.0,{r}.0,{b}.0),{heldRim v r b}.0);"
  IO.println "}"

  IO.println "#[test]"
  IO.println "fn left_foot_demands() {"
  for (g,b) in ([(100,100),(56,12),(0,100),(-60,0),(-60,60),(-60,30),(0,0),(12,-4),(80,122)] : List (Int × Int)) do
    IO.println ("    assert_eq!((Pedals { " ++ s!"go:{g}.0/100., brake:{b}.0/100.," ++ " ..Default::default() }).service()," ++ s!"{serviceDemand g b}.0/100.);")
  for (d,f,b) in ([(80,30,0),(80,30,40),(80,30,50),(80,30,80),(10,0,15)] : List (Int × Int × Int)) do
    IO.println s!"    assert_eq!(spin_reserve({d}.0,{f}.0,{b}.0),{spinReserve d f b}.0);"
  IO.println "}"
  IO.println "#[test]"
  IO.println "fn split_under_pressure() {"
  for p in ([-1,0,1,12,25,37,49,50,51,100] : List Int) do
    IO.println s!"    assert!((split_share({p}.0/100.) - {splitShare p}.0/100.).abs() < 1e-12);"
  IO.println "}"
  IO.println "#[test]"
  IO.println "fn driven_brake_crossing() {"
  for (o,l,r) in ([(8,3,1),(3,3,5),(2,4,3),(0,4,1),(-1,2,4),(-4,1,2),(-1,1,0)] : List (Int × Int × Int)) do
    IO.println s!"    assert_eq!(braked_tread({o}.0,{l}.0,{r}.0),{brakedTread o l r}.0);"
  IO.println "}"
