-- One fact at one place and tick. Observers can differ in access and testimony.
inductive Evidence (α : Type) where
  | unknown
  | heard (claim : α)
  | seen (fact : α)

def observe {α : Type} (fact : α) (present : Bool) (report : Option α) : Evidence α :=
  if present then .seen fact else
    match report with
    | none => .unknown
    | some claim => .heard claim

theorem witness {α : Type} (fact : α) (report : Option α) :
    observe fact true report = .seen fact := rfl

theorem no_leak {α : Type} (a b : α) (report : Option α) :
    observe a false report = observe b false report := rfl

theorem hearsay_is_not_sight {α : Type} (fact claim : α) :
    observe fact false (some claim) ≠ .seen fact := by
  simp [observe]

-- Two possible conditions suffice to exercise agreement and contradiction.
def main : IO Unit := do
  for fact in [false, true] do
    for present in [false, true] do
      for report in [none, some false, some true] do
        match observe fact present report with
        | .unknown => IO.println "unknown"
        | .heard x => IO.println s!"heard {x}"
        | .seen x => IO.println s!"seen {x}"
