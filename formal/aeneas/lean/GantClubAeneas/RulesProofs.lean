/-
  Direct machine-checked proofs on the REAL Rust code extracted from
  `backend/src/verified_rules.rs` by Charon + Aeneas.
-/
import Aeneas
import GantClubAeneas.VerifiedRules

open Aeneas Aeneas.Std Result gantclub_verified_rules

namespace GantClubAeneas.RulesProofs

private theorem wp_to_exists {α : Type} {m : Result α} {p : α → Prop} (h : m ⦃ p ⦄) :
    ∃ x : α, m = ok x ∧ p x := by
  cases hm : m.match with
  | ok x =>
    have heq : m = ok x := Result.match.isOk.mp hm
    rw [heq] at h
    exact ⟨x, heq, (WP.spec_ok x).mp h⟩
  | div =>
    have heq : m = .div := by simpa using hm
    rw [heq] at h
    simp at h
  | vis e k =>
    have heq : m = .vis e k := by simpa using hm
    rw [heq] at h
    simp at h

/-! ## Membership billing: `period_start` and `checkout_decision` -/

/-- `period_start` is total and computes the exact maximum of `prev_end` and `paid_at`. -/
theorem period_start_spec (prev_end paid_at : Std.I64) :
    ∃ r : Std.I64,
      verified_rules.period_start prev_end paid_at = ok r ∧
        r.val = max prev_end.val paid_at.val := by
  unfold verified_rules.period_start
  by_cases h : prev_end > paid_at
  · refine ⟨prev_end, by simp [h], ?_⟩
    scalar_tac
  · refine ⟨paid_at, by simp [h], ?_⟩
    scalar_tac

/-- Early renewal (before previous expiry) preserves the full remaining period. -/
theorem period_start_early_preserves_prev (prev_end paid_at : Std.I64)
    (h : paid_at.val < prev_end.val) :
    verified_rules.period_start prev_end paid_at = ok prev_end := by
  unfold verified_rules.period_start
  have hgt : prev_end > paid_at := by scalar_tac
  simp [hgt]

/-- Late renewal (at or after expiry) restarts the period from `paid_at`. -/
theorem period_start_late_restarts (prev_end paid_at : Std.I64)
    (h : prev_end.val ≤ paid_at.val) :
    verified_rules.period_start prev_end paid_at = ok paid_at := by
  unfold verified_rules.period_start
  have hngt : ¬ (prev_end > paid_at) := by scalar_tac
  simp [hngt]

/-- `period_start` is monotone in both arguments. -/
theorem period_start_monotone (p1 p2 t1 t2 : Std.I64)
    (hp : p1.val ≤ p2.val) (ht : t1.val ≤ t2.val) :
    ∃ r1 r2 : Std.I64,
      verified_rules.period_start p1 t1 = ok r1 ∧
      verified_rules.period_start p2 t2 = ok r2 ∧
      r1.val ≤ r2.val := by
  obtain ⟨r1, hr1, hv1⟩ := period_start_spec p1 t1
  obtain ⟨r2, hr2, hv2⟩ := period_start_spec p2 t2
  refine ⟨r1, r2, hr1, hr2, ?_⟩
  omega

/-- Checkout returns `409 Conflict` when a verified member has an active card outside the renewal window. -/
theorem checkout_blocks_non_renewable :
    verified_rules.checkout_decision true true true true false = ok 409#u16 := by
  simp [verified_rules.checkout_decision]

/-- Checkout fails closed with `503` if billing is unavailable or a verified member's orders failed to sync. -/
theorem checkout_fails_closed_on_outage
    (plan_available verified orders_synced has_subscription can_renew : Bool)
    (h : plan_available = false ∨ (verified = true ∧ orders_synced = false)) :
    verified_rules.checkout_decision plan_available verified orders_synced has_subscription can_renew
      = ok 503#u16 := by
  cases plan_available <;> cases verified <;> cases orders_synced <;>
    cases has_subscription <;> cases can_renew <;> simp_all [verified_rules.checkout_decision]

/-- Checkout proceeds (`200`) if and only if billing is available and verified members pass sync and renewal checks. -/
theorem checkout_allows_only_valid
    (plan_available verified orders_synced has_subscription can_renew : Bool) :
    verified_rules.checkout_decision plan_available verified orders_synced has_subscription can_renew
      = ok 200#u16 ↔
      plan_available = true ∧
        (verified = true → orders_synced = true ∧ (has_subscription = true → can_renew = true)) := by
  cases plan_available <;> cases verified <;> cases orders_synced <;>
    cases has_subscription <;> cases can_renew <;> simp [verified_rules.checkout_decision]

/-! ## Email OTP protocol: `otp_issue_allowed` and `otp_verify_step` -/

/-- Exact specification of the OTP issue rate-limit predicate. -/
theorem otp_issue_allowed_spec (recent_within_minute : Bool) (issued_last_hour : Std.I64) :
    ∃ b : Bool,
      verified_rules.otp_issue_allowed recent_within_minute issued_last_hour = ok b ∧
        (b = true ↔ recent_within_minute = false ∧ issued_last_hour.val < 6) := by
  unfold verified_rules.otp_issue_allowed
  cases recent_within_minute
  · refine ⟨decide (issued_last_hour < verified_rules.OTP_MAX_PER_HOUR), by simp, ?_⟩
    simp only [decide_eq_true_eq, true_and]
    unfold verified_rules.OTP_MAX_PER_HOUR
    scalar_tac
  · exact ⟨false, by simp, by simp⟩

/-- Exact, overflow-free specification of the atomic Email OTP verification transition.
    Uses `i128` widening for `now_ms - issued_at_ms` so no timestamp pair can overflow. -/
