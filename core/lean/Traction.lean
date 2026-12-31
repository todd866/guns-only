-- Exact force components, with the blend represented by the ratio
-- b / (a + b). Keep the common denominator on both sides.
def blend (a b x u : Int) := (a+b)*x + b*(u-x)

private theorem square (x : Int) : 0 ≤ x*x := by
  by_cases h : 0 ≤ x
  · exact Int.mul_nonneg h h
  · have hn : 0 ≤ -x := by omega
    have := Int.mul_nonneg hn hn
    grind

theorem gripCircle (a b x y u v g : Int) (ha : 0 ≤ a) (hb : 0 ≤ b)
    (ordinary : x*x + y*y ≤ g*g) (sliding : u*u + v*v ≤ g*g) :
    blend a b x u * blend a b x u + blend a b y v * blend a b y v ≤
      (a+b)*(a+b)*(g*g) := by
  have h₁ := Int.mul_nonneg (Int.mul_nonneg ha (Int.add_nonneg ha hb))
    (Int.sub_nonneg.mpr ordinary)
  have h₂ := Int.mul_nonneg (Int.mul_nonneg hb (Int.add_nonneg ha hb))
    (Int.sub_nonneg.mpr sliding)
  have h₃ := Int.mul_nonneg (Int.mul_nonneg ha hb)
    (Int.add_nonneg (square (x-u)) (square (y-v)))
  unfold blend
  grind

-- Pressure uses only the fraction left after a driven tyre ploughs
-- through aggregate. Inputs are thousandths, output is millionths.
def coordination (p b : Int) := 1000*p + b*(1000-p)

theorem coordinationBounds (p b : Int) (hp : 0 ≤ p ∧ p ≤ 1000)
    (hb : 0 ≤ b ∧ b ≤ 1000) :
    0 ≤ coordination p b ∧ coordination p b ≤ 1000000 ∧
    coordination p 0 = 1000*p ∧ coordination p 1000 = 1000000 := by
  have left := Int.mul_nonneg hb.1 (Int.sub_nonneg.mpr hp.2)
  have right := Int.mul_le_mul_of_nonneg_right hb.2 (Int.sub_nonneg.mpr hp.2)
  unfold coordination
  omega

theorem coordinatedGrip (p b x y u v g : Int) (hp : 0 ≤ p ∧ p ≤ 1000)
    (hb : 0 ≤ b ∧ b ≤ 1000) (ordinary : x*x + y*y ≤ g*g)
    (sliding : u*u + v*v ≤ g*g) :
    let c := coordination p b
    blend (1000000-c) c x u * blend (1000000-c) c x u +
    blend (1000000-c) c y v * blend (1000000-c) c y v ≤ 1000000*1000000*(g*g) := by
  obtain ⟨lo,hi,_⟩ := coordinationBounds p b hp hb
  have h := gripCircle (1000000-coordination p b) (coordination p b) x y u v g
    (Int.sub_nonneg.mpr hi) lo ordinary sliding
  rw [Int.sub_add_cancel] at h
  exact h

-- Surface grip and rack authority in thousandths. A difference of
-- 200 is enough for full authority. The drag imbalance supplies the sign.
def contrast (l r : Int) := min 1000 (5 * max (l-r) (r-l))

theorem axleSymmetry (l r : Int) :
    contrast l r = contrast r l ∧ contrast l l = 0 ∧
    0 ≤ contrast l r ∧ contrast l r ≤ 1000 := by
  unfold contrast
  omega

-- A small change to either contact cannot turn on the entire assist.
theorem axleContinuity (l r u v d : Int)
    (hl : -d ≤ u-l ∧ u-l ≤ d) (hr : -d ≤ v-r ∧ v-r ≤ d) :
    -10*d ≤ contrast u v - contrast l r ∧ contrast u v - contrast l r ≤ 10*d := by
  unfold contrast
  omega

-- Numerator over a million. Both tyres in loose ruts release the rack.
def assist (l r a b : Int) := contrast l r * (1000 - min a b)

theorem looseAxle (l r a b : Int) (ha : 0 ≤ a ∧ a ≤ 1000) (hb : 0 ≤ b ∧ b ≤ 1000) :
    assist l r 1000 1000 = 0 ∧ assist l r a b = assist r l b a ∧
    0 ≤ assist l r a b ∧ assist l r a b ≤ 1000000 := by
  obtain ⟨hs, _, hlo, hhi⟩ := axleSymmetry l r
  unfold assist
  rw [← hs, show min b a = min a b by omega]
  have h : 0 ≤ 1000 - min a b := by omega
  exact ⟨by simp, rfl, Int.mul_nonneg hlo h, Int.mul_le_mul hhi (show 1000 - min a b ≤ 1000 by omega) h (by decide)⟩

