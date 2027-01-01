/-
  Formal specification and machine-checked proofs for GANT Club membership
  availability and subscription renewal rules.

  Mirrors:
  - backend/src/member/availability.rs (ticket_in_stock, subscription_flags)
  - backend/src/member/access.rs (period extension / renewal stacking)
-/

namespace GantClub.Availability

/-- Renewal window opens 7 days (604,800 seconds) before subscription expiry. -/
def renewalWindowSeconds : Int := 7 * 86400

/-- Exact unbounded-integer model of `ticket_in_stock` (matches Rust `i128` widening). -/
def ticketInStock (limit : Option Int) (sold pending : Int) : Bool :=
  if sold < 0 || pending < 0 then
    false
  else
    match limit with
    | some n => sold + pending < n
    | none => true

/-- Exact unbounded-integer model of `subscription_flags` (`(active, renewable)`). -/
def subscriptionFlags (periodEnd now : Int) : Bool × Bool :=
  let remaining := periodEnd - now
  (decide (remaining > 0), decide (remaining ≤ renewalWindowSeconds))

/-- Extending a membership stacks onto the previous end date when paid early,
    or starts from `paidAt` when expired. -/
def extendPeriod (prevEnd paidAt duration : Int) : Int :=
  max prevEnd paidAt + duration

theorem ticketInStock_iff (limit : Option Int) (sold pending : Int) :
    ticketInStock limit sold pending = true ↔
      0 ≤ sold ∧ 0 ≤ pending ∧
        match limit with
        | some n => sold + pending < n
        | none => True := by
  unfold ticketInStock
  split
  · next hneg =>
    simp only [Bool.false_eq_true, false_iff]
    intro ⟨hs, hp, _⟩
    simp only [Bool.or_eq_true, decide_eq_true_eq] at hneg
    omega
  · next hnonneg =>
    simp only [Bool.or_eq_true, decide_eq_true_eq, not_or] at hnonneg
    have hs : 0 ≤ sold := by omega
    have hp : 0 ≤ pending := by omega
    cases limit with
    | none =>
      simp [hs, hp]
    | some n =>
      simp [hs, hp]

theorem ticketInStock_neg_sold (limit : Option Int) (sold pending : Int) (h : sold < 0) :
    ticketInStock limit sold pending = false := by
  unfold ticketInStock
  have : (decide (sold < 0) || decide (pending < 0)) = true := by
    simp [h]
  simp [this]

theorem ticketInStock_neg_pending (limit : Option Int) (sold pending : Int) (h : pending < 0) :
    ticketInStock limit sold pending = false := by
  unfold ticketInStock
  have : (decide (sold < 0) || decide (pending < 0)) = true := by
    simp [h]
  simp [this]

theorem ticketInStock_at_limit (n sold pending : Int) (h : sold + pending = n) :
    ticketInStock (some n) sold pending = false := by
  unfold ticketInStock
  split
  · rfl
  · simp; omega

theorem ticketInStock_monotone_limit (n₁ n₂ sold pending : Int) (hle : n₁ ≤ n₂)
    (h : ticketInStock (some n₁) sold pending = true) :
    ticketInStock (some n₂) sold pending = true := by
  rw [ticketInStock_iff] at h ⊢
  omega

theorem subscriptionFlags_active_iff (periodEnd now : Int) :
    (subscriptionFlags periodEnd now).1 = true ↔ now < periodEnd := by
  unfold subscriptionFlags
  simp only [decide_eq_true_eq]
  omega

theorem subscriptionFlags_renewable_iff (periodEnd now : Int) :
    (subscriptionFlags periodEnd now).2 = true ↔ periodEnd ≤ now + renewalWindowSeconds := by
  unfold subscriptionFlags renewalWindowSeconds
  simp only [decide_eq_true_eq]
  omega

theorem expired_is_always_renewable (periodEnd now : Int)
    (h : (subscriptionFlags periodEnd now).1 = false) :
    (subscriptionFlags periodEnd now).2 = true := by
  rw [subscriptionFlags_renewable_iff]
  unfold subscriptionFlags renewalWindowSeconds at *
  simp only [decide_eq_false_iff_not] at h
  omega

theorem extendPeriod_strictly_extends (prevEnd paidAt duration : Int) (hd : 0 < duration) :
    prevEnd < extendPeriod prevEnd paidAt duration ∧
      paidAt < extendPeriod prevEnd paidAt duration := by
  unfold extendPeriod
  omega

theorem extendPeriod_active_stacks_from_prev (prevEnd paidAt duration : Int) (h : paidAt ≤ prevEnd) :
    extendPeriod prevEnd paidAt duration = prevEnd + duration := by
  unfold extendPeriod
  omega

end GantClub.Availability