theorem otp_verify_step_spec
    (has_active_code : Bool) (attempts : Std.I32) (issued_at_ms now_ms : Std.I64)
    (hash_matches : Bool) :
    ∃ (accepted still_active : Bool) (next_attempts : Std.I32),
      verified_rules.otp_verify_step has_active_code attempts issued_at_ms now_ms hash_matches
        = ok (accepted, still_active, next_attempts) ∧
        (accepted = true ↔
          has_active_code = true ∧ attempts.val < 5 ∧
            now_ms.val - issued_at_ms.val < 600000 ∧ hash_matches = true) ∧
        (accepted = true → still_active = false) ∧
        (has_active_code = false → accepted = false ∧ still_active = false ∧ next_attempts = attempts) ∧
        (attempts.val ≥ 5 → accepted = false ∧ still_active = has_active_code ∧ next_attempts = attempts) ∧
        (now_ms.val - issued_at_ms.val ≥ 600000 →
          accepted = false ∧ still_active = has_active_code ∧ next_attempts = attempts) := by
  unfold verified_rules.otp_verify_step
  let i := IScalar.cast .I128 now_ms
  let i1 := IScalar.cast .I128 issued_at_ms
  have hi : i.val = now_ms.val := by
    have h := IScalar.cast_inBounds_spec .I128 now_ms (by scalar_tac)
    have ⟨y, hy_eq, hy_val⟩ := wp_to_exists h
    have : y = i := (Result.ok_injective hy_eq).symm
    subst this
    exact hy_val
  have hi1 : i1.val = issued_at_ms.val := by
    have h := IScalar.cast_inBounds_spec .I128 issued_at_ms (by scalar_tac)
    have ⟨y, hy_eq, hy_val⟩ := wp_to_exists h
    have : y = i1 := (Result.ok_injective hy_eq).symm
    subst this
    exact hy_val
  have hsub : i - i1 ⦃ elapsed => (↑elapsed : Int) = ↑i - ↑i1 ⦄ := by
    apply IScalar.sub_spec <;> scalar_tac
  obtain ⟨elapsed, hsub_eq, helapsed⟩ := wp_to_exists hsub
  simp only [lift, bind_ok]
  rw [hsub_eq, bind_ok]
  cases has_active_code
  · refine ⟨false, false, attempts, by simp, ?_⟩
    simp
  · simp only [↓reduceIte]
    by_cases hatt : attempts >= verified_rules.OTP_MAX_ATTEMPTS
    · have hge : attempts.val ≥ 5 := by
        unfold verified_rules.OTP_MAX_ATTEMPTS at hatt
        scalar_tac
      refine ⟨false, true, attempts, by simp [hatt], ?_⟩
      refine ⟨by simp; omega, by simp, by simp, by intro _; simp, by intro _; simp⟩
    · have hlt : attempts.val < 5 := by
        unfold verified_rules.OTP_MAX_ATTEMPTS at hatt
        scalar_tac
      simp only [hatt, ↓reduceIte]
      let i2 := IScalar.cast .I128 verified_rules.OTP_TTL_MS
      have hi2val : i2.val = 600000 := by
        have h := IScalar.cast_inBounds_spec .I128 verified_rules.OTP_TTL_MS (by
          unfold verified_rules.OTP_TTL_MS; scalar_tac)
        have ⟨y, hy_eq, hy_val⟩ := wp_to_exists h
        have : y = i2 := (Result.ok_injective hy_eq).symm
        subst this
        rw [hy_val]
        unfold verified_rules.OTP_TTL_MS
        simp
      change ∃ (accepted still_active : Bool) (next_attempts : Std.I32),
        (if elapsed >= i2 then ok (false, true, attempts)
         else do
           let next_attempts ← attempts + 1#i32
           if hash_matches then ok (true, false, next_attempts)
           else ok (false, true, next_attempts)) = ok (accepted, still_active, next_attempts) ∧ _
      by_cases hexp : elapsed >= i2
      · have hge_exp : now_ms.val - issued_at_ms.val ≥ 600000 := by scalar_tac
        refine ⟨false, true, attempts, by simp [hexp], ?_⟩
        refine ⟨by simp; omega, by simp, by simp, by intro h; omega, by intro _; simp⟩
      · have hlt_exp : now_ms.val - issued_at_ms.val < 600000 := by scalar_tac
        simp only [hexp, ↓reduceIte]
        have hadd : attempts + 1#i32 ⦃ next_attempts => (↑next_attempts : Int) = ↑attempts + 1 ⦄ := by
          apply IScalar.add_spec <;> scalar_tac
        obtain ⟨next_attempts, hadd_eq, _⟩ := wp_to_exists hadd
        rw [hadd_eq, bind_ok]
        cases hash_matches
        · refine ⟨false, true, next_attempts, by simp, ?_⟩
          refine ⟨by simp, by simp, by simp, by intro h; omega, by intro h; omega⟩
        · refine ⟨true, false, next_attempts, by simp, ?_⟩
          refine ⟨by simp [hlt, hlt_exp], by simp, by simp, by intro h; omega, by intro h; omega⟩

/-- One-time consumption (no replay): once an OTP is accepted, it is deactivated
    and any subsequent verification attempt on the deactivated state is rejected. -/
theorem otp_no_replay
    (has_active_code : Bool) (attempts : Std.I32) (issued_at_ms now_ms now_ms2 : Std.I64)
    (hash_matches hash_matches2 : Bool)
    (hacc : ∃ still_active next_attempts,
      verified_rules.otp_verify_step has_active_code attempts issued_at_ms now_ms hash_matches
        = ok (true, still_active, next_attempts)) :
    ∃ next_attempts : Std.I32,
      verified_rules.otp_verify_step has_active_code attempts issued_at_ms now_ms hash_matches
        = ok (true, false, next_attempts) ∧
      verified_rules.otp_verify_step false next_attempts issued_at_ms now_ms2 hash_matches2
        = ok (false, false, next_attempts) := by
  obtain ⟨still_active, next_attempts, h1⟩ := hacc
  obtain ⟨acc, sa, na, hspec, _, hdeact, _, _, _⟩ :=
    otp_verify_step_spec has_active_code attempts issued_at_ms now_ms hash_matches
  rw [h1] at hspec
  have heq := Result.ok_injective hspec
  simp only [Prod.mk.injEq] at heq
  obtain ⟨hacc_eq, hsa_eq, hna_eq⟩ := heq
  subst hacc_eq
  have hfalse : still_active = false := by
    rw [hsa_eq]
    exact hdeact rfl
  subst hfalse
  obtain ⟨acc2, sa2, na2, hspec2, _, _, hinact, _, _⟩ :=
    otp_verify_step_spec false next_attempts issued_at_ms now_ms2 hash_matches2
  obtain ⟨ha2, hsa2, hna2⟩ := hinact rfl
  rw [ha2, hsa2, hna2] at hspec2
  exact ⟨next_attempts, h1, hspec2⟩

/-- Once `attempts >= 5`, OTP verification always rejects without incrementing. -/
theorem otp_attempt_limit
    (has_active_code : Bool) (attempts : Std.I32) (issued_at_ms now_ms : Std.I64)
    (hash_matches : Bool) (hge : attempts.val ≥ 5) :
    verified_rules.otp_verify_step has_active_code attempts issued_at_ms now_ms hash_matches
      = ok (false, has_active_code, attempts) := by
  obtain ⟨acc, sa, na, hspec, _, _, _, hlim, _⟩ :=
    otp_verify_step_spec has_active_code attempts issued_at_ms now_ms hash_matches
  obtain ⟨ha, hsa, hna⟩ := hlim hge
  subst ha; subst hsa; subst hna
  exact hspec

/-- Expired OTP codes (`now_ms - issued_at_ms >= 600_000`) are always rejected. -/
theorem otp_expired_rejected
    (has_active_code : Bool) (attempts : Std.I32) (issued_at_ms now_ms : Std.I64)
    (hash_matches : Bool) (hexp : now_ms.val - issued_at_ms.val ≥ 600000) :
    verified_rules.otp_verify_step has_active_code attempts issued_at_ms now_ms hash_matches
      = ok (false, has_active_code, attempts) := by
  obtain ⟨acc, sa, na, hspec, _, _, _, _, he⟩ :=
    otp_verify_step_spec has_active_code attempts issued_at_ms now_ms hash_matches
  obtain ⟨ha, hsa, hna⟩ := he hexp
  subst ha; subst hsa; subst hna
  exact hspec

/-! ## Fienta integer euro-cents matcher: `matches_eur_cents` -/

/-- `matches_eur_cents` accepts iff `parse_eur_cents` returns `some expected_cents`. -/
theorem matches_eur_cents_iff (bytes : Slice Std.U8) (expected_cents : Std.I64) :
    verified_rules.matches_eur_cents bytes expected_cents = ok true ↔
      verified_rules.parse_eur_cents bytes = ok (some expected_cents) := by
  unfold verified_rules.matches_eur_cents
  cases h : (verified_rules.parse_eur_cents bytes).match with
  | ok o =>
    have hp : verified_rules.parse_eur_cents bytes = ok o := Result.match.isOk.mp h
    rw [hp, bind_ok]
    cases o with
    | none => simp
    | some cents => simp [decide_eq_true_eq]
  | div =>
    have hp : verified_rules.parse_eur_cents bytes = .div := by
      simpa using (show (verified_rules.parse_eur_cents bytes).match = .div from h)
    simp [hp]
  | vis eff k =>
    have hp : verified_rules.parse_eur_cents bytes = .vis eff k := by
      simpa using (show (verified_rules.parse_eur_cents bytes).match = .vis eff k from h)
    simp [hp]