-- Clamp the elastic force itself at each step. Even an arbitrarily
-- long slide cannot store more longitudinal force than the brake allows.
def brakeLimit (x b : Int) := max (-b) (min x b)

theorem brakeBound (x b : Int) (hb : 0 ≤ b) :
    -b ≤ brakeLimit x b ∧ brakeLimit x b ≤ b ∧
    brakeLimit (-x) b = -brakeLimit x b ∧ brakeLimit x 0 = 0 := by
  unfold brakeLimit
  omega

-- Scaling to the grip circle can only reduce the clamped component.
theorem gripReduction (x b r d : Int) (hb : 0 ≤ b) (hr : 0 ≤ r) (hd : r ≤ d) :
    -(b*d) ≤ brakeLimit x b * r ∧ brakeLimit x b * r ≤ b*d := by
  obtain ⟨lo,hi,_⟩ := brakeBound x b hb
  have low := Int.mul_le_mul_of_nonneg_right lo hr
  have high := Int.mul_le_mul_of_nonneg_right hi hr
  have big := Int.mul_le_mul_of_nonneg_left hd hb
  rw [Int.neg_mul] at low
  omega

-- Free is the force left after cornering. The tread asks for the
-- impulse that would remove the entire speed error in one step.
def bite (drive request free : Int) :=
  let base := brakeLimit drive free
  max (-free-base) (min request (free-base))

theorem regripBounds (drive request free : Int) (h : 0 ≤ free) :
    let x := bite drive request free
    let total := brakeLimit drive free + x
    (-free) ≤ total ∧ total ≤ free ∧
    min 0 request ≤ x ∧ x ≤ max 0 request ∧
    bite (-drive) (-request) free = -x := by
  have bounds := brakeBound drive free h
  simp only [bite]
  omega

-- Magnitudes per wheel. The same amount leaves one axle as enters
-- the other. A transfer needs both excess demand and spare capacity.
def sendDrive (a b f r limit : Int) :=
  max 0 (min limit (min (a-f) (r-b)))

theorem axleBounds (a b f r limit : Int) (hb : 0 ≤ b)
    (h : 0 ≤ limit ∧ limit ≤ a) :
    let d := sendDrive a b f r limit
    0 ≤ d ∧ d ≤ limit ∧ 0 ≤ a-d ∧ 0 ≤ b+d ∧
    (a-d)+(b+d) = a+b ∧
    (0 < d → f ≤ a-d ∧ b+d ≤ r ∧ sendDrive b a r f b = 0) := by
  unfold sendDrive
  omega

-- Shaft speeds measured in the direction of drive. Transfer out
-- of the faster shaft conserves axle torque and can only dissipate
-- power, including when driving backwards.
theorem clutchPower (a f r limit fast slow : Int)
    (ha : 0 ≤ a) (h : 0 ≤ limit ∧ limit ≤ a) (hs : slow ≤ fast) :
    let d := sendDrive a a f r limit
    (a-d)+(a+d) = 2*a ∧
    (a-d)*fast + (a+d)*slow ≤ a*(fast+slow) := by
  have bounds := axleBounds a a f r limit ha h
  have := Int.mul_nonneg bounds.1 (Int.sub_nonneg.mpr hs)
  grind

-- Each wheel receives half its axle's share. Keep the denominator
-- 2000 on both sides for force in newtons and bias in thousandths.
def axleForce (force bias : Int) := force*bias

theorem coastSplit (force bias : Int) (hf : 0 ≤ force) (hb : 0 ≤ bias ∧ bias ≤ 1000) :
    let f := axleForce force bias
    let r := axleForce force (1000-bias)
    0 ≤ f ∧ 0 ≤ r ∧ 2*f+2*r = 2000*force ∧
      (bias = 0 → f = 0) ∧ (bias = 1000 → r = 0) := by
  have := Int.mul_nonneg hf hb.1
  have hr := Int.mul_nonneg hf (Int.sub_nonneg.mpr hb.2)
  unfold axleForce
  grind

