/-
  Direct machine-checked proofs for email local-part, DNS label, and TLD validators
  extracted from `backend/src/verified_rules.rs` by Charon + Aeneas.
-/
import Aeneas
import GantClubAeneas.VerifiedRules
import GantClubAeneas.PathAndKeyProofs

open Aeneas Aeneas.Std Result gantclub_verified_rules GantClubAeneas.PathAndKeyProofs

namespace GantClubAeneas.EmailProofs

def isEmailLocalCharB (b : Std.U8) : Prop :=
  isAlnumB b ∨ b.val = 95 ∨ b.val = 43 ∨ b.val = 39 ∨ b.val = 45 ∨ b.val = 46

def isEmailLabelCharB (b : Std.U8) : Prop :=
  isAlnumB b ∨ b.val = 45

/-! ## Email local-part validator (`is_valid_email_local_bytes`) -/

private theorem email_local_loop_spec
    (bytes : Slice Std.U8) (len : Std.Usize) (hlen : len.val = bytes.val.length)
    (i : Std.Usize) (prev_dot ok1 : Bool) (hi : i.val ≤ len.val)
    (hc0 : ok1 = true → ∀ j (hj : j < bytes.val.length), j < i.val → isEmailLocalCharB (bytes.val[j]'hj))
    (hnd0 : ok1 = true → ∀ j (hj : j + 1 < bytes.val.length), j + 1 < i.val →
      ¬ ((bytes.val[j]'(by omega)).val = 46 ∧ (bytes.val[j + 1]'hj).val = 46))
    (hpd0 : ok1 = true → prev_dot = false →
      ∀ j (hj : j < bytes.val.length), j + 1 = i.val → (bytes.val[j]'hj).val ≠ 46) :
    verified_rules.is_valid_email_local_bytes_loop bytes len i prev_dot ok1 ⦃ r =>
      r = true →
        (∀ j (hj : j < bytes.val.length), isEmailLocalCharB (bytes.val[j]'hj)) ∧
        (∀ j (hj : j + 1 < bytes.val.length),
          ¬ ((bytes.val[j]'(by omega)).val = 46 ∧ (bytes.val[j + 1]'hj).val = 46)) ⦄ := by
  unfold verified_rules.is_valid_email_local_bytes_loop
  apply loop.spec_decr_nat
    (fun (s : Std.Usize × Bool × Bool) => (len.val - s.1.val) + if s.2.2 then 1 else 0)
    (fun (s : Std.Usize × Bool × Bool) => s.1.val ≤ len.val ∧
      (s.2.2 = true → ∀ j (hj : j < bytes.val.length), j < s.1.val → isEmailLocalCharB (bytes.val[j]'hj)) ∧
      (s.2.2 = true → ∀ j (hj : j + 1 < bytes.val.length), j + 1 < s.1.val →
        ¬ ((bytes.val[j]'(by omega)).val = 46 ∧ (bytes.val[j + 1]'hj).val = 46)) ∧
      (s.2.2 = true → s.2.1 = false →
        ∀ j (hj : j < bytes.val.length), j + 1 = s.1.val → (bytes.val[j]'hj).val ≠ 46))
  · intro ⟨i1, pd, ok_cur⟩ ⟨hi1, hc, hnd, hpd⟩
    dsimp only at hi1 hc hnd hpd
    unfold verified_rules.is_valid_email_local_bytes_loop.body
    by_cases hlt : i1 < len
    · simp only [hlt, ↓reduceIte]
      have hi1_lt : i1.val < len.val := by scalar_tac
      have hi_bl : i1.val < bytes.val.length := by omega
      cases ok_cur with
      | false => simp
      | true =>
        simp only [↓reduceIte]
        rw [idx_eq bytes i1 hi_bl, bind_ok]
        set b := bytes.val[i1.val]'hi_bl
        by_cases hdot : b = 46#u8
        · simp only [hdot, ↓reduceIte]
          cases pd with
          | true =>
            simp only [↓reduceIte, WP.spec_ok]
            exact ⟨⟨hi1, by simp, by simp, by simp⟩, by simp⟩
          | false =>
            simp only [Bool.false_eq_true, ↓reduceIte]
            obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
            rw [hi2e, bind_ok, WP.spec_ok]
            have hbv : b.val = 46 := by rw [hdot]; decide
            refine ⟨⟨by simp; omega, ?_, ?_, by simp⟩, by simp; omega⟩
            · intro _ j hj hjlt2; dsimp only at hjlt2
              by_cases hjlt : j < i1.val
              · exact hc rfl j hj hjlt
              · have : j = i1.val := by omega
                subst this; exact Or.inr (Or.inr (Or.inr (Or.inr (Or.inr hbv))))
            · intro _ j hj hjlt2; dsimp only at hjlt2
              by_cases hjlt : j + 1 < i1.val
              · exact hnd rfl j hj hjlt
              · have hjeq : j + 1 = i1.val := by omega
                intro ⟨h1, _⟩; exact hpd rfl rfl j (by omega) hjeq h1
        · simp only [hdot, ↓reduceIte]
          have hbv_ne : b.val ≠ 46 := fun h => hdot (UScalar.eq_of_val_eq h)
          have hpost : ∀ (hch : isEmailLocalCharB b) (i2 : Std.Usize), i2.val = i1.val + 1 →
              ((i2.val ≤ len.val ∧
                (true = true → ∀ j (hj : j < bytes.val.length), j < i2.val → isEmailLocalCharB (bytes.val[j]'hj)) ∧
                (true = true → ∀ j (hj : j + 1 < bytes.val.length), j + 1 < i2.val →
                  ¬ ((bytes.val[j]'(by omega)).val = 46 ∧ (bytes.val[j + 1]'hj).val = 46)) ∧
                (true = true → false = false →
                  ∀ j (hj : j < bytes.val.length), j + 1 = i2.val → (bytes.val[j]'hj).val ≠ 46)) ∧
              len.val - i2.val + (if true = true then 1 else 0) <
                len.val - i1.val + (if true = true then 1 else 0)) := by
            intro hch i2 hi2v
            refine ⟨⟨by omega, ?_, ?_, ?_⟩, by simp; omega⟩
            · intro _ j hj hjlt2
              by_cases hjlt : j < i1.val
              · exact hc rfl j hj hjlt
              · have : j = i1.val := by omega
                subst this; exact hch
            · intro _ j hj hjlt2
              by_cases hjlt : j + 1 < i1.val
              · exact hnd rfl j hj hjlt
              · have hjeq : j + 1 = i1.val := by omega
                intro ⟨_, h2⟩
                have : (bytes.val[j + 1]'hj).val = b.val := by simp [hjeq, b]
                omega
            · intro _ _ j hj hjeq
              have hji : j = i1.val := by omega
              subst hji; simpa [b] using hbv_ne
          obtain ⟨ra, hra, hpa⟩ := wp_to_exists (is_ascii_alnum_spec b)
          rw [hra, bind_ok]
          cases ra with
          | true =>
            simp only [↓reduceIte]
            obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
            rw [hi2e, bind_ok, WP.spec_ok]
            exact hpost (Or.inl (hpa.mp rfl)) i2 hi2v
          | false =>
            simp only [Bool.false_eq_true, ↓reduceIte]
            by_cases h95 : b = 95#u8
            · rw [ite_eq_left h95]
              obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
              rw [hi2e, bind_ok, WP.spec_ok]
              exact hpost (Or.inr (Or.inl (by rw [h95]; decide))) i2 hi2v
            · rw [ite_eq_right h95]
              by_cases h43 : b = 43#u8
              · rw [ite_eq_left h43]
                obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
                rw [hi2e, bind_ok, WP.spec_ok]
                exact hpost (Or.inr (Or.inr (Or.inl (by rw [h43]; decide)))) i2 hi2v
              · rw [ite_eq_right h43]
                by_cases h39 : b = 39#u8
                · rw [ite_eq_left h39]
                  obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
                  rw [hi2e, bind_ok, WP.spec_ok]
                  exact hpost (Or.inr (Or.inr (Or.inr (Or.inl (by rw [h39]; decide))))) i2 hi2v
                · rw [ite_eq_right h39]
                  by_cases h45 : b = 45#u8
                  · rw [ite_eq_left h45]
                    obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
                    rw [hi2e, bind_ok, WP.spec_ok]
                    exact hpost (Or.inr (Or.inr (Or.inr (Or.inr (Or.inl (by rw [h45]; decide)))))) i2 hi2v
                  · rw [ite_eq_right h45, WP.spec_ok]
                    exact ⟨⟨hi1, by simp, by simp, by simp⟩, by simp⟩
    · simp only [hlt, ↓reduceIte, WP.spec_ok]
      have hieq : i1.val = bytes.val.length := by scalar_tac
      intro hok
      exact ⟨fun j hj => hc hok j hj (by omega), fun j hj => hnd hok j hj (by omega)⟩
  · exact ⟨hi, hc0, hnd0, hpd0⟩

/-- `is_valid_email_local_bytes` is total and guarantees `1..=64` bytes, no leading/trailing/double dots, and no CRLF/space/NUL. -/
theorem email_local_spec (bytes : Slice Std.U8) :
    ∃ r : Bool,
      verified_rules.is_valid_email_local_bytes bytes = ok r ∧
        (r = true →
          ∃ hp : 0 < bytes.val.length,
            bytes.val.length ≤ 64 ∧
            (bytes.val[0]'(by omega)).val ≠ 46 ∧
            (bytes.val[bytes.val.length - 1]'(by omega)).val ≠ 46 ∧
            (∀ j (hj : j < bytes.val.length),
              let b := bytes.val[j]'hj
              isEmailLocalCharB b ∧ b.val ≠ 13 ∧ b.val ≠ 10 ∧ b.val ≠ 32 ∧ b.val ≠ 0) ∧
            (∀ j (hj : j + 1 < bytes.val.length),
              ¬ ((bytes.val[j]'(by omega)).val = 46 ∧ (bytes.val[j + 1]'hj).val = 46))) := by
  have hwp : verified_rules.is_valid_email_local_bytes bytes ⦃ r =>
      r = true →
        ∃ hp : 0 < bytes.val.length,
          bytes.val.length ≤ 64 ∧
          (bytes.val[0]'(by omega)).val ≠ 46 ∧
          (bytes.val[bytes.val.length - 1]'(by omega)).val ≠ 46 ∧
          (∀ j (hj : j < bytes.val.length),
            let b := bytes.val[j]'hj
            isEmailLocalCharB b ∧ b.val ≠ 13 ∧ b.val ≠ 10 ∧ b.val ≠ 32 ∧ b.val ≠ 0) ∧
          (∀ j (hj : j + 1 < bytes.val.length),
            ¬ ((bytes.val[j]'(by omega)).val = 46 ∧ (bytes.val[j + 1]'hj).val = 46)) ⦄ := by
    unfold verified_rules.is_valid_email_local_bytes
    by_cases h0 : Slice.len bytes = 0#usize
    · simp [h0]
    · simp only [h0, ↓reduceIte]
      by_cases h64 : Slice.len bytes > 64#usize
      · simp [h64]
      · simp only [h64, ↓reduceIte]
        have hpos : 0 < bytes.val.length := by scalar_tac
        have hle64 : bytes.val.length ≤ 64 := by scalar_tac
        have h0lt : (0#usize).val < bytes.val.length := by scalar_tac
        have h0z : (0#usize).val = 0 := by decide
        rw [idx_eq bytes 0#usize h0lt, bind_ok]
        set b0 := bytes.val[(0#usize).val]'h0lt
        by_cases hd0 : b0 = 46#u8
        · rw [ite_eq_left hd0]; simp
        · rw [ite_eq_right hd0]
          obtain ⟨il, hile, hilv⟩ := usize_sub_eq (Slice.len bytes) 1#usize (by scalar_tac)
          have hilt : il.val < bytes.val.length := by scalar_tac
          have hil_eq : il.val = bytes.val.length - 1 := by scalar_tac
          rw [hile, bind_ok, idx_eq bytes il hilt, bind_ok]
          set bl := bytes.val[il.val]'hilt
          by_cases hdl : bl = 46#u8
          · rw [ite_eq_left hdl]; simp
          · rw [ite_eq_right hdl]
            have hlen : (Slice.len bytes).val = bytes.val.length := rfl
            have hl := email_local_loop_spec bytes (Slice.len bytes) hlen 0#usize false true
              (by scalar_tac) (by intro _ j _ hj; simp at hj) (by intro _ j _ hj; simp at hj)
              (by intro _ _ j _ hp; simp at hp)
            obtain ⟨r, hr_eq, hr_p⟩ := wp_to_exists hl
            rw [hr_eq, WP.spec_ok]
            intro hr
            obtain ⟨hc, hnd⟩ := hr_p hr
            refine ⟨hpos, hle64,
              fun h => hd0 (UScalar.eq_of_val_eq (by simpa [b0, h0z] using h)),
              fun h => hdl (UScalar.eq_of_val_eq (by simpa [bl, hil_eq] using h)), ?_, hnd⟩
            intro j hj
            have hch := hc j hj
            refine ⟨hch, ?_⟩
            unfold isEmailLocalCharB isAlnumB isAlphaB isLowerB isUpperB isDigitB at hch
            omega
  exact wp_to_exists hwp

/-! ## Email DNS label validator (`is_valid_email_label_bytes`) -/

private theorem email_label_loop_spec
    (bytes : Slice Std.U8) (len : Std.Usize) (hlen : len.val = bytes.val.length)
    (i : Std.Usize) (ok1 : Bool) (hi : i.val ≤ len.val)
    (hc0 : ok1 = true → ∀ j (hj : j < bytes.val.length), j < i.val → isEmailLabelCharB (bytes.val[j]'hj)) :
    verified_rules.is_valid_email_label_bytes_loop bytes len i ok1 ⦃ r =>
      r = true → ∀ j (hj : j < bytes.val.length), isEmailLabelCharB (bytes.val[j]'hj) ⦄ := by
  unfold verified_rules.is_valid_email_label_bytes_loop
  apply loop.spec_decr_nat
    (fun (s : Std.Usize × Bool) => (len.val - s.1.val) + if s.2 then 1 else 0)
    (fun (s : Std.Usize × Bool) => s.1.val ≤ len.val ∧
      (s.2 = true → ∀ j (hj : j < bytes.val.length), j < s.1.val → isEmailLabelCharB (bytes.val[j]'hj)))
  · intro ⟨i1, ok_cur⟩ ⟨hi1, hc⟩
    dsimp only at hi1 hc
    unfold verified_rules.is_valid_email_label_bytes_loop.body
    by_cases hlt : i1 < len
    · simp only [hlt, ↓reduceIte]
      have hi1_lt : i1.val < len.val := by scalar_tac
      have hi_bl : i1.val < bytes.val.length := by omega
      cases ok_cur with
      | false => simp
      | true =>
        simp only [↓reduceIte]
        rw [idx_eq bytes i1 hi_bl, bind_ok]
        set b := bytes.val[i1.val]'hi_bl
        obtain ⟨ra, hra, hpa⟩ := wp_to_exists (is_ascii_alnum_spec b)
        rw [hra, bind_ok]
        cases ra with
        | true =>
          simp only [↓reduceIte]
          obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
          rw [hi2e, bind_ok, WP.spec_ok]
          refine ⟨⟨by simp; omega, ?_⟩, by simp; omega⟩
          intro _ j hj hjlt2; dsimp only at hjlt2
          by_cases hjlt : j < i1.val
          · exact hc rfl j hj hjlt
          · have : j = i1.val := by omega
            subst this; exact Or.inl (hpa.mp rfl)
        | false =>
          simp only [Bool.false_eq_true, ↓reduceIte]
          by_cases h45 : b = 45#u8
          · simp only [h45, ↓reduceIte]
            obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
            rw [hi2e, bind_ok, WP.spec_ok]
            refine ⟨⟨by simp; omega, ?_⟩, by simp; omega⟩
            intro _ j hj hjlt2; dsimp only at hjlt2
            by_cases hjlt : j < i1.val
            · exact hc rfl j hj hjlt
            · have : j = i1.val := by omega
              subst this
              have hbv : b.val = 45 := by rw [h45]; decide
              exact Or.inr (by simpa [b] using hbv)
          · simp only [h45, ↓reduceIte, WP.spec_ok]
            exact ⟨⟨hi1, by simp⟩, by simp⟩
    · simp only [hlt, ↓reduceIte, WP.spec_ok]
      have hieq : i1.val = bytes.val.length := by scalar_tac
      intro hok j hj; exact hc hok j hj (by omega)
  · exact ⟨hi, hc0⟩

/-- `is_valid_email_label_bytes` is total and enforces `1..=63` bytes, alnum edges, and no CRLF/space/NUL. -/
theorem email_label_spec (bytes : Slice Std.U8) :
    ∃ r : Bool,
      verified_rules.is_valid_email_label_bytes bytes = ok r ∧
        (r = true →
          ∃ hp : 0 < bytes.val.length,
            bytes.val.length ≤ 63 ∧
            isAlnumB (bytes.val[0]'(by omega)) ∧
            isAlnumB (bytes.val[bytes.val.length - 1]'(by omega)) ∧
            (∀ j (hj : j < bytes.val.length),
              let b := bytes.val[j]'hj
              isEmailLabelCharB b ∧ b.val ≠ 13 ∧ b.val ≠ 10 ∧ b.val ≠ 32 ∧ b.val ≠ 0)) := by
  have hwp : verified_rules.is_valid_email_label_bytes bytes ⦃ r =>
      r = true →
        ∃ hp : 0 < bytes.val.length,
          bytes.val.length ≤ 63 ∧
          isAlnumB (bytes.val[0]'(by omega)) ∧
          isAlnumB (bytes.val[bytes.val.length - 1]'(by omega)) ∧
          (∀ j (hj : j < bytes.val.length),
            let b := bytes.val[j]'hj
            isEmailLabelCharB b ∧ b.val ≠ 13 ∧ b.val ≠ 10 ∧ b.val ≠ 32 ∧ b.val ≠ 0) ⦄ := by
    unfold verified_rules.is_valid_email_label_bytes
    by_cases h0 : Slice.len bytes = 0#usize
    · simp [h0]
    · simp only [h0, ↓reduceIte]
      by_cases h63 : Slice.len bytes > 63#usize
      · simp [h63]
      · simp only [h63, ↓reduceIte]
        have hpos : 0 < bytes.val.length := by scalar_tac
        have hle63 : bytes.val.length ≤ 63 := by scalar_tac
        have h0lt : (0#usize).val < bytes.val.length := by scalar_tac
        have h0z : (0#usize).val = 0 := by decide
        rw [idx_eq bytes 0#usize h0lt, bind_ok]
        obtain ⟨r0, hr0e, hr0p⟩ := wp_to_exists (is_ascii_alnum_spec (bytes.val[(0#usize).val]'h0lt))
        rw [hr0e, bind_ok]
        cases r0 with
        | false => simp
        | true =>
          simp only [↓reduceIte]
          obtain ⟨il, hile, hilv⟩ := usize_sub_eq (Slice.len bytes) 1#usize (by scalar_tac)
          have hilt : il.val < bytes.val.length := by scalar_tac
          have hil_eq : il.val = bytes.val.length - 1 := by scalar_tac
          rw [hile, bind_ok, idx_eq bytes il hilt, bind_ok]
          obtain ⟨rl, hrle, hrlp⟩ := wp_to_exists (is_ascii_alnum_spec (bytes.val[il.val]'hilt))
          rw [hrle, bind_ok]
          cases rl with
          | false => simp
          | true =>
            simp only [↓reduceIte]
            have hlen : (Slice.len bytes).val = bytes.val.length := rfl
            have hl := email_label_loop_spec bytes (Slice.len bytes) hlen 0#usize true
              (by scalar_tac) (by intro _ j _ hj; simp at hj)
            obtain ⟨r, hr_eq, hr_p⟩ := wp_to_exists hl
            rw [hr_eq, WP.spec_ok]
            intro hr
            refine ⟨hpos, hle63, by simpa [h0z] using hr0p.mp rfl, by simpa [hil_eq] using hrlp.mp rfl, ?_⟩
            intro j hj
            have hch := hr_p hr j hj
            refine ⟨hch, ?_⟩
            unfold isEmailLabelCharB isAlnumB isAlphaB isLowerB isUpperB isDigitB at hch
            omega
  exact wp_to_exists hwp

/-! ## Email TLD validator (`is_valid_email_tld_bytes`) -/

private theorem has_punycode_prefix_spec (bytes : Slice Std.U8) :
    verified_rules.has_punycode_prefix bytes ⦃ r =>
      r = true →
        ∃ hgt : 4 < bytes.val.length,
          ((bytes.val[0]'(by omega)).val = 120 ∨ (bytes.val[0]'(by omega)).val = 88) ∧
          ((bytes.val[1]'(by omega)).val = 110 ∨ (bytes.val[1]'(by omega)).val = 78) ∧
          (bytes.val[2]'(by omega)).val = 45 ∧
          (bytes.val[3]'(by omega)).val = 45 ⦄ := by
  unfold verified_rules.has_punycode_prefix
  by_cases h4 : Slice.len bytes <= 4#usize
  · simp [h4]
  · simp only [h4, ↓reduceIte]
    have hgt : 4 < bytes.val.length := by scalar_tac
    have h0lt : (0#usize).val < bytes.val.length := by scalar_tac
    have h1lt : (1#usize).val < bytes.val.length := by scalar_tac
    have h2lt : (2#usize).val < bytes.val.length := by scalar_tac
    have h3lt : (3#usize).val < bytes.val.length := by scalar_tac
    rw [idx_eq bytes 0#usize h0lt, bind_ok, idx_eq bytes 1#usize h1lt, bind_ok]
    set b0 := bytes.val[(0#usize).val]'h0lt
    set b1 := bytes.val[(1#usize).val]'h1lt
    have htail : ∀ (hb0 : b0.val = 120 ∨ b0.val = 88) (hb1 : b1.val = 110 ∨ b1.val = 78),
        (do
          let i1 ← Slice.index_usize bytes 2#usize
          if i1 = 45#u8 then do
            let i2 ← Slice.index_usize bytes 3#usize
            ok (decide (i2 = 45#u8))
          else ok false) ⦃ r =>
          r = true → ∃ hgt' : 4 < bytes.val.length,
            ((bytes.val[0]'(by omega)).val = 120 ∨ (bytes.val[0]'(by omega)).val = 88) ∧
            ((bytes.val[1]'(by omega)).val = 110 ∨ (bytes.val[1]'(by omega)).val = 78) ∧
            (bytes.val[2]'(by omega)).val = 45 ∧
            (bytes.val[3]'(by omega)).val = 45 ⦄ := by
      intro hb0 hb1
      rw [idx_eq bytes 2#usize h2lt, bind_ok]
      set b2 := bytes.val[(2#usize).val]'h2lt
      by_cases h2 : b2 = 45#u8
      · simp only [h2, ↓reduceIte]
        rw [idx_eq bytes 3#usize h3lt, bind_ok, WP.spec_ok]
        intro h3
        have hv2 : (bytes.val[2]'(by omega)).val = 45 := by
          have : b2.val = 45 := by rw [h2]; decide
          simpa [b2] using this
        have hv3 : (bytes.val[3]'(by omega)).val = 45 := by
          have : (bytes.val[(3#usize).val]'h3lt).val = 45 := by
            rw [of_decide_eq_true h3]; decide
          simpa using this
        exact ⟨hgt, by simpa [b0] using hb0, by simpa [b1] using hb1, hv2, hv3⟩
      · simp [h2]
    by_cases h0l : b0 = 120#u8
    · rw [ite_eq_left h0l]
      by_cases h1l : b1 = 110#u8
      · rw [ite_eq_left h1l]; exact htail (Or.inl (by rw [h0l]; decide)) (Or.inl (by rw [h1l]; decide))
      · rw [ite_eq_right h1l]
        by_cases h1u : b1 = 78#u8
        · rw [ite_eq_left h1u]; exact htail (Or.inl (by rw [h0l]; decide)) (Or.inr (by rw [h1u]; decide))
        · rw [ite_eq_right h1u]; simp
    · rw [ite_eq_right h0l]
      by_cases h0u : b0 = 88#u8
      · rw [ite_eq_left h0u]
        by_cases h1l : b1 = 110#u8
        · rw [ite_eq_left h1l]; exact htail (Or.inr (by rw [h0u]; decide)) (Or.inl (by rw [h1l]; decide))
        · rw [ite_eq_right h1l]
          by_cases h1u : b1 = 78#u8
          · rw [ite_eq_left h1u]; exact htail (Or.inr (by rw [h0u]; decide)) (Or.inr (by rw [h1u]; decide))
          · rw [ite_eq_right h1u]; simp
      · rw [ite_eq_right h0u]; simp

private theorem email_tld_alpha_loop_spec
    (bytes : Slice Std.U8) (len : Std.Usize) (hlen : len.val = bytes.val.length)
    (i : Std.Usize) (ok1 : Bool) (hi : i.val ≤ len.val)
    (hc0 : ok1 = true → ∀ j (hj : j < bytes.val.length), j < i.val → isAlphaB (bytes.val[j]'hj)) :
    verified_rules.is_valid_email_tld_bytes_loop0 bytes len i ok1 ⦃ r =>
      r = true → ∀ j (hj : j < bytes.val.length), isAlphaB (bytes.val[j]'hj) ⦄ := by
  unfold verified_rules.is_valid_email_tld_bytes_loop0
  apply loop.spec_decr_nat
    (fun (s : Std.Usize × Bool) => (len.val - s.1.val) + if s.2 then 1 else 0)
    (fun (s : Std.Usize × Bool) => s.1.val ≤ len.val ∧
      (s.2 = true → ∀ j (hj : j < bytes.val.length), j < s.1.val → isAlphaB (bytes.val[j]'hj)))
  · intro ⟨i1, ok_cur⟩ ⟨hi1, hc⟩
    dsimp only at hi1 hc
    unfold verified_rules.is_valid_email_tld_bytes_loop0.body
    by_cases hlt : i1 < len
    · simp only [hlt, ↓reduceIte]
      have hi1_lt : i1.val < len.val := by scalar_tac
      have hi_bl : i1.val < bytes.val.length := by omega
      cases ok_cur with
      | false => simp
      | true =>
        simp only [↓reduceIte]
        rw [idx_eq bytes i1 hi_bl, bind_ok]
        set b := bytes.val[i1.val]'hi_bl
        obtain ⟨ra, hra, hpa⟩ := wp_to_exists (is_ascii_alpha_spec b)
        rw [hra, bind_ok]
        cases ra with
        | true =>
          simp only [↓reduceIte]
          obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
          rw [hi2e, bind_ok, WP.spec_ok]
          refine ⟨⟨by simp; omega, ?_⟩, by simp; omega⟩
          intro _ j hj hjlt2; dsimp only at hjlt2
          by_cases hjlt : j < i1.val
          · exact hc rfl j hj hjlt
          · have : j = i1.val := by omega
            subst this; exact hpa.mp rfl
        | false =>
          simp only [Bool.false_eq_true, ↓reduceIte, WP.spec_ok]
          exact ⟨⟨hi1, by simp⟩, by simp⟩
    · simp only [hlt, ↓reduceIte, WP.spec_ok]
      have hieq : i1.val = bytes.val.length := by scalar_tac
      intro hok j hj; exact hc hok j hj (by omega)
  · exact ⟨hi, hc0⟩

private theorem email_tld_puny_loop1_spec
    (bytes : Slice Std.U8) (len : Std.Usize) (hlen : len.val = bytes.val.length)
    (i : Std.Usize) (ok1 : Bool) (hi : i.val ≤ len.val)
    (hc0 : ok1 = true → ∀ j (hj : j < bytes.val.length), 4 ≤ j → j < i.val → isEmailLabelCharB (bytes.val[j]'hj)) :
    verified_rules.is_valid_email_tld_bytes_loop1 bytes len i ok1 ⦃ r =>
      r = true → ∀ j, 4 ≤ j → ∀ (hj : j < bytes.val.length), isEmailLabelCharB (bytes.val[j]'hj) ⦄ := by
  unfold verified_rules.is_valid_email_tld_bytes_loop1
  apply loop.spec_decr_nat
    (fun (s : Std.Usize × Bool) => (len.val - s.1.val) + if s.2 then 1 else 0)
    (fun (s : Std.Usize × Bool) => s.1.val ≤ len.val ∧
      (s.2 = true → ∀ j (hj : j < bytes.val.length), 4 ≤ j → j < s.1.val → isEmailLabelCharB (bytes.val[j]'hj)))
  · intro ⟨i1, ok_cur⟩ ⟨hi1, hc⟩
    dsimp only at hi1 hc
    unfold verified_rules.is_valid_email_tld_bytes_loop1.body
    by_cases hlt : i1 < len
    · simp only [hlt, ↓reduceIte]
      have hi1_lt : i1.val < len.val := by scalar_tac
      have hi_bl : i1.val < bytes.val.length := by omega
      cases ok_cur with
      | false => simp
      | true =>
        simp only [↓reduceIte]
        rw [idx_eq bytes i1 hi_bl, bind_ok]
        set b := bytes.val[i1.val]'hi_bl
        obtain ⟨ra, hra, hpa⟩ := wp_to_exists (is_ascii_alnum_spec b)
        rw [hra, bind_ok]
        cases ra with
        | true =>
          simp only [↓reduceIte]
          obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
          rw [hi2e, bind_ok, WP.spec_ok]
          refine ⟨⟨by simp; omega, ?_⟩, by simp; omega⟩
          intro _ j hj hj4 hjlt2; dsimp only at hjlt2
          by_cases hjlt : j < i1.val
          · exact hc rfl j hj hj4 hjlt
          · have : j = i1.val := by omega
            subst this; exact Or.inl (hpa.mp rfl)
        | false =>
          simp only [Bool.false_eq_true, ↓reduceIte]
          by_cases h45 : b = 45#u8
          · simp only [h45, ↓reduceIte]
            obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
            rw [hi2e, bind_ok, WP.spec_ok]
            refine ⟨⟨by simp; omega, ?_⟩, by simp; omega⟩
            intro _ j hj hj4 hjlt2; dsimp only at hjlt2
            by_cases hjlt : j < i1.val
            · exact hc rfl j hj hj4 hjlt
            · have : j = i1.val := by omega
              subst this
              have hbv : b.val = 45 := by rw [h45]; decide
              exact Or.inr (by simpa [b] using hbv)
          · simp only [h45, ↓reduceIte, WP.spec_ok]
            exact ⟨⟨hi1, by simp⟩, by simp⟩
    · simp only [hlt, ↓reduceIte, WP.spec_ok]
      have hieq : i1.val = bytes.val.length := by scalar_tac
      intro hok j hj4 hj; exact hc hok j hj hj4 (by omega)
  · exact ⟨hi, hc0⟩

/-- `is_valid_email_tld_bytes` is total and accepts only `len ≥ 2` alphabetic TLDs or `len > 4` `xn--` punycode TLDs, with no CRLF/space/NUL. -/
theorem email_tld_spec (bytes : Slice Std.U8) :
    ∃ r : Bool,
      verified_rules.is_valid_email_tld_bytes bytes = ok r ∧
        (r = true →
          2 ≤ bytes.val.length ∧
          (∀ j (hj : j < bytes.val.length),
            let b := bytes.val[j]'hj
            isEmailLabelCharB b ∧ b.val ≠ 13 ∧ b.val ≠ 10 ∧ b.val ≠ 32 ∧ b.val ≠ 0)) := by
  have hwp : verified_rules.is_valid_email_tld_bytes bytes ⦃ r =>
      r = true →
        2 ≤ bytes.val.length ∧
        (∀ j (hj : j < bytes.val.length),
          let b := bytes.val[j]'hj
          isEmailLabelCharB b ∧ b.val ≠ 13 ∧ b.val ≠ 10 ∧ b.val ≠ 32 ∧ b.val ≠ 0) ⦄ := by
    unfold verified_rules.is_valid_email_tld_bytes
    by_cases h2 : Slice.len bytes >= 2#usize
    · simp only [h2, ↓reduceIte]
      have hge2 : 2 ≤ bytes.val.length := by scalar_tac
      have hlen : (Slice.len bytes).val = bytes.val.length := rfl
      have hl0 := email_tld_alpha_loop_spec bytes (Slice.len bytes) hlen 0#usize true
        (by scalar_tac) (by intro _ j _ hj; simp at hj)
      obtain ⟨aa, haa_eq, haa_p⟩ := wp_to_exists hl0
      rw [haa_eq, bind_ok]
      cases aa with
      | true =>
        simp only [↓reduceIte, WP.spec_ok]
        intro _
        refine ⟨hge2, fun j hj => ?_⟩
        have ha := haa_p rfl j hj
        refine ⟨Or.inl (Or.inl ha), ?_⟩
        unfold isAlphaB isLowerB isUpperB at ha; omega
      | false =>
        simp only [Bool.false_eq_true, ↓reduceIte]
        obtain ⟨px, hpx_eq, hpx_p⟩ := wp_to_exists (has_punycode_prefix_spec bytes)
        rw [hpx_eq, bind_ok]
        cases px with
        | false => simp
        | true =>
          simp only [↓reduceIte]
          obtain ⟨hgt4, h0, h1, h2p, h3p⟩ := hpx_p rfl
          have hl1 := email_tld_puny_loop1_spec bytes (Slice.len bytes) hlen 4#usize true
            (by scalar_tac) (by intro _ j _ hj4 hj; scalar_tac)
          obtain ⟨r, hr_eq, hr_p⟩ := wp_to_exists hl1
          rw [hr_eq, WP.spec_ok]
          intro hr
          refine ⟨by omega, fun j hj => ?_⟩
          by_cases hj4 : 4 ≤ j
          · have hch := hr_p hr j hj4 hj
            refine ⟨hch, ?_⟩
            unfold isEmailLabelCharB isAlnumB isAlphaB isLowerB isUpperB isDigitB at hch; omega
          · have : j = 0 ∨ j = 1 ∨ j = 2 ∨ j = 3 := by omega
            rcases this with rfl | rfl | rfl | rfl
            · rcases h0 with h | h; unfold isEmailLabelCharB isAlnumB isAlphaB isLowerB isUpperB isDigitB; omega; unfold isEmailLabelCharB isAlnumB isAlphaB isLowerB isUpperB isDigitB; omega
            · rcases h1 with h | h; unfold isEmailLabelCharB isAlnumB isAlphaB isLowerB isUpperB isDigitB; omega; unfold isEmailLabelCharB isAlnumB isAlphaB isLowerB isUpperB isDigitB; omega
            · unfold isEmailLabelCharB isAlnumB isAlphaB isLowerB isUpperB isDigitB; omega
            · unfold isEmailLabelCharB isAlnumB isAlphaB isLowerB isUpperB isDigitB; omega
    · simp only [h2, ↓reduceIte]
      obtain ⟨px, hpx_eq, hpx_p⟩ := wp_to_exists (has_punycode_prefix_spec bytes)
      rw [hpx_eq, bind_ok]
      cases px with
      | false => simp
      | true =>
        exfalso
        obtain ⟨hgt4, _⟩ := hpx_p rfl
        scalar_tac
  exact wp_to_exists hwp

end GantClubAeneas.EmailProofs