/-! ## Admin session & MCP authorization guards -/

/-- Exact specification of `admin_session_valid`. -/
theorem admin_session_valid_spec
    (username_non_empty sig_matches : Bool) (now_ms exp_ms : Std.I64) :
    ∃ b : Bool,
      verified_rules.admin_session_valid username_non_empty sig_matches now_ms exp_ms = ok b ∧
        (b = true ↔ username_non_empty = true ∧ sig_matches = true ∧ now_ms.val ≤ exp_ms.val) := by
  unfold verified_rules.admin_session_valid
  cases username_non_empty <;> cases sig_matches
  · exact ⟨false, by simp, by simp⟩
  · exact ⟨false, by simp, by simp⟩
  · exact ⟨false, by simp, by simp⟩
  · refine ⟨decide (now_ms <= exp_ms), by simp, ?_⟩
    simp only [decide_eq_true_eq, true_and]
    scalar_tac

/-- Draft articles are never visible to unauthenticated MCP readers. -/
theorem mcp_draft_hidden_from_public :
    verified_rules.mcp_article_visible true false = ok false := by
  simp [verified_rules.mcp_article_visible]

/-- Published articles are always visible regardless of authentication status. -/
theorem mcp_published_always_visible (is_admin : Bool) :
    verified_rules.mcp_article_visible false is_admin = ok true := by
  simp [verified_rules.mcp_article_visible]

/-- Mutating MCP tool calls are authorized iff the caller is authenticated as admin. -/
theorem mcp_write_requires_admin (is_admin : Bool) :
    verified_rules.mcp_write_authorized is_admin = ok true ↔ is_admin = true := by
  unfold verified_rules.mcp_write_authorized
  simp

/-! ## Local slice / scalar helpers -/