-- The ordinary part of the tick comes before crossing 20% throttle.
-- The remainder moves at two fifths of its usual rate at road speed.
-- Units are thousandths of pedal travel, with denominator five.
def liftTravel (old step : Int) :=
  let fast := min step (max 0 (old-200))
  5*fast + 2*(step-fast)

theorem liftBounds (old step : Int) (hs : 0 ≤ step) :
    2*step ≤ liftTravel old step ∧ liftTravel old step ≤ 5*step ∧
    (old ≥ 200+step → liftTravel old step = 5*step) ∧
    (old ≤ 200 → liftTravel old step = 2*step) := by
  simp only [liftTravel]
  omega

-- Powered gravel corner. Keep the common denominator of 1000.
def rearTransfer (front fraction : Int) := front * min 300 (max 0 fraction)

theorem rearTransfer_limits (f r q : Int) (hf : 0 ≤ f) (hr : 0 ≤ r) :
    let x := rearTransfer f q
    700*f ≤ 1000*f-x ∧ 0 ≤ 1000*r+x ∧ 1000*f-x+(1000*r+x) = 1000*(f+r) := by
  have lo : 0 ≤ rearTransfer f q := Int.mul_nonneg hf (by omega)
  have hi : rearTransfer f q ≤ f*300 := Int.mul_le_mul_of_nonneg_left (by omega) hf
  omega

-- Steering response in thousandths. Blending a supported slide cannot
-- exceed the powered response or go below the unassisted response.
def unwind (turn powered support : Int) :=
  1000*turn + min 1000 (max 0 support)*(powered-turn)

theorem unwind_bounds (t p w : Int) (h : t ≤ p) :
    1000*t ≤ unwind t p w ∧ unwind t p w ≤ 1000*p ∧
    unwind 0 0 w = 0 ∧ unwind 1000 1000 w = 1000000 := by
  have lo := Int.mul_nonneg (show 0 ≤ min 1000 (max 0 w) by omega) (Int.sub_nonneg.mpr h)
  have hi := Int.mul_le_mul_of_nonneg_right (show min 1000 (max 0 w) ≤ 1000 by omega) (Int.sub_nonneg.mpr h)
  refine ⟨?_, ?_, ?_, ?_⟩
  · unfold unwind; omega
  · unfold unwind; omega
  · simp [unwind]
  · simp [unwind]

-- The share of rack correction released during a powered slide.
-- Thousandths in, hundred-millionths out. Never go past the held rack.
def gravelCarry (d s : Int) := 64000000 + 36*d*s

theorem gravelCarry_bounds (d s : Int) (hd : 0 ≤ d ∧ d ≤ 1000)
    (hs : 0 ≤ s ∧ s ≤ 1000) :
    64000000 ≤ gravelCarry d s ∧ gravelCarry d s ≤ 100000000 ∧
    gravelCarry d 0 = 64000000 ∧ gravelCarry 0 s = 64000000 := by
  have lo := Int.mul_nonneg (show 0 ≤ 36*d by omega) hs.1
  have hi := Int.mul_le_mul_of_nonneg_right (show 36*d ≤ 36000 by omega) hs.1
  refine ⟨?_, ?_, ?_, ?_⟩
  · unfold gravelCarry; omega
  · unfold gravelCarry; omega
  · simp [gravelCarry]
  · simp [gravelCarry]

