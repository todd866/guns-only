-- Integer freight rules for guns-app/src/mine/contract.rs.
namespace MineContract

def hold : Nat := 12

def scoop (cargo gem : Nat) : Nat :=
  if cargo + gem ≤ hold then cargo + gem else cargo

theorem bounded (cargo gem : Nat) (h : cargo ≤ hold) : scoop cargo gem ≤ hold := by
  unfold scoop
  split <;> assumption

-- Each pass of the deposit loop preserves all delivered units and decreases the balance.
theorem complete (balance quota : Nat) (h : quota ≤ balance) (positive : 0 < quota) :
    balance - quota + quota = balance ∧ balance - quota < balance := by
  omega

def nextQuota (quota : Nat) := min (quota + hold / 2) (3 * hold)

theorem quotaBounds (quota : Nat) (h : hold ≤ quota) :
    hold ≤ nextQuota quota ∧ nextQuota quota ≤ 3 * hold := by
  unfold nextQuota hold at *
  omega

example : (11 + 2 * hold - hold - nextQuota hold, nextQuota (nextQuota hold)) = (5, 24) := by decide
end MineContract