private theorem r_idx_eq (bytes : Slice Std.U8) (i : Std.Usize) (h : i.val < bytes.val.length) :
    Slice.index_usize bytes i = ok (bytes.val[i.val]'h) := by
  have hw := Slice.index_usize_spec bytes i (by dsimp only [Slice.length]; exact h)
  obtain ⟨x, heq, hx⟩ := wp_to_exists hw
  subst hx
  exact heq

private theorem r_uadd_eq (a b : Std.Usize) (h : a.val + b.val ≤ Std.Usize.max) :
    ∃ c : Std.Usize, a + b = ok c ∧ c.val = a.val + b.val :=
  wp_to_exists (UScalar.add_spec (x := a) (y := b) (by scalar_tac))

private theorem r_usub_eq (a b : Std.Usize) (h : b.val ≤ a.val) :
    ∃ c : Std.Usize, a - b = ok c ∧ c.val = a.val - b.val := by
  obtain ⟨c, heq, hv, _⟩ := wp_to_exists (UScalar.sub_spec (x := a) (y := b) (by scalar_tac))
  exact ⟨c, heq, hv⟩

private theorem r_u8_sub_eq (a b : Std.U8) (h : b.val ≤ a.val) :
    ∃ c : Std.U8, a - b = ok c ∧ c.val = a.val - b.val := by
  obtain ⟨c, heq, hv, _⟩ := wp_to_exists (UScalar.sub_spec (x := a) (y := b) (by scalar_tac))
  exact ⟨c, heq, hv⟩

private theorem r_hcast_i64_val (x : Std.U8) :
    (UScalar.hcast .I64 x).val = (x.val : Int) := by
  have h := UScalar.hcast_inBounds_spec .I64 x (by scalar_tac)
  rw [lift] at h
  exact (WP.spec_ok (UScalar.hcast .I64 x)).mp h

private theorem r_i64_sub_eq (a b : Std.I64) (h1 : Std.I64.min ≤ a.val - b.val) (h2 : a.val - b.val ≤ Std.I64.max) :
    ∃ c : Std.I64, a - b = ok c ∧ c.val = a.val - b.val :=
  wp_to_exists (IScalar.sub_spec (x := a) (y := b) (by scalar_tac) (by scalar_tac))

private theorem r_i64_add_eq (a b : Std.I64) (h1 : Std.I64.min ≤ a.val + b.val) (h2 : a.val + b.val ≤ Std.I64.max) :
    ∃ c : Std.I64, a + b = ok c ∧ c.val = a.val + b.val :=
  wp_to_exists (IScalar.add_spec (x := a) (y := b) (by scalar_tac) (by scalar_tac))

private theorem r_i64_mul_eq (a b : Std.I64) (h1 : Std.I64.min ≤ a.val * b.val) (h2 : a.val * b.val ≤ Std.I64.max) :
    ∃ c : Std.I64, a * b = ok c ∧ c.val = a.val * b.val :=
  wp_to_exists (IScalar.mul_spec (x := a) (y := b) (by scalar_tac) (by scalar_tac))

private theorem r_i64_div_eq (a b : Std.I64) (hz : b.val ≠ 0) (ho : ¬ (a.val = Std.I64.min ∧ b.val = -1)) :
    ∃ c : Std.I64, a / b = ok c ∧ c.val = Int.tdiv a.val b.val :=
  wp_to_exists (I64.div_spec (x := a) (y := b) hz ho)

private theorem r_i128_sub_eq (a b : Std.I128) (h1 : Std.I128.min ≤ a.val - b.val) (h2 : a.val - b.val ≤ Std.I128.max) :
    ∃ c : Std.I128, a - b = ok c ∧ c.val = a.val - b.val :=
  wp_to_exists (IScalar.sub_spec (x := a) (y := b) (by scalar_tac) (by scalar_tac))

private theorem r_i128_add_eq (a b : Std.I128) (h1 : Std.I128.min ≤ a.val + b.val) (h2 : a.val + b.val ≤ Std.I128.max) :
    ∃ c : Std.I128, a + b = ok c ∧ c.val = a.val + b.val :=
  wp_to_exists (IScalar.add_spec (x := a) (y := b) (by scalar_tac) (by scalar_tac))

private theorem r_i128_div_eq (a b : Std.I128) (hz : b.val ≠ 0) (ho : ¬ (a.val = Std.I128.min ∧ b.val = -1)) :
    ∃ c : Std.I128, a / b = ok c ∧ c.val = Int.tdiv a.val b.val :=
  wp_to_exists (I128.div_spec (x := a) (y := b) hz ho)

/-! ## Universal `parse_eur_cents` totality & non-negativity -/

private theorem parse_eur_cents_loop_spec
    (bytes : Slice Std.U8) (len : Std.Usize) (hlen : len.val = bytes.val.length)
    (i : Std.Usize) (whole : Std.I64) (overflow scanning : Bool)
    (hi : i.val ≤ len.val) (hw0 : 0 ≤ whole.val) (hwM : whole.val ≤ 92233720368547757) :
    verified_rules.parse_eur_cents_loop bytes len i whole overflow scanning ⦃ res =>
      res.1.val ≤ len.val ∧ 0 ≤ res.2.1.val ∧ res.2.1.val ≤ 92233720368547757 ⦄ := by
  unfold verified_rules.parse_eur_cents_loop
  apply loop.spec_decr_nat
    (fun (s : Std.Usize × Std.I64 × Bool × Bool) => (len.val - s.1.val) + if s.2.2.2 then 1 else 0)
    (fun (s : Std.Usize × Std.I64 × Bool × Bool) => s.1.val ≤ len.val ∧ 0 ≤ s.2.1.val ∧ s.2.1.val ≤ 92233720368547757)
    (fun (r : Std.Usize × Std.I64 × Bool) => r.1.val ≤ len.val ∧ 0 ≤ r.2.1.val ∧ r.2.1.val ≤ 92233720368547757)
  · intro ⟨i1, w1, ov1, sc1⟩ ⟨hi1, hw10, hw1M⟩
    dsimp only at hi1 hw10 hw1M
    unfold verified_rules.parse_eur_cents_loop.body
    by_cases hlt : i1 < len
    · simp only [hlt, ↓reduceIte]
      have hi1_lt : i1.val < len.val := by scalar_tac
      have hi_bl : i1.val < bytes.val.length := by omega
      cases sc1 with
      | false =>
        simp only [Bool.false_eq_true, ↓reduceIte, WP.spec_ok]
        exact ⟨hi1, hw10, hw1M⟩
      | true =>
        simp only [↓reduceIte]
        rw [r_idx_eq bytes i1 hi_bl, bind_ok]
        set b := bytes.val[i1.val]'hi_bl
        by_cases h48 : b >= 48#u8
        · simp only [h48, ↓reduceIte]
          by_cases h57 : b <= 57#u8
          · simp only [h57, ↓reduceIte]
            have hb48 : 48 ≤ b.val := by scalar_tac
            have hb57 : b.val ≤ 57 := by scalar_tac
            obtain ⟨i2, hi2_eq, hi2_val⟩ := r_u8_sub_eq b 48#u8 hb48
            rw [hi2_eq, bind_ok]
            simp only [lift, bind_ok]
            have h48v : (48#u8 : Std.U8).val = 48 := by decide
            have hd_val : (UScalar.hcast .I64 i2).val = (b.val - 48 : Int) := by
              rw [r_hcast_i64_val i2, hi2_val, h48v]; omega
            have hMAX : verified_rules.MAX_EUR_WHOLE.val = 92233720368547757 := by
              unfold verified_rules.MAX_EUR_WHOLE; decide
            have hI64min : Std.I64.min = -9223372036854775808 := by simp [Std.I64.min, Std.I64.numBits]
            have hI64max : Std.I64.max = 9223372036854775807 := by simp [Std.I64.max, Std.I64.numBits]
            have h10v : (10#i64 : Std.I64).val = 10 := by decide
            obtain ⟨i3, hi3_eq, hi3_val⟩ := r_i64_sub_eq verified_rules.MAX_EUR_WHOLE (UScalar.hcast .I64 i2)
              (by omega) (by omega)
            rw [hi3_eq, bind_ok]
            obtain ⟨i4, hi4_eq, hi4_val⟩ := r_i64_div_eq i3 10#i64 (by decide) (by omega)
            rw [hi4_eq, bind_ok]
            by_cases hgt : w1 > i4
            · simp only [hgt, ↓reduceIte, WP.spec_ok]
              exact ⟨⟨hi1, hw10, hw1M⟩, by simp⟩
            · simp only [hgt, ↓reduceIte]
              have hle_i4 : w1.val ≤ i4.val := by scalar_tac
              have htd : i3.val.tdiv 10 = i3.val / 10 := Int.tdiv_eq_ediv_of_nonneg (by omega)
              have hw1_le : w1.val * 10 + (UScalar.hcast .I64 i2).val ≤ 92233720368547757 := by
                have hmul_le : i4.val * 10 ≤ i3.val := by
                  rw [hi4_val, h10v, htd]; exact Int.ediv_mul_le i3.val (by decide)
                omega
              have h1uv : (1#usize : Std.Usize).val = 1 := by decide
              obtain ⟨i5, hi5_eq, hi5_val⟩ := r_i64_mul_eq w1 10#i64 (by rw [h10v]; omega) (by rw [h10v]; omega)
              rw [hi5_eq, bind_ok]
              obtain ⟨w2, hw2_eq, hw2_val⟩ := r_i64_add_eq i5 (UScalar.hcast .I64 i2) (by rw [h10v] at hi5_val; omega) (by rw [h10v] at hi5_val; omega)
              rw [hw2_eq, bind_ok]
              obtain ⟨i6, hi6_eq, hi6_val⟩ := r_uadd_eq i1 1#usize (by scalar_tac)
              rw [hi6_eq, bind_ok, WP.spec_ok]
              rw [h10v] at hi5_val; rw [h1uv] at hi6_val
              exact ⟨⟨by simp only; omega, by simp only; omega, by simp only; omega⟩, by simp; omega⟩
          · simp only [h57, ↓reduceIte, WP.spec_ok]
            exact ⟨⟨hi1, hw10, hw1M⟩, by simp⟩
        · simp only [h48, ↓reduceIte, WP.spec_ok]
          exact ⟨⟨hi1, hw10, hw1M⟩, by simp⟩
    · simp only [hlt, ↓reduceIte, WP.spec_ok]
      exact ⟨hi1, hw10, hw1M⟩
  · exact ⟨hi, hw0, hwM⟩

private theorem parse_eur_frac_branch
    (bytes : Slice Std.U8) (whole : Std.I64) (i2 fl : Std.Usize)
    (hw0 : 0 ≤ whole.val) (hwM : whole.val ≤ 92233720368547757)
    (hfl_ok : fl = 1#usize ∨ fl = 2#usize)
    (hi2_b : i2.val + fl.val ≤ bytes.val.length) :
    (do
      let b1 ← Slice.index_usize bytes i2
      if b1 < 48#u8 then ok none
      else if b1 > 57#u8 then ok none
      else do
        let i3 ← b1 - 48#u8
        let d1 ← lift (UScalar.hcast .I64 i3)
        if fl = 1#usize then do
          let frac ← d1 * 10#i64
          let i4 ← whole * 100#i64
          let i5 ← i4 + frac
          ok (some i5)
        else do
          let i4 ← i2 + 1#usize
          let b2 ← Slice.index_usize bytes i4
          if b2 < 48#u8 then ok none
          else if b2 > 57#u8 then ok none
          else do
            let i5 ← b2 - 48#u8
            let d2 ← lift (UScalar.hcast .I64 i5)
            let i6 ← d1 * 10#i64
            let frac ← i6 + d2
            let i7 ← whole * 100#i64
            let i8 ← i7 + frac
            ok (some i8)) ⦃ res => ∀ c : Std.I64, res = some c → 0 ≤ c.val ⦄ := by
  have hfl_ge1 : 1 ≤ fl.val := by rcases hfl_ok with rfl | rfl <;> decide
  rw [r_idx_eq bytes i2 (by omega), bind_ok]
  set b1 := bytes.val[i2.val]'(by omega)
  by_cases hb1l : b1 < 48#u8; · simp [hb1l]
  simp only [hb1l, ↓reduceIte]
  by_cases hb1h : b1 > 57#u8; · simp [hb1h]
  simp only [hb1h, ↓reduceIte]
  have hb1_lo : 48 ≤ b1.val := by scalar_tac
  have hb1_hi : b1.val ≤ 57 := by scalar_tac
  obtain ⟨i3, hi3_eq, hi3_val⟩ := r_u8_sub_eq b1 48#u8 hb1_lo
  rw [hi3_eq, bind_ok]; simp only [lift, bind_ok]
  have h48v : (48#u8 : Std.U8).val = 48 := by decide
  have hd1_val : (UScalar.hcast .I64 i3).val = (b1.val - 48 : Int) := by
    rw [r_hcast_i64_val i3, hi3_val, h48v]; omega
  have hI64max : Std.I64.max = 9223372036854775807 := by simp [Std.I64.max, Std.I64.numBits]
  have hI64min : Std.I64.min = -9223372036854775808 := by simp [Std.I64.min, Std.I64.numBits]
  have h10v : (10#i64 : Std.I64).val = 10 := by decide
  have h100v : (100#i64 : Std.I64).val = 100 := by decide
  rcases hfl_ok with rfl | rfl
  · simp only [↓reduceIte]
    obtain ⟨frac, hfe, hfv⟩ := r_i64_mul_eq (UScalar.hcast .I64 i3) 10#i64 (by rw [h10v]; omega) (by rw [h10v]; omega)
    rw [hfe, bind_ok]
    obtain ⟨i4, hi4e, hi4v⟩ := r_i64_mul_eq whole 100#i64 (by rw [h100v]; omega) (by rw [h100v]; omega)
    rw [hi4e, bind_ok]
    obtain ⟨i5, hi5e, hi5v⟩ := r_i64_add_eq i4 frac (by rw [h10v] at hfv; rw [h100v] at hi4v; omega) (by rw [h10v] at hfv; rw [h100v] at hi4v; omega)
    rw [hi5e, bind_ok, WP.spec_ok]
    intro c hc; cases hc; rw [h10v] at hfv; rw [h100v] at hi4v; omega
  · have hne : ¬ (2#usize = 1#usize) := by decide
    have h2v : (2#usize : Std.Usize).val = 2 := by decide
    have h1v : (1#usize : Std.Usize).val = 1 := by decide
    simp only [hne, ↓reduceIte]
    obtain ⟨i4, hi4e, hi4v⟩ := r_uadd_eq i2 1#usize (by scalar_tac)
    rw [h1v] at hi4v
    rw [h2v] at hi2_b
    rw [hi4e, bind_ok, r_idx_eq bytes i4 (by omega), bind_ok]
    set b2 := bytes.val[i4.val]'(by omega)
    by_cases hb2l : b2 < 48#u8; · simp [b2, hb2l]
    simp only [hb2l, ↓reduceIte]
    by_cases hb2h : b2 > 57#u8; · simp [b2, hb2h]
    simp only [hb2h, ↓reduceIte]
    have hb2_lo : 48 ≤ b2.val := by scalar_tac
    have hb2_hi : b2.val ≤ 57 := by scalar_tac
    obtain ⟨i5, hi5e, hi5v⟩ := r_u8_sub_eq b2 48#u8 hb2_lo
    rw [hi5e, bind_ok]
    have hd2_val : (UScalar.hcast .I64 i5).val = (b2.val - 48 : Int) := by
      rw [r_hcast_i64_val i5, hi5v, h48v]; omega
    obtain ⟨i6, hi6e, hi6v⟩ := r_i64_mul_eq (UScalar.hcast .I64 i3) 10#i64 (by rw [h10v]; omega) (by rw [h10v]; omega)
    rw [hi6e, bind_ok]
    obtain ⟨frac, hfe, hfv⟩ := r_i64_add_eq i6 (UScalar.hcast .I64 i5) (by rw [h10v] at hi6v; omega) (by rw [h10v] at hi6v; omega)
    rw [hfe, bind_ok]
    obtain ⟨i7, hi7e, hi7v⟩ := r_i64_mul_eq whole 100#i64 (by rw [h100v]; omega) (by rw [h100v]; omega)
    rw [hi7e, bind_ok]
    obtain ⟨i8, hi8e, hi8v⟩ := r_i64_add_eq i7 frac (by rw [h10v] at hi6v; rw [h100v] at hi7v; omega) (by rw [h10v] at hi6v; rw [h100v] at hi7v; omega)
    rw [hi8e, bind_ok, WP.spec_ok]
    intro c hc; cases hc; rw [h10v] at hi6v; rw [h100v] at hi7v; omega

/-- `parse_eur_cents` is total (no panic, OOB, or overflow) for all byte slices and always returns a non-negative amount. -/
theorem parse_eur_cents_total_and_nonneg (bytes : Slice Std.U8) :
    ∃ res : Option Std.I64,
      verified_rules.parse_eur_cents bytes = ok res ∧
        ∀ c : Std.I64, res = some c → 0 ≤ c.val := by
  have hwp : verified_rules.parse_eur_cents bytes ⦃ res =>
      ∀ c : Std.I64, res = some c → 0 ≤ c.val ⦄ := by
    unfold verified_rules.parse_eur_cents
    by_cases h0 : Slice.len bytes = 0#usize
    · simp [h0]
    · simp only [h0, ↓reduceIte]
      have hlen : (Slice.len bytes).val = bytes.val.length := rfl
      have hl := parse_eur_cents_loop_spec bytes (Slice.len bytes) hlen 0#usize 0#i64 false true
        (by scalar_tac) (by decide) (by decide)
      obtain ⟨⟨i, whole, ov⟩, hl_eq, hi_le, hw0, hwM⟩ := wp_to_exists hl
      dsimp only at hi_le hw0 hwM
      rw [hl_eq]
      rw [bind_ok]
      cases ov with
      | true => simp
      | false =>
        simp
        by_cases hi0 : i = 0#usize
        · simp [hi0, WP.spec_ok]
        rw [ite_eq_right hi0]
        by_cases hilen : i = Slice.len bytes
        · simp only [hilen, ↓reduceIte]
          have hI64max : Std.I64.max = 9223372036854775807 := by simp [Std.I64.max, Std.I64.numBits]
          have hI64min : Std.I64.min = -9223372036854775808 := by simp [Std.I64.min, Std.I64.numBits]
          have h100v : (100#i64 : Std.I64).val = 100 := by decide
          obtain ⟨c, hc_eq, hc_val⟩ := r_i64_mul_eq whole 100#i64 (by rw [h100v]; omega) (by rw [h100v]; omega)
          rw [hc_eq, bind_ok, WP.spec_ok]
          intro c' hc'; cases hc'; rw [h100v] at hc_val; omega
        · simp only [hilen, ↓reduceIte]
          have hi_lt : i.val < bytes.val.length := by scalar_tac
          rw [r_idx_eq bytes i hi_lt, bind_ok]
          by_cases hdot : (bytes.val[i.val]'hi_lt).val = 46
          · simp only [hdot, ↓reduceIte]
            obtain ⟨i2, hi2e, hi2v⟩ := r_uadd_eq i 1#usize (by scalar_tac)
            rw [hi2e, bind_ok]
            obtain ⟨fl, hfle, hflv⟩ := r_usub_eq (Slice.len bytes) i2 (by scalar_tac)
            rw [hfle, bind_ok]
            have h1uv : (1#usize : Std.Usize).val = 1 := by decide
            have h2uv : (2#usize : Std.Usize).val = 2 := by decide
            by_cases hfl1 : fl.val = 1
            · simp only [hfl1, ↓reduceIte]
              have hfl_eq : fl = 1#usize := UScalar.eq_of_val_eq (by omega)
              exact parse_eur_frac_branch bytes whole i2 fl hw0 hwM (Or.inl hfl_eq) (by scalar_tac)
            · simp only [hfl1, ↓reduceIte]
              by_cases hfl2 : fl.val = 2
              · simp only [hfl2, ↓reduceIte]
                have hfl_eq : fl = 2#usize := UScalar.eq_of_val_eq (by omega)
                exact parse_eur_frac_branch bytes whole i2 fl hw0 hwM (Or.inr hfl_eq) (by scalar_tac)
              · simp [hfl2]
          · simp [hdot]
  exact wp_to_exists hwp

/-! ## Ollama loopback URL guard (`is_loopback_ollama_parts`) -/

/-- `is_loopback_ollama_parts` is total and accepts only `scheme = "http"` and exact loopback host lengths. -/
theorem loopback_ollama_parts_spec (scheme host : Slice Std.U8) :
    ∃ r : Bool,
      verified_rules.is_loopback_ollama_parts scheme host = ok r ∧
        (r = true →
          ∃ hl : scheme.val.length = 4,
            (scheme.val[0]'(by omega)).val = 104 ∧
            (scheme.val[1]'(by omega)).val = 116 ∧
            (scheme.val[2]'(by omega)).val = 116 ∧
            (scheme.val[3]'(by omega)).val = 112 ∧
            (host.val.length = 9 ∨ host.val.length = 5 ∨ host.val.length = 3)) := by
  have hwp : verified_rules.is_loopback_ollama_parts scheme host ⦃ r =>
      r = true →
        ∃ hl : scheme.val.length = 4,
          (scheme.val[0]'(by omega)).val = 104 ∧
          (scheme.val[1]'(by omega)).val = 116 ∧
          (scheme.val[2]'(by omega)).val = 116 ∧
          (scheme.val[3]'(by omega)).val = 112 ∧
          (host.val.length = 9 ∨ host.val.length = 5 ∨ host.val.length = 3) ⦄ := by
    unfold verified_rules.is_loopback_ollama_parts
    by_cases hsl : Slice.len scheme != 4#usize; · simp [hsl]
    simp only [hsl, Bool.false_eq_true, ↓reduceIte]
    have hl : scheme.val.length = 4 :=
      congrArg UScalar.val (bne_eq_false_iff_eq.mp (Bool.eq_false_iff.mpr hsl))
    have heq_s : ∀ {i : Std.Usize} {v : Std.U8} (hi : i.val < scheme.val.length),
        ¬ ((scheme.val[i.val]'hi) != v) = true → (scheme.val[i.val]'hi).val = v.val := by
      intro i v hi h; exact congrArg UScalar.val (bne_eq_false_iff_eq.mp (Bool.eq_false_iff.mpr h))
    have hz0 : (0#usize : Std.Usize).val = 0 := by decide
    have hz1 : (1#usize : Std.Usize).val = 1 := by decide
    have hz2 : (2#usize : Std.Usize).val = 2 := by decide
    have hz3 : (3#usize : Std.Usize).val = 3 := by decide
    rw [r_idx_eq scheme 0#usize (by scalar_tac), bind_ok]
    simp only [hz0]
    by_cases hs0 : scheme.val[0]'(by omega) != 104#u8; · simp [hs0]
    have hs0f : (scheme.val[0]'(by omega) != 104#u8) = false := Bool.eq_false_iff.mpr hs0
    rw [hs0f]; simp only [Bool.false_eq_true, ↓reduceIte]
    rw [r_idx_eq scheme 1#usize (by scalar_tac), bind_ok]
    simp only [hz1]
    by_cases hs1 : scheme.val[1]'(by omega) != 116#u8; · simp [hs1]
    have hs1f : (scheme.val[1]'(by omega) != 116#u8) = false := Bool.eq_false_iff.mpr hs1
    rw [hs1f]; simp only [Bool.false_eq_true, ↓reduceIte]
    rw [r_idx_eq scheme 2#usize (by scalar_tac), bind_ok]
    simp only [hz2]
    by_cases hs2 : scheme.val[2]'(by omega) != 116#u8; · simp [hs2]
    have hs2f : (scheme.val[2]'(by omega) != 116#u8) = false := Bool.eq_false_iff.mpr hs2
    rw [hs2f]; simp only [Bool.false_eq_true, ↓reduceIte]
    rw [r_idx_eq scheme 3#usize (by scalar_tac), bind_ok]
    simp only [hz3]
    by_cases hs3 : scheme.val[3]'(by omega) != 112#u8; · simp [hs3]
    have hs3f : (scheme.val[3]'(by omega) != 112#u8) = false := Bool.eq_false_iff.mpr hs3
    rw [hs3f]; simp only [Bool.false_eq_true, ↓reduceIte]
    have hscheme : (scheme.val[0]'(by omega)).val = 104 ∧ (scheme.val[1]'(by omega)).val = 116 ∧
        (scheme.val[2]'(by omega)).val = 116 ∧ (scheme.val[3]'(by omega)).val = 112 :=
      ⟨congrArg UScalar.val (bne_eq_false_iff_eq.mp hs0f),
       congrArg UScalar.val (bne_eq_false_iff_eq.mp hs1f),
       congrArg UScalar.val (bne_eq_false_iff_eq.mp hs2f),
       congrArg UScalar.val (bne_eq_false_iff_eq.mp hs3f)⟩
    have hok_false : ok false ⦃ r =>
        r = true →
          ∃ hl : scheme.val.length = 4,
            (scheme.val[0]'(by omega)).val = 104 ∧
            (scheme.val[1]'(by omega)).val = 116 ∧
            (scheme.val[2]'(by omega)).val = 116 ∧
            (scheme.val[3]'(by omega)).val = 112 ∧
            (host.val.length = 9 ∨ host.val.length = 5 ∨ host.val.length = 3) ⦄ := by
      simp
    by_cases hh9 : Slice.len host = 9#usize
    · simp only [hh9, ↓reduceIte]
      have hhl9 : host.val.length = 9 := congrArg UScalar.val hh9
      simp only [r_idx_eq host 0#usize (by scalar_tac), r_idx_eq host 1#usize (by scalar_tac),
        r_idx_eq host 2#usize (by scalar_tac), r_idx_eq host 3#usize (by scalar_tac),
        r_idx_eq host 4#usize (by scalar_tac), r_idx_eq host 5#usize (by scalar_tac),
        r_idx_eq host 6#usize (by scalar_tac), r_idx_eq host 7#usize (by scalar_tac),
        r_idx_eq host 8#usize (by scalar_tac), bind_ok]
      repeat first | (simp only [bind_ok]) | split | exact hok_false | (simp only [WP.spec_ok]; intro _; exact ⟨hl, hscheme.1, hscheme.2.1, hscheme.2.2.1, hscheme.2.2.2, Or.inl hhl9⟩)
    · simp only [hh9, ↓reduceIte]
      by_cases hh5 : Slice.len host = 5#usize
      · simp only [hh5, ↓reduceIte]
        have hhl5 : host.val.length = 5 := congrArg UScalar.val hh5
        simp only [r_idx_eq host 0#usize (by scalar_tac), r_idx_eq host 1#usize (by scalar_tac),
          r_idx_eq host 2#usize (by scalar_tac), r_idx_eq host 3#usize (by scalar_tac),
          r_idx_eq host 4#usize (by scalar_tac), bind_ok]
        repeat first | split | exact hok_false | (simp only [WP.spec_ok]; intro _; exact ⟨hl, hscheme.1, hscheme.2.1, hscheme.2.2.1, hscheme.2.2.2, Or.inr (Or.inl hhl5)⟩)
      · simp only [hh5, ↓reduceIte]
        by_cases hh3 : Slice.len host = 3#usize
        · simp only [hh3, ↓reduceIte]
          have hhl3 : host.val.length = 3 := congrArg UScalar.val hh3
          simp only [r_idx_eq host 0#usize (by scalar_tac), r_idx_eq host 1#usize (by scalar_tac),
            r_idx_eq host 2#usize (by scalar_tac), bind_ok]
          repeat first | split | exact hok_false | (simp only [WP.spec_ok]; intro _; exact ⟨hl, hscheme.1, hscheme.2.1, hscheme.2.2.1, hscheme.2.2.2, Or.inr (Or.inr hhl3)⟩)
        · simp [hh3]
  exact wp_to_exists hwp

/-- Any non-`http` scheme (or non-4-byte scheme) is always rejected by `is_loopback_ollama_parts`. -/
theorem loopback_ollama_rejects_non_http (scheme host : Slice Std.U8)
    (h : ¬ ∃ hl : scheme.val.length = 4,
      (scheme.val[0]'(by omega)).val = 104 ∧
      (scheme.val[1]'(by omega)).val = 116 ∧
      (scheme.val[2]'(by omega)).val = 116 ∧
      (scheme.val[3]'(by omega)).val = 112) :
    verified_rules.is_loopback_ollama_parts scheme host = ok false := by
  obtain ⟨r, hr_eq, hr_p⟩ := loopback_ollama_parts_spec scheme host
  cases r with
  | false => exact hr_eq
  | true =>
    exfalso
    obtain ⟨hl, h0, h1, h2, h3, _⟩ := hr_p rfl
    exact h ⟨hl, h0, h1, h2, h3⟩

/-! ## CSRF, RBAC, and optimistic locking (`If-Match`) guards -/

/-- Exact specification of `admin_csrf_allowed`. -/
theorem admin_csrf_allowed_spec (has_header has_origin origin_allowed : Bool) :
    verified_rules.admin_csrf_allowed has_header has_origin origin_allowed = ok true ↔
      has_header = true ∧ (has_origin = false ∨ origin_allowed = true) := by
  cases has_header <;> cases has_origin <;> cases origin_allowed <;>
    simp [verified_rules.admin_csrf_allowed]

/-- Exact specification of `member_post_guard_status`. -/
theorem member_post_guard_spec (origin_matches content_type_is_json rate_allowed : Bool) :
    verified_rules.member_post_guard_status origin_matches content_type_is_json rate_allowed
      = ok (if !origin_matches || !content_type_is_json then 403#u16
            else if !rate_allowed then 429#u16
            else 200#u16) := by
  cases origin_matches <;> cases content_type_is_json <;> cases rate_allowed <;>
    simp [verified_rules.member_post_guard_status]

/-- Missing origin or wrong content-type always returns `403` regardless of rate limiter state. -/
theorem member_post_guard_csrf_before_ratelimit
    (origin_matches content_type_is_json rate_allowed : Bool)
    (h : origin_matches = false ∨ content_type_is_json = false) :
    verified_rules.member_post_guard_status origin_matches content_type_is_json rate_allowed
      = ok 403#u16 := by
  cases origin_matches <;> cases content_type_is_json <;> cases rate_allowed <;>
    simp_all [verified_rules.member_post_guard_status]

/-- Exact specification of `effective_is_admin`. -/
theorem effective_is_admin_spec (db_is_admin env_is_admin : Bool) :
    verified_rules.effective_is_admin db_is_admin env_is_admin = ok true ↔
      db_is_admin = true ∨ env_is_admin = true := by
  cases db_is_admin <;> cases env_is_admin <;> simp [verified_rules.effective_is_admin]

/-- Non-admins are always denied role changes with `403`. -/
theorem member_role_change_blocks_non_admin
    (target_email_valid target_role_valid is_self target_is_admin : Bool) :
    verified_rules.member_role_change_status false target_email_valid target_role_valid is_self target_is_admin
      = ok 403#u16 := by
  simp [verified_rules.member_role_change_status]

/-- Admins cannot demote their own account (`400`). -/
theorem member_role_change_blocks_self_demotion
    (target_email_valid target_role_valid : Bool) :
    verified_rules.member_role_change_status true target_email_valid target_role_valid true false
      = ok 400#u16 := by
  cases target_email_valid <;> cases target_role_valid <;>
    simp [verified_rules.member_role_change_status]

/-- Role changes proceed (`200`) iff actor is admin, target inputs are valid, and not self-demotion. -/
theorem member_role_change_allows_iff
    (actor_is_admin target_email_valid target_role_valid is_self target_is_admin : Bool) :
    verified_rules.member_role_change_status actor_is_admin target_email_valid target_role_valid is_self target_is_admin
      = ok 200#u16 ↔
      actor_is_admin = true ∧ target_email_valid = true ∧ target_role_valid = true ∧
        (is_self = true → target_is_admin = true) := by
  cases actor_is_admin <;> cases target_email_valid <;> cases target_role_valid <;>
    cases is_self <;> cases target_is_admin <;> simp [verified_rules.member_role_change_status]

/-- Optimistic locking (`If-Match`) allows mutations iff omitted or matching current catalog version. -/
theorem if_match_allows_spec (has_expected matches_current : Bool) :
    verified_rules.if_match_allows has_expected matches_current = ok true ↔
      has_expected = false ∨ matches_current = true := by
  cases has_expected <;> cases matches_current <;> simp [verified_rules.if_match_allows]

/-! ## Member directory pagination (`directory_pagination`) -/

/-- `directory_pagination` is total for ALL `i64` inputs (no div-by-zero, no overflow) with `1 ≤ page ≤ pages` and `0 ≤ offset`. -/
theorem directory_pagination_spec (total requested_page page_size : Std.I64) :
    ∃ (pages page offset : Std.I64),
      verified_rules.directory_pagination total requested_page page_size = ok (pages, page, offset) ∧
        1 ≤ pages.val ∧
        1 ≤ page.val ∧
        page.val ≤ pages.val ∧
        0 ≤ offset.val ∧
        (total.val > 0 → page_size.val > 0 →
          offset.val = (page.val - 1) * page_size.val ∧ offset.val < total.val) := by
  have hwp : verified_rules.directory_pagination total requested_page page_size ⦃ res =>
      1 ≤ res.1.val ∧ 1 ≤ res.2.1.val ∧ res.2.1.val ≤ res.1.val ∧ 0 ≤ res.2.2.val ∧
      (total.val > 0 → page_size.val > 0 →
        res.2.2.val = (res.2.1.val - 1) * page_size.val ∧ res.2.2.val < total.val) ⦄ := by
    unfold verified_rules.directory_pagination
    let safe_size : Std.I64 := if page_size > 0#i64 then page_size else 1#i64
    let safe_total : Std.I64 := if total > 0#i64 then total else 0#i64
    have hss : 1 ≤ safe_size.val := by
      dsimp only [safe_size]; by_cases h : page_size > 0#i64; simp [h]; scalar_tac; simp [h]
    have hst : 0 ≤ safe_total.val := by
      dsimp only [safe_total]; by_cases h : total > 0#i64; simp [h]; scalar_tac; simp [h]
    have hss_eq : (if page_size > 0#i64 then ok page_size else ok 1#i64) = ok safe_size := by
      dsimp only [safe_size]; split <;> rfl
    have hst_eq : (if total > 0#i64 then ok total else ok 0#i64) = ok safe_total := by
      dsimp only [safe_total]; split <;> rfl
    rw [hss_eq, bind_ok, hst_eq, bind_ok]
    by_cases hzt : safe_total = 0#i64
    · simp only [hzt, ↓reduceIte, bind_ok]
      have hpage_eq : (if requested_page < 1#i64 then ok 1#i64
        else if requested_page > 1#i64 then ok 1#i64 else ok requested_page) = ok 1#i64 := by
        by_cases h1 : requested_page < 1#i64
        · simp [h1]
        · simp only [h1, ↓reduceIte]
          by_cases h2 : requested_page > 1#i64
          · simp [h2]
          · simp only [h2, ↓reduceIte]; congr 1; scalar_tac
      rw [hpage_eq, bind_ok]
      obtain ⟨z, hz_eq, hz_val⟩ := r_i64_sub_eq 1#i64 1#i64 (by scalar_tac) (by scalar_tac)
      rw [hz_eq, bind_ok]
      have h1i : (1#i64 : Std.I64).val = 1 := by decide
      obtain ⟨o, ho_eq, ho_val⟩ := r_i64_mul_eq z safe_size (by rw [hz_val, h1i]; simp; scalar_tac) (by rw [hz_val, h1i]; simp; scalar_tac)
      rw [ho_eq, bind_ok, WP.spec_ok]
      have hzv : z.val = 0 := by rw [hz_val, h1i]; omega
      have hov : o.val = 0 := by rw [ho_val, hzv]; simp
      refine ⟨by simp, by simp, by simp, by dsimp only; omega, ?_⟩
      intro ht _; exfalso
      have : safe_total.val = 0 := by rw [hzt]; decide
      dsimp only [safe_total] at this
      by_cases h : total > 0#i64 <;> simp_all
    · simp only [hzt, ↓reduceIte, lift, bind_ok]
      have hst_pos : 1 ≤ safe_total.val := by scalar_tac
      have h1i128 : (1#i128 : Std.I128).val = 1 := by decide
      have hc_t : (IScalar.cast .I128 safe_total).val = safe_total.val := by
        have h := IScalar.cast_inBounds_spec .I128 safe_total (by scalar_tac)
        rw [lift] at h; exact (WP.spec_ok (IScalar.cast .I128 safe_total)).mp h
      have hc_s : (IScalar.cast .I128 safe_size).val = safe_size.val := by
        have h := IScalar.cast_inBounds_spec .I128 safe_size (by scalar_tac)
        rw [lift] at h; exact (WP.spec_ok (IScalar.cast .I128 safe_size)).mp h
      obtain ⟨n, hn_eq, hn_val⟩ := r_i128_sub_eq (IScalar.cast .I128 safe_total) 1#i128
        (by scalar_tac) (by scalar_tac)
      rw [hn_eq, bind_ok]
      obtain ⟨q, hq_eq, hq_val⟩ := r_i128_div_eq n (IScalar.cast .I128 safe_size)
        (by omega) (by rw [hc_s]; omega)
      rw [hq_eq, bind_ok]
      have hq_nonneg : 0 ≤ q.val := by
        rw [hq_val, hn_val, hc_t, hc_s, h1i128]; exact Int.tdiv_nonneg (by omega) (by omega)
      have hq_le : q.val ≤ safe_total.val - 1 := by
        rw [hq_val, hn_val, hc_t, hc_s, h1i128, Int.tdiv_eq_ediv_of_nonneg (by omega)]
        exact Int.ediv_le_self safe_size.val (by omega)
      obtain ⟨p128, hp128_eq, hp128_val⟩ := r_i128_add_eq q 1#i128 (by rw [h1i128]; scalar_tac) (by rw [h1i128]; scalar_tac)
      rw [hp128_eq, bind_ok, bind_ok]
      let pages : Std.I64 := IScalar.cast .I64 p128
      have hpages_val : pages.val = q.val + 1 := by
        have h := IScalar.cast_inBounds_spec .I64 p128 (by rw [hp128_val, h1i128]; scalar_tac)
        rw [lift] at h; rw [(WP.spec_ok (IScalar.cast .I64 p128)).mp h, hp128_val, h1i128]
      have hmul_bound : (pages.val - 1) * safe_size.val ≤ safe_total.val - 1 := by
        rw [hpages_val, show q.val + 1 - 1 = q.val by omega, hq_val, hn_val, hc_t, hc_s, h1i128,
          Int.tdiv_eq_ediv_of_nonneg (by omega)]
        exact Int.ediv_mul_le (safe_total.val - 1) (by omega)
      let page : Std.I64 :=
        if requested_page < 1#i64 then 1#i64
        else if requested_page > pages then pages
        else requested_page
      have hpage_eq : (if requested_page < 1#i64 then ok 1#i64
        else if requested_page > pages then ok pages else ok requested_page) = ok page := by
        dsimp only [page]; split <;> try rfl
        split <;> rfl
      rw [hpage_eq, bind_ok]
      have hpage_lo : 1 ≤ page.val := by
        dsimp only [page]; by_cases h1 : requested_page < 1#i64
        · simp [h1]
        · simp only [h1, ↓reduceIte]; by_cases h2 : requested_page > pages
          · simp [h2]; omega
          · simp [h2]; scalar_tac
      have hpage_hi : page.val ≤ pages.val := by
        dsimp only [page]; by_cases h1 : requested_page < 1#i64
        · simp [h1]; omega
        · simp only [h1, ↓reduceIte]; by_cases h2 : requested_page > pages
          · simp [h2]
          · simp [h2]; scalar_tac
      obtain ⟨pm, hpm_eq, hpm_val⟩ := r_i64_sub_eq page 1#i64 (by scalar_tac) (by scalar_tac)
      rw [hpm_eq, bind_ok]
      have h1i64 : (1#i64 : Std.I64).val = 1 := by decide
      have hpm_mul_le : pm.val * safe_size.val ≤ safe_total.val - 1 := by
        have := Int.mul_le_mul_of_nonneg_right (show pm.val ≤ pages.val - 1 by omega) (show 0 ≤ safe_size.val by omega)
        omega
      have hpm_mul_nn : 0 ≤ pm.val * safe_size.val := Int.mul_nonneg (by rw [hpm_val, h1i64]; omega) (by omega)
      obtain ⟨o, ho_eq, ho_val⟩ := r_i64_mul_eq pm safe_size (by scalar_tac) (by scalar_tac)
      rw [ho_eq, bind_ok, WP.spec_ok]
      refine ⟨show 1 ≤ pages.val by omega, hpage_lo, hpage_hi, by dsimp only; omega, ?_⟩
      intro ht hs
      have hs_eq : safe_size.val = page_size.val := by
        have hgt : page_size > 0#i64 := by scalar_tac
        dsimp only [safe_size]
        rw [ite_eq_left hgt]
      have ht_eq : safe_total.val = total.val := by
        have hgt : total > 0#i64 := by scalar_tac
        dsimp only [safe_total]
        rw [ite_eq_left hgt]
      exact ⟨by dsimp only; rw [ho_val, hpm_val, h1i64, hs_eq], by dsimp only; omega⟩
  obtain ⟨⟨pages, page, offset⟩, heq, hp⟩ := wp_to_exists hwp
  exact ⟨pages, page, offset, heq, hp⟩

end GantClubAeneas.RulesProofs
