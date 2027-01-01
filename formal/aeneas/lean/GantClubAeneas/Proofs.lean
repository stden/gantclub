/-
  Direct machine-checked proofs on the REAL Rust code extracted from
  `backend/src/member/availability.rs` by Charon + Aeneas.
-/
import Aeneas
import GantClubAeneas.GantclubAvailability

open Aeneas Aeneas.Std Result gantclub_availability

namespace GantClubAeneas.Proofs

/-- Renewal window opens 7 days (604,800 seconds) before expiry. -/
def renewalWindow : Int := 7 * 86400

/-- For ALL possible `i64` inputs (including `i64::MIN` and `i64::MAX`),
    the real Rust `ticket_in_stock` never panics/overflows and satisfies the
    exact mathematical stock specification. -/
@[step]
theorem ticket_in_stock_spec (limit : Option Std.I64) (sold pending : Std.I64) :
    availability.ticket_in_stock limit sold pending ⦃ b =>
      b = true ↔
        0 ≤ sold.val ∧ 0 ≤ pending.val ∧
          match limit with
          | none => True
          | some n => sold.val + pending.val < n.val ⦄ := by
  unfold availability.ticket_in_stock
  cases limit with
  | none =>
    step*
  | some n =>
    simp only [lift, bind_ok]
    step*

/-- For ALL possible `i64` timestamps, the real Rust `subscription_flags`
    never panics/overflows and computes the exact `(active, renewable)` flags. -/
@[step]
theorem subscription_flags_spec (period_end now : Std.I64) :
    availability.subscription_flags period_end now ⦃ active renewable =>
      (active = true ↔ now.val < period_end.val) ∧
        (renewable = true ↔ period_end.val ≤ now.val + renewalWindow) ⦄ := by
  unfold availability.subscription_flags renewalWindow
  simp only [lift, bind_ok]
  step*
  scalar_tac

/-- Derived directly on the extracted Rust `subscription_flags`:
    any expired subscription is always immediately renewable. -/
theorem expired_subscription_always_renewable (period_end now : Std.I64) :
    availability.subscription_flags period_end now ⦃ active renewable =>
      active = false → renewable = true ⦄ := by
  step with subscription_flags_spec
  apply active_post1.mpr
  have hnot : ¬ (now.val < period_end.val) := by
    intro hlt
    have : active = true := active_post.mpr hlt
    simp_all
  simp only [renewalWindow]
  omega

end GantClubAeneas.Proofs