def main : IO Unit := do
  IO.println "// Generated by core/lean/Traction.lean."
  IO.println "#[test]"
  IO.println "fn grip_circle_seams() {"
  for b in [0, 1, 125, 500, 750, 999, 1000] do
    let x := blend (1000-b) b 800 600
    let y := blend (1000-b) b (-600) (-800)
    IO.println s!"    let (x,y) = blend_force((800.,-600.),(600.,-800.),{b}.0/1000.);"
    IO.println s!"    assert!((x - {x}.0/1000.).abs()<1e-9 && (y - ({y}.0)/1000.).abs()<1e-9);"
    IO.println "    assert!(x*x+y*y <= 1_000_000.);"
  IO.println "}"
  IO.println "#[test]"
  IO.println "fn axle_contrast() {"
  for (l,r) in [(0,0),(720,720),(720,721),(619,720),(721,720),(920,721),(720,920),(921,720),(1000,480)] do
    IO.println s!"    assert!((split_grip({l}.0/1000.,{r}.0/1000.,0.,0.) - {contrast l r}.0/1000.).abs() < 1e-12);"
  for (a,b) in [(0,1000),(1000,0),(1000,499),(500,750),(1000,501),(1000,1000)] do
    IO.println s!"    assert!((split_grip(0.8,0.65,{a}.0/1000.,{b}.0/1000.) - {assist 800 650 a b}.0/1000000.).abs() < 1e-12);"
  IO.println "}"

  IO.println "#[test]"
  IO.println "fn parking_limits() {"
  for (x,b) in [(-900,300),(-299,300),(0,0),(700,0),(300,300),(1200,300)] do
    IO.println s!"    assert_eq!(patch_limit({x}.0,400.,{b}.0,500.),({brakeLimit x b}.0,400.));"
  for x in [-900,900] do
    IO.println s!"    assert_eq!(patch_limit({x}.0,400.,300.,250.),({brakeLimit x 300}.0/2.,200.));"
  IO.println "}"


  IO.println "#[test]"
  IO.println "fn service_brake_coordination() {"
  for (p,b) in [(0,0),(1000,0),(320,0),(0,1),(450,500),(900,700),(999,999),(0,1000),(1000,1000)] do
    IO.println s!"    assert!((coordination({p}.0/1000.,{b}.0/1000.) - {coordination p b}.0/1000000.).abs()<1e-12);"
  IO.println "}"

  IO.println "#[test]"
  IO.println "fn tread_recovery_limits() {"
  for (drive,request,free) in [(0,400,0),(500,900,300),(400,-900,300),(-450,700,300),
                              (150,-70,220),(-90,55,200),(200,0,200),(-50,-151,200)] do
    let x := bite drive request free
    let total := brakeLimit drive free + x
    IO.println s!"    assert_eq!(regrip({drive}.0,{request}.0,{free}.0),({total}.0,{x}.0));"
  IO.println "}"

  IO.println "#[test]"
  IO.println "fn centre_coupling_limits() {"
  for (a,b,f,r,limit) in [(0,0,0,0,0),(44,56,15,100,15),(56,44,17,50,19),
                           (44,56,40,90,15),(44,56,52,75,15),(44,56,7,51,15),(56,44,12,102,0)] do
    let delta := sendDrive a b f r limit
    IO.println s!"    assert_eq!(send_drive({a}.,{b}.,{f}.,{r}.,{limit}.),{delta}.);"
  IO.println "}"

  IO.println "#[test]"
  IO.println "fn driveline_and_lift_limits() {"
  for bias in [0,410,440,450,500,1000] do
    let f := axleForce 1995 bias
    let r := axleForce 1995 (1000-bias)
    IO.println s!"    let [f,r] = driveline(1995.,{bias}.0/1000.);"
    IO.println s!"    assert!((f-{f}.0/2000.).abs()<1e-9 && (r-{r}.0/2000.).abs()<1e-9);"
  for (old,target) in [(0,0),(20,0),(175,0),(200,0),(201,0),(235,0),(255,240),(270,0),(800,0)] do
    let final := max (5*(target : Int)) (5*(old : Int)-liftTravel old 70)
    IO.println s!"    assert!((release({old}.0/1000.,{target}.0/1000.,19.,0.,0.07)-{final}.0/5000.).abs()<1e-12);"
  IO.println "}"

  IO.println "#[test]"
  IO.println "fn rear_transfer_limits() {"
  for q in [(-20 : Int),0,120,300,425] do
    let x := rearTransfer 440 q
    IO.println s!"    let [f,r] = rear_bias([440.,560.],{q}.0/1000.);"
    IO.println s!"    assert!((f-{440000-x}.0/1000.).abs()<1e-9 && (r-{560000+x}.0/1000.).abs()<1e-9);"
  IO.println "}"

  IO.println "#[test]"
  IO.println "fn unwind_through_centre() {"
  for support in [(-1 : Int),0,250,500,1000,1100] do
    for (steer,turn,powered) in [((-120 : Int),0,0),(-60,0,15625),(0,0,50000),(60,50000,84375),(120,100000,100000)] do
      let y := unwind turn powered support
      IO.println s!"    assert!((gravel_unwind({steer}.0/1000.,{support}.0/1000.)-{y}.0/100000000.).abs()<1e-12);"
  IO.println "}"

  IO.println "#[test]"
  IO.println "fn powered_gravel_carry_limits() {"
  for d in [(0 : Int),250,750,1000] do
    for s in [(0 : Int),500,1000] do
      IO.println s!"    assert!((gravel_carry({d}.0/1000.,{s}.0/1000.)-{gravelCarry d s}.0/100000000.).abs()<1e-12);"
  IO.println "}"
