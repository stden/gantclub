/-
  Direct machine-checked proofs for pure path, identifier, text-key, and backup-name
  validators extracted from `backend/src/verified_rules.rs` by Charon + Aeneas.
-/
import Aeneas
import GantClubAeneas.VerifiedRules

open Aeneas Aeneas.Std Result gantclub_verified_rules

namespace GantClubAeneas.PathAndKeyProofs

theorem wp_to_exists {α : Type} {m : Result α} {p : α → Prop} (h : m ⦃ p ⦄) :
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

theorem idx_eq (bytes : Slice Std.U8) (i : Std.Usize) (h : i.val < bytes.val.length) :
    Slice.index_usize bytes i = ok (bytes.val[i.val]'h) := by
  have hw := Slice.index_usize_spec bytes i (by dsimp only [Slice.length]; exact h)
  obtain ⟨x, heq, hx⟩ := wp_to_exists hw
  subst hx
  exact heq

theorem usize_add_eq (a b : Std.Usize) (h : a.val + b.val ≤ Std.Usize.max) :
    ∃ c : Std.Usize, a + b = ok c ∧ c.val = a.val + b.val :=
  wp_to_exists (UScalar.add_spec (x := a) (y := b) (by scalar_tac))

theorem usize_succ_eq (a : Std.Usize) (h : a.val + 1 ≤ Std.Usize.max) :
    ∃ c : Std.Usize, a + 1#usize = ok c ∧ c.val = a.val + 1 := by
  have h1 : (1#usize : Std.Usize).val = 1 := by decide
  obtain ⟨c, hc, hv⟩ := usize_add_eq a 1#usize (by omega)
  exact ⟨c, hc, by omega⟩

theorem usize_sub_eq (a b : Std.Usize) (h : b.val ≤ a.val) :
    ∃ c : Std.Usize, a - b = ok c ∧ c.val = a.val - b.val := by
  obtain ⟨c, heq, hv, _⟩ := wp_to_exists (UScalar.sub_spec (x := a) (y := b) (by scalar_tac))
  exact ⟨c, heq, hv⟩

/-! ## Shared ASCII byte predicates & verified specs -/

def isDigitB (b : Std.U8) : Prop := 48 ≤ b.val ∧ b.val ≤ 57
def isLowerB (b : Std.U8) : Prop := 97 ≤ b.val ∧ b.val ≤ 122
def isUpperB (b : Std.U8) : Prop := 65 ≤ b.val ∧ b.val ≤ 90
def isAlphaB (b : Std.U8) : Prop := isLowerB b ∨ isUpperB b
def isAlnumB (b : Std.U8) : Prop := isAlphaB b ∨ isDigitB b
def isPreviewCharB (b : Std.U8) : Prop :=
  isLowerB b ∨ isDigitB b ∨ b.val = 45 ∨ b.val = 46
def isIdentCharB (b : Std.U8) : Prop :=
  isLowerB b ∨ isDigitB b ∨ b.val = 45
def isTextKeySepB (b : Std.U8) : Prop :=
  b.val = 46 ∨ b.val = 95 ∨ b.val = 45
def isTextKeyCharB (b : Std.U8) : Prop :=
  isLowerB b ∨ isDigitB b ∨ isTextKeySepB b

theorem is_ascii_digit_spec (b : Std.U8) :
    verified_rules.is_ascii_digit b ⦃ r => r = true ↔ isDigitB b ⦄ := by
  unfold verified_rules.is_ascii_digit isDigitB
  by_cases h1 : b >= 48#u8
  · simp only [h1, ↓reduceIte, WP.spec_ok, decide_eq_true_eq]
    constructor <;> intro h <;> scalar_tac
  · simp only [h1, Bool.false_eq_true, ↓reduceIte, WP.spec_ok]
    constructor
    · simp
    · intro ⟨hle, _⟩; scalar_tac

theorem is_ascii_lower_spec (b : Std.U8) :
    verified_rules.is_ascii_lower b ⦃ r => r = true ↔ isLowerB b ⦄ := by
  unfold verified_rules.is_ascii_lower isLowerB
  by_cases h1 : b >= 97#u8
  · simp only [h1, ↓reduceIte, WP.spec_ok, decide_eq_true_eq]
    constructor <;> intro h <;> scalar_tac
  · simp only [h1, Bool.false_eq_true, ↓reduceIte, WP.spec_ok]
    constructor
    · simp
    · intro ⟨hle, _⟩; scalar_tac

theorem is_ascii_upper_spec (b : Std.U8) :
    verified_rules.is_ascii_upper b ⦃ r => r = true ↔ isUpperB b ⦄ := by
  unfold verified_rules.is_ascii_upper isUpperB
  by_cases h1 : b >= 65#u8
  · simp only [h1, ↓reduceIte, WP.spec_ok, decide_eq_true_eq]
    constructor <;> intro h <;> scalar_tac
  · simp only [h1, Bool.false_eq_true, ↓reduceIte, WP.spec_ok]
    constructor
    · simp
    · intro ⟨hle, _⟩; scalar_tac

theorem is_ascii_alpha_spec (b : Std.U8) :
    verified_rules.is_ascii_alpha b ⦃ r => r = true ↔ isAlphaB b ⦄ := by
  unfold verified_rules.is_ascii_alpha isAlphaB
  obtain ⟨rl, hrl, hpl⟩ := wp_to_exists (is_ascii_lower_spec b)
  rw [hrl, bind_ok]
  cases rl with
  | true =>
    simp only [↓reduceIte, WP.spec_ok, true_iff]
    exact Or.inl (hpl.mp rfl)
  | false =>
    simp only [Bool.false_eq_true, ↓reduceIte]
    obtain ⟨ru, hru, hpu⟩ := wp_to_exists (is_ascii_upper_spec b)
    rw [hru, WP.spec_ok]
    constructor
    · intro h; exact Or.inr (hpu.mp h)
    · intro h
      cases h with
      | inl hl => exfalso; exact Bool.false_ne_true (hpl.mpr hl)
      | inr hu => exact hpu.mpr hu

theorem is_ascii_alnum_spec (b : Std.U8) :
    verified_rules.is_ascii_alnum b ⦃ r => r = true ↔ isAlnumB b ⦄ := by
  unfold verified_rules.is_ascii_alnum isAlnumB
  obtain ⟨ra, hra, hpa⟩ := wp_to_exists (is_ascii_alpha_spec b)
  rw [hra, bind_ok]
  cases ra with
  | true =>
    simp only [↓reduceIte, WP.spec_ok, true_iff]
    exact Or.inl (hpa.mp rfl)
  | false =>
    simp only [Bool.false_eq_true, ↓reduceIte]
    obtain ⟨rd, hrd, hpd⟩ := wp_to_exists (is_ascii_digit_spec b)
    rw [hrd, WP.spec_ok]
    constructor
    · intro h; exact Or.inr (hpd.mp h)
    · intro h
      cases h with
      | inl ha => exfalso; exact Bool.false_ne_true (hpa.mpr ha)
      | inr hd => exact hpd.mpr hd

theorem is_ascii_digit_eq_true (b : Std.U8) :
    verified_rules.is_ascii_digit b = ok true → isDigitB b := by
  intro h
  obtain ⟨r, hr, hp⟩ := wp_to_exists (is_ascii_digit_spec b)
  rw [h] at hr
  have : r = true := (Result.ok_injective hr).symm
  subst this
  exact hp.mp rfl

theorem is_ascii_digit_val (b : Std.U8) :
    ∃ r : Bool, verified_rules.is_ascii_digit b = ok r ∧ (r = true ↔ isDigitB b) :=
  wp_to_exists (is_ascii_digit_spec b)

/-! ## Preview image filename validation (`is_valid_preview_image_name`) -/

private theorem preview_image_loop_spec
    (bytes : Slice Std.U8) (len : Std.Usize) (hlen : len.val = bytes.val.length)
    (i : Std.Usize) (prev_dot ok1 : Bool) (hi : i.val ≤ len.val)
    (hc0 : ok1 = true → ∀ j (hj : j < bytes.val.length), j < i.val → isPreviewCharB (bytes.val[j]'hj))
    (hnd0 : ok1 = true → ∀ j (hj : j + 1 < bytes.val.length), j + 1 < i.val →
      ¬ ((bytes.val[j]'(by omega)).val = 46 ∧ (bytes.val[j + 1]'hj).val = 46))
    (hpd0 : ok1 = true → prev_dot = false →
      ∀ j (hj : j < bytes.val.length), j + 1 = i.val → (bytes.val[j]'hj).val ≠ 46) :
    verified_rules.is_valid_preview_image_name_loop bytes len i prev_dot ok1 ⦃ r =>
      r = true →
        (∀ j (hj : j < bytes.val.length), isPreviewCharB (bytes.val[j]'hj)) ∧
        (∀ j (hj : j + 1 < bytes.val.length),
          ¬ ((bytes.val[j]'(by omega)).val = 46 ∧ (bytes.val[j + 1]'hj).val = 46)) ⦄ := by
  unfold verified_rules.is_valid_preview_image_name_loop
  apply loop.spec_decr_nat
    (fun (s : Std.Usize × Bool × Bool) => (len.val - s.1.val) + if s.2.2 then 1 else 0)
    (fun (s : Std.Usize × Bool × Bool) => s.1.val ≤ len.val ∧
      (s.2.2 = true → ∀ j (hj : j < bytes.val.length), j < s.1.val → isPreviewCharB (bytes.val[j]'hj)) ∧
      (s.2.2 = true → ∀ j (hj : j + 1 < bytes.val.length), j + 1 < s.1.val →
        ¬ ((bytes.val[j]'(by omega)).val = 46 ∧ (bytes.val[j + 1]'hj).val = 46)) ∧
      (s.2.2 = true → s.2.1 = false →
        ∀ j (hj : j < bytes.val.length), j + 1 = s.1.val → (bytes.val[j]'hj).val ≠ 46))
  · intro ⟨i1, pd, ok_cur⟩ ⟨hi1, hc, hnd, hpd⟩
    dsimp only at hi1 hc hnd hpd
    unfold verified_rules.is_valid_preview_image_name_loop.body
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
            refine ⟨⟨by simp; omega, ?_, ?_, by simp⟩, by simp; omega⟩
            · intro _ j hj hjlt2
              simp only at hjlt2
              by_cases hjlt : j < i1.val
              · exact hc rfl j hj hjlt
              · have hjeq : j = i1.val := by omega
                subst hjeq
                exact Or.inr (Or.inr (Or.inr (by rw [show bytes.val[i1.val]'(by omega) = b from rfl, hdot]; decide)))
            · intro _ j hj hjlt2
              simp only at hjlt2
              by_cases hjlt : j + 1 < i1.val
              · exact hnd rfl j hj hjlt
              · have hjeq : j + 1 = i1.val := by omega
                intro ⟨h1, _⟩
                exact hpd rfl rfl j (by omega) hjeq h1
        · simp only [hdot, ↓reduceIte]
          obtain ⟨rl, hrl, hpl⟩ := wp_to_exists (is_ascii_lower_spec b)
          rw [hrl, bind_ok]
          cases rl with
          | true =>
            simp only [↓reduceIte]
            obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
            rw [hi2e, bind_ok, WP.spec_ok]
            have hlow : isLowerB b := hpl.mp rfl
            refine ⟨⟨by simp; omega, ?_, ?_, ?_⟩, by simp; omega⟩
            · intro _ j hj hjlt2
              simp only at hjlt2
              by_cases hjlt : j < i1.val
              · exact hc rfl j hj hjlt
              · have hjeq : j = i1.val := by omega
                subst hjeq; exact Or.inl hlow
            · intro _ j hj hjlt2
              simp only at hjlt2
              by_cases hjlt : j + 1 < i1.val
              · exact hnd rfl j hj hjlt
              · have hjeq : j + 1 = i1.val := by omega
                intro ⟨_, h2⟩
                have : (bytes.val[j + 1]'hj).val = b.val := by simp [hjeq, b]
                unfold isLowerB at hlow; omega
            · intro _ _ j hj hjeq
              simp only at hjeq
              have hji : j = i1.val := by omega
              subst hji; change b.val ≠ 46; unfold isLowerB at hlow; omega
          | false =>
            simp only [Bool.false_eq_true, ↓reduceIte]
            obtain ⟨rd, hrd, hpd2⟩ := wp_to_exists (is_ascii_digit_spec b)
            rw [hrd, bind_ok]
            cases rd with
            | true =>
              simp only [↓reduceIte]
              obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
              rw [hi2e, bind_ok, WP.spec_ok]
              have hdig : isDigitB b := hpd2.mp rfl
              refine ⟨⟨by simp; omega, ?_, ?_, ?_⟩, by simp; omega⟩
              · intro _ j hj hjlt2
                simp only at hjlt2
                by_cases hjlt : j < i1.val
                · exact hc rfl j hj hjlt
                · have hjeq : j = i1.val := by omega
                  subst hjeq; exact Or.inr (Or.inl hdig)
              · intro _ j hj hjlt2
                simp only at hjlt2
                by_cases hjlt : j + 1 < i1.val
                · exact hnd rfl j hj hjlt
                · have hjeq : j + 1 = i1.val := by omega
                  intro ⟨_, h2⟩
                  have : (bytes.val[j + 1]'hj).val = b.val := by simp [hjeq, b]
                  unfold isDigitB at hdig; omega
              · intro _ _ j hj hjeq
                simp only at hjeq
                have hji : j = i1.val := by omega
                subst hji; change b.val ≠ 46; unfold isDigitB at hdig; omega
            | false =>
              simp only [Bool.false_eq_true, ↓reduceIte]
              by_cases hdash : b = 45#u8
              · simp only [hdash, ↓reduceIte]
                obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
                rw [hi2e, bind_ok, WP.spec_ok]
                have hbv : b.val = 45 := by rw [hdash]; decide
                refine ⟨⟨by simp; omega, ?_, ?_, ?_⟩, by simp; omega⟩
                · intro _ j hj hjlt2
                  simp only at hjlt2
                  by_cases hjlt : j < i1.val
                  · exact hc rfl j hj hjlt
                  · have hjeq : j = i1.val := by omega
                    subst hjeq; exact Or.inr (Or.inr (Or.inl hbv))
                · intro _ j hj hjlt2
                  simp only at hjlt2
                  by_cases hjlt : j + 1 < i1.val
                  · exact hnd rfl j hj hjlt
                  · have hjeq : j + 1 = i1.val := by omega
                    intro ⟨_, h2⟩
                    have : (bytes.val[j + 1]'hj).val = b.val := by simp [hjeq, b]
                    omega
                · intro _ _ j hj hjeq
                  simp only at hjeq
                  have hji : j = i1.val := by omega
                  subst hji; change b.val ≠ 46; omega
              · simp only [hdash, ↓reduceIte, WP.spec_ok]
                exact ⟨⟨hi1, by simp, by simp, by simp⟩, by simp⟩
    · simp only [hlt, ↓reduceIte, WP.spec_ok]
      have hieq : i1.val = bytes.val.length := by scalar_tac
      intro hok
      exact ⟨fun j hj => hc hok j hj (by omega), fun j hj => hnd hok j hj (by omega)⟩
  · exact ⟨hi, hc0, hnd0, hpd0⟩

/-- `is_valid_preview_image_name` is total and enforces `.webp` suffix, `[a-z0-9-.]` alphabet, and no `..`. -/
theorem preview_image_name_spec (bytes : Slice Std.U8) :
    ∃ r : Bool,
      verified_rules.is_valid_preview_image_name bytes = ok r ∧
        (r = true →
          ∃ hge : 5 ≤ bytes.val.length,
            (bytes.val[bytes.val.length - 5]'(by omega)).val = 46 ∧
            (bytes.val[bytes.val.length - 4]'(by omega)).val = 119 ∧
            (bytes.val[bytes.val.length - 3]'(by omega)).val = 101 ∧
            (bytes.val[bytes.val.length - 2]'(by omega)).val = 98 ∧
            (bytes.val[bytes.val.length - 1]'(by omega)).val = 112 ∧
            (∀ j (hj : j < bytes.val.length), isPreviewCharB (bytes.val[j]'hj)) ∧
            (∀ j (hj : j + 1 < bytes.val.length),
              ¬ ((bytes.val[j]'(by omega)).val = 46 ∧ (bytes.val[j + 1]'hj).val = 46))) := by
  have hwp : verified_rules.is_valid_preview_image_name bytes ⦃ r =>
      r = true →
        ∃ hge : 5 ≤ bytes.val.length,
          (bytes.val[bytes.val.length - 5]'(by omega)).val = 46 ∧
          (bytes.val[bytes.val.length - 4]'(by omega)).val = 119 ∧
          (bytes.val[bytes.val.length - 3]'(by omega)).val = 101 ∧
          (bytes.val[bytes.val.length - 2]'(by omega)).val = 98 ∧
          (bytes.val[bytes.val.length - 1]'(by omega)).val = 112 ∧
          (∀ j (hj : j < bytes.val.length), isPreviewCharB (bytes.val[j]'hj)) ∧
          (∀ j (hj : j + 1 < bytes.val.length),
            ¬ ((bytes.val[j]'(by omega)).val = 46 ∧ (bytes.val[j + 1]'hj).val = 46)) ⦄ := by
    unfold verified_rules.is_valid_preview_image_name
    by_cases hlt : Slice.len bytes < 5#usize
    · simp [hlt]
    · simp only [hlt, ↓reduceIte]
      have hge : 5 ≤ bytes.val.length := by scalar_tac
      have hlen : (Slice.len bytes).val = bytes.val.length := rfl
      have h5v : (5#usize : Std.Usize).val = 5 := by decide
      have h4v : (4#usize : Std.Usize).val = 4 := by decide
      have h3v : (3#usize : Std.Usize).val = 3 := by decide
      have h2v : (2#usize : Std.Usize).val = 2 := by decide
      have h1v : (1#usize : Std.Usize).val = 1 := by decide
      obtain ⟨i5, hi5e, hi5v⟩ := usize_sub_eq (Slice.len bytes) 5#usize (by omega)
      rw [hi5e, bind_ok, idx_eq bytes i5 (by omega), bind_ok]
      by_cases h5 : bytes.val[i5.val]'(by omega) != 46#u8
      · simp [h5]
      · simp only [h5, Bool.false_eq_true, ↓reduceIte]
        have hb5 : (bytes.val[bytes.val.length - 5]'(by omega)).val = 46 := by
          have := bne_eq_false_iff_eq.mp (Bool.eq_false_iff.mpr h5)
          have h := congrArg UScalar.val this; simpa [hi5v, h5v] using h
        obtain ⟨i4, hi4e, hi4v⟩ := usize_sub_eq (Slice.len bytes) 4#usize (by omega)
        rw [hi4e, bind_ok, idx_eq bytes i4 (by omega), bind_ok]
        by_cases h4 : bytes.val[i4.val]'(by omega) != 119#u8
        · simp [h4]
        · simp only [h4, Bool.false_eq_true, ↓reduceIte]
          have hb4 : (bytes.val[bytes.val.length - 4]'(by omega)).val = 119 := by
            have := bne_eq_false_iff_eq.mp (Bool.eq_false_iff.mpr h4)
            have h := congrArg UScalar.val this; simpa [hi4v, h4v] using h
          obtain ⟨i3, hi3e, hi3v⟩ := usize_sub_eq (Slice.len bytes) 3#usize (by omega)
          rw [hi3e, bind_ok, idx_eq bytes i3 (by omega), bind_ok]
          by_cases h3 : bytes.val[i3.val]'(by omega) != 101#u8
          · simp [h3]
          · simp only [h3, Bool.false_eq_true, ↓reduceIte]
            have hb3 : (bytes.val[bytes.val.length - 3]'(by omega)).val = 101 := by
              have := bne_eq_false_iff_eq.mp (Bool.eq_false_iff.mpr h3)
              have h := congrArg UScalar.val this; simpa [hi3v, h3v] using h
            obtain ⟨i2, hi2e, hi2v⟩ := usize_sub_eq (Slice.len bytes) 2#usize (by omega)
            rw [hi2e, bind_ok, idx_eq bytes i2 (by omega), bind_ok]
            by_cases h2 : bytes.val[i2.val]'(by omega) != 98#u8
            · simp [h2]
            · simp only [h2, Bool.false_eq_true, ↓reduceIte]
              have hb2 : (bytes.val[bytes.val.length - 2]'(by omega)).val = 98 := by
                have := bne_eq_false_iff_eq.mp (Bool.eq_false_iff.mpr h2)
                have h := congrArg UScalar.val this; simpa [hi2v, h2v] using h
              obtain ⟨i1, hi1e, hi1v⟩ := usize_sub_eq (Slice.len bytes) 1#usize (by omega)
              rw [hi1e, bind_ok, idx_eq bytes i1 (by omega), bind_ok]
              by_cases h1 : bytes.val[i1.val]'(by omega) != 112#u8
              · simp [h1]
              · simp only [h1, Bool.false_eq_true, ↓reduceIte]
                have hb1 : (bytes.val[bytes.val.length - 1]'(by omega)).val = 112 := by
                  have := bne_eq_false_iff_eq.mp (Bool.eq_false_iff.mpr h1)
                  have h := congrArg UScalar.val this; simpa [hi1v, h1v] using h
                have hl := preview_image_loop_spec bytes (Slice.len bytes) hlen 0#usize false true
                  (by scalar_tac) (by intro _ j _ hj; simp at hj) (by intro _ j _ hj; simp at hj)
                  (by intro _ _ j _ hp; simp at hp)
                obtain ⟨r, hr_eq, hr_p⟩ := wp_to_exists hl
                rw [hr_eq, WP.spec_ok]
                intro hr
                obtain ⟨hc, hnd⟩ := hr_p hr
                exact ⟨hge, hb5, hb4, hb3, hb2, hb1, hc, hnd⟩
  exact wp_to_exists hwp

/-- Accepted preview image names never contain `/`, `\`, NUL, or `..`. -/
theorem preview_image_name_no_path_traversal (bytes : Slice Std.U8)
    (hok : verified_rules.is_valid_preview_image_name bytes = ok true) :
    (∀ j (hj : j < bytes.val.length),
      let v := (bytes.val[j]'hj).val
      v ≠ 47 ∧ v ≠ 92 ∧ v ≠ 0) ∧
    (∀ j (hj : j + 1 < bytes.val.length),
      ¬ ((bytes.val[j]'(by omega)).val = 46 ∧ (bytes.val[j + 1]'hj).val = 46)) := by
  obtain ⟨r, hr_eq, hr_p⟩ := preview_image_name_spec bytes
  rw [hok] at hr_eq
  have : r = true := (Result.ok_injective hr_eq).symm
  subst this
  obtain ⟨_, _, _, _, _, _, hc, hnd⟩ := hr_p rfl
  refine ⟨fun j hj => ?_, hnd⟩
  have hch := hc j hj
  unfold isPreviewCharB isLowerB isDigitB at hch
  omega

/-! ## Identifier / slug validation (`is_valid_ident_bytes`) -/

private theorem is_valid_ident_loop_spec
    (bytes : Slice Std.U8) (len : Std.Usize) (hlen : len.val = bytes.val.length)
    (i : Std.Usize) (prev_dash ok1 : Bool) (hi : i.val ≤ len.val)
    (hc0 : ok1 = true → ∀ j (hj : j < bytes.val.length), j < i.val → isIdentCharB (bytes.val[j]'hj))
    (hnd0 : ok1 = true → ∀ j (hj : j + 1 < bytes.val.length), j + 1 < i.val →
      ¬ ((bytes.val[j]'(by omega)).val = 45 ∧ (bytes.val[j + 1]'hj).val = 45))
    (hpd0 : ok1 = true → prev_dash = true →
      i.val = 0 ∨ ∃ j, ∃ (hj : j < bytes.val.length), j + 1 = i.val ∧ (bytes.val[j]'hj).val = 45)
    (hnpd0 : ok1 = true → prev_dash = false →
      ∃ j, ∃ (hj : j < bytes.val.length), j + 1 = i.val ∧ (bytes.val[j]'hj).val ≠ 45) :
    verified_rules.is_valid_ident_bytes_loop bytes len i prev_dash ok1 ⦃ res =>
      res.2 = true → res.1 = false →
        (∀ j (hj : j < bytes.val.length), isIdentCharB (bytes.val[j]'hj)) ∧
        (∀ j (hj : j + 1 < bytes.val.length),
          ¬ ((bytes.val[j]'(by omega)).val = 45 ∧ (bytes.val[j + 1]'hj).val = 45)) ∧
        (∀ (hp : 0 < bytes.val.length), (bytes.val[bytes.val.length - 1]'(by omega)).val ≠ 45) ⦄ := by
  unfold verified_rules.is_valid_ident_bytes_loop
  apply loop.spec_decr_nat
    (fun (s : Std.Usize × Bool × Bool) => (len.val - s.1.val) + if s.2.2 then 1 else 0)
    (fun (s : Std.Usize × Bool × Bool) => s.1.val ≤ len.val ∧
      (s.2.2 = true → ∀ j (hj : j < bytes.val.length), j < s.1.val → isIdentCharB (bytes.val[j]'hj)) ∧
      (s.2.2 = true → ∀ j (hj : j + 1 < bytes.val.length), j + 1 < s.1.val →
        ¬ ((bytes.val[j]'(by omega)).val = 45 ∧ (bytes.val[j + 1]'hj).val = 45)) ∧
      (s.2.2 = true → s.2.1 = true →
        s.1.val = 0 ∨ ∃ j, ∃ (hj : j < bytes.val.length), j + 1 = s.1.val ∧ (bytes.val[j]'hj).val = 45) ∧
      (s.2.2 = true → s.2.1 = false →
        ∃ j, ∃ (hj : j < bytes.val.length), j + 1 = s.1.val ∧ (bytes.val[j]'hj).val ≠ 45))
  · intro ⟨i1, pd, ok_cur⟩ ⟨hi1, hc, hnd, hpd, hnpd⟩
    dsimp only at hi1 hc hnd hpd hnpd
    unfold verified_rules.is_valid_ident_bytes_loop.body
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
        obtain ⟨rl, hrl, hpl⟩ := wp_to_exists (is_ascii_lower_spec b)
        rw [hrl, bind_ok]
        cases rl with
        | true =>
          simp only [↓reduceIte]
          obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
          rw [hi2e, bind_ok, WP.spec_ok]
          have hlow : isLowerB b := hpl.mp rfl
          refine ⟨⟨by simp; omega, ?_, ?_, by simp, ?_⟩, by simp; omega⟩
          · intro _ j hj hjlt2
            dsimp only at hjlt2
            by_cases hjlt : j < i1.val
            · exact hc rfl j hj hjlt
            · have : j = i1.val := by omega
              subst this; exact Or.inl hlow
          · intro _ j hj hjlt2
            dsimp only at hjlt2
            by_cases hjlt : j + 1 < i1.val
            · exact hnd rfl j hj hjlt
            · have hjeq : j + 1 = i1.val := by omega
              intro ⟨_, h2⟩
              have : (bytes.val[j + 1]'hj).val = b.val := by simp [hjeq, b]
              unfold isLowerB at hlow; omega
          · intro _ _
            refine ⟨i1.val, hi_bl, by simp; omega, ?_⟩
            change b.val ≠ 45
            unfold isLowerB at hlow; omega
        | false =>
          simp only [Bool.false_eq_true, ↓reduceIte]
          obtain ⟨rd, hrd, hpd2⟩ := wp_to_exists (is_ascii_digit_spec b)
          rw [hrd, bind_ok]
          cases rd with
          | true =>
            simp only [↓reduceIte]
            obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
            rw [hi2e, bind_ok, WP.spec_ok]
            have hdig : isDigitB b := hpd2.mp rfl
            refine ⟨⟨by simp; omega, ?_, ?_, by simp, ?_⟩, by simp; omega⟩
            · intro _ j hj hjlt2
              dsimp only at hjlt2
              by_cases hjlt : j < i1.val
              · exact hc rfl j hj hjlt
              · have : j = i1.val := by omega
                subst this; exact Or.inr (Or.inl hdig)
            · intro _ j hj hjlt2
              dsimp only at hjlt2
              by_cases hjlt : j + 1 < i1.val
              · exact hnd rfl j hj hjlt
              · have hjeq : j + 1 = i1.val := by omega
                intro ⟨_, h2⟩
                have : (bytes.val[j + 1]'hj).val = b.val := by simp [hjeq, b]
                unfold isDigitB at hdig; omega
            · intro _ _
              refine ⟨i1.val, hi_bl, by simp; omega, ?_⟩
              change b.val ≠ 45
              unfold isDigitB at hdig; omega
          | false =>
            simp only [Bool.false_eq_true, ↓reduceIte]
            by_cases hdash : b = 45#u8
            · simp only [hdash, ↓reduceIte]
              cases pd with
              | true =>
                simp only [↓reduceIte, WP.spec_ok]
                exact ⟨⟨hi1, by simp, by simp, by simp, by simp⟩, by simp⟩
              | false =>
                simp only [Bool.false_eq_true, ↓reduceIte]
                obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
                rw [hi2e, bind_ok, WP.spec_ok]
                have hbv : b.val = 45 := by rw [hdash]; decide
                refine ⟨⟨by simp; omega, ?_, ?_, ?_, by simp⟩, by simp; omega⟩
                · intro _ j hj hjlt2
                  dsimp only at hjlt2
                  by_cases hjlt : j < i1.val
                  · exact hc rfl j hj hjlt
                  · have : j = i1.val := by omega
                    subst this; exact Or.inr (Or.inr hbv)
                · intro _ j hj hjlt2
                  dsimp only at hjlt2
                  by_cases hjlt : j + 1 < i1.val
                  · exact hnd rfl j hj hjlt
                  · have hjeq : j + 1 = i1.val := by omega
                    obtain ⟨j', hj', hjeq', hne⟩ := hnpd rfl rfl
                    have : j = j' := by omega
                    subst this; intro ⟨h1, _⟩; exact hne h1
                · intro _ _
                  right; refine ⟨i1.val, hi_bl, by simp; omega, ?_⟩
                  change b.val = 45; exact hbv
            · simp only [hdash, ↓reduceIte, WP.spec_ok]
              exact ⟨⟨hi1, by simp, by simp, by simp, by simp⟩, by simp⟩
    · simp only [hlt, ↓reduceIte, WP.spec_ok]
      have hieq : i1.val = bytes.val.length := by scalar_tac
      intro hok hpdf
      refine ⟨fun j hj => hc hok j hj (by omega), fun j hj => hnd hok j hj (by omega), ?_⟩
      intro _
      obtain ⟨j', hj', hjeq', hne⟩ := hnpd hok hpdf
      have : j' = bytes.val.length - 1 := by omega
      subst this; exact hne
  · exact ⟨hi, hc0, hnd0, hpd0, hnpd0⟩

/-- `is_valid_ident_bytes` is total and guarantees non-empty `[a-z0-9-]+` with no `--`, no trailing `-`, and no path separators. -/
theorem is_valid_ident_spec (bytes : Slice Std.U8) :
    ∃ r : Bool,
      verified_rules.is_valid_ident_bytes bytes = ok r ∧
        (r = true →
          ∃ hp : 0 < bytes.val.length,
            (∀ j (hj : j < bytes.val.length), isIdentCharB (bytes.val[j]'hj)) ∧
            (∀ j (hj : j + 1 < bytes.val.length),
              ¬ ((bytes.val[j]'(by omega)).val = 45 ∧ (bytes.val[j + 1]'hj).val = 45)) ∧
            (bytes.val[bytes.val.length - 1]'(by omega)).val ≠ 45) := by
  have hwp : verified_rules.is_valid_ident_bytes bytes ⦃ r =>
      r = true →
        ∃ hp : 0 < bytes.val.length,
          (∀ j (hj : j < bytes.val.length), isIdentCharB (bytes.val[j]'hj)) ∧
          (∀ j (hj : j + 1 < bytes.val.length),
            ¬ ((bytes.val[j]'(by omega)).val = 45 ∧ (bytes.val[j + 1]'hj).val = 45)) ∧
          (bytes.val[bytes.val.length - 1]'(by omega)).val ≠ 45 ⦄ := by
    unfold verified_rules.is_valid_ident_bytes
    by_cases h0 : Slice.len bytes = 0#usize
    · simp [h0]
    · simp only [h0, ↓reduceIte]
      have hpos : 0 < bytes.val.length := by scalar_tac
      have hlen : (Slice.len bytes).val = bytes.val.length := rfl
      have hl := is_valid_ident_loop_spec bytes (Slice.len bytes) hlen 0#usize true true
        (by scalar_tac) (by intro _ j _ hj; simp at hj) (by intro _ j _ hj; simp at hj)
        (by intro _ _; left; decide) (by simp)
      obtain ⟨⟨pd, ok1⟩, hle, hlp⟩ := wp_to_exists hl
      rw [hle, bind_ok]
      cases ok1 with
      | false => simp
      | true =>
        change (ok (!pd)) ⦃ _ ⦄
        cases pd with
        | true => simp
        | false =>
          rw [WP.spec_ok]
          intro _
          obtain ⟨hc, hnd, hlast⟩ := hlp rfl rfl
          exact ⟨hpos, hc, hnd, hlast hpos⟩
  exact wp_to_exists hwp

theorem is_valid_ident_no_path_sep (bytes : Slice Std.U8)
    (hok : verified_rules.is_valid_ident_bytes bytes = ok true) :
    ∀ j (hj : j < bytes.val.length),
      let v := (bytes.val[j]'hj).val
      v ≠ 47 ∧ v ≠ 92 ∧ v ≠ 46 ∧ v ≠ 0 := by
  obtain ⟨r, hr_eq, hr_p⟩ := is_valid_ident_spec bytes
  rw [hok] at hr_eq
  have : r = true := (Result.ok_injective hr_eq).symm
  subst this
  obtain ⟨_, hc, _, _⟩ := hr_p rfl
  intro j hj
  have hch := hc j hj
  unfold isIdentCharB isLowerB isDigitB at hch
  omega

/-! ## Editable site text key validation (`is_valid_text_key_bytes`) -/

private theorem is_valid_text_key_loop_spec
    (bytes : Slice Std.U8) (len : Std.Usize) (hlen : len.val = bytes.val.length)
    (i : Std.Usize) (prev_sep ok1 : Bool) (hi : i.val ≤ len.val)
    (hc0 : ok1 = true → ∀ j (hj : j < bytes.val.length), j < i.val → isTextKeyCharB (bytes.val[j]'hj))
    (hns0 : ok1 = true → ∀ j (hj : j + 1 < bytes.val.length), j + 1 < i.val →
      ¬ (isTextKeySepB (bytes.val[j]'(by omega)) ∧ isTextKeySepB (bytes.val[j + 1]'hj)))
    (hps0 : ok1 = true → prev_sep = true →
      i.val = 0 ∨ ∃ j, ∃ (hj : j < bytes.val.length), j + 1 = i.val ∧ isTextKeySepB (bytes.val[j]'hj))
    (hnps0 : ok1 = true → prev_sep = false →
      ∃ j, ∃ (hj : j < bytes.val.length), j + 1 = i.val ∧ ¬ isTextKeySepB (bytes.val[j]'hj)) :
    verified_rules.is_valid_text_key_bytes_loop bytes len i prev_sep ok1 ⦃ res =>
      res.2 = true → res.1 = false →
        (∀ j (hj : j < bytes.val.length), isTextKeyCharB (bytes.val[j]'hj)) ∧
        (∀ j (hj : j + 1 < bytes.val.length),
          ¬ (isTextKeySepB (bytes.val[j]'(by omega)) ∧ isTextKeySepB (bytes.val[j + 1]'hj))) ⦄ := by
  unfold verified_rules.is_valid_text_key_bytes_loop
  apply loop.spec_decr_nat
    (fun (s : Std.Usize × Bool × Bool) => (len.val - s.1.val) + if s.2.2 then 1 else 0)
    (fun (s : Std.Usize × Bool × Bool) => s.1.val ≤ len.val ∧
      (s.2.2 = true → ∀ j (hj : j < bytes.val.length), j < s.1.val → isTextKeyCharB (bytes.val[j]'hj)) ∧
      (s.2.2 = true → ∀ j (hj : j + 1 < bytes.val.length), j + 1 < s.1.val →
        ¬ (isTextKeySepB (bytes.val[j]'(by omega)) ∧ isTextKeySepB (bytes.val[j + 1]'hj))) ∧
      (s.2.2 = true → s.2.1 = true →
        s.1.val = 0 ∨ ∃ j, ∃ (hj : j < bytes.val.length), j + 1 = s.1.val ∧ isTextKeySepB (bytes.val[j]'hj)) ∧
      (s.2.2 = true → s.2.1 = false →
        ∃ j, ∃ (hj : j < bytes.val.length), j + 1 = s.1.val ∧ ¬ isTextKeySepB (bytes.val[j]'hj)))
  · intro ⟨i1, ps, ok_cur⟩ ⟨hi1, hc, hns, hps, hnps⟩
    dsimp only at hi1 hc hns hps hnps
    unfold verified_rules.is_valid_text_key_bytes_loop.body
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
        obtain ⟨rl, hrl, hpl⟩ := wp_to_exists (is_ascii_lower_spec b)
        rw [hrl, bind_ok]
        cases rl with
        | true =>
          simp only [↓reduceIte]
          obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
          rw [hi2e, bind_ok, WP.spec_ok]
          have hlow : isLowerB b := hpl.mp rfl
          refine ⟨⟨by simp; omega, ?_, ?_, by simp, ?_⟩, by simp; omega⟩
          · intro _ j hj hjlt2
            dsimp only at hjlt2
            by_cases hjlt : j < i1.val
            · exact hc rfl j hj hjlt
            · have : j = i1.val := by omega
              subst this; exact Or.inl hlow
          · intro _ j hj hjlt2
            dsimp only at hjlt2
            by_cases hjlt : j + 1 < i1.val
            · exact hns rfl j hj hjlt
            · have hjeq : j + 1 = i1.val := by omega
              intro ⟨_, h2⟩
              have : (bytes.val[j + 1]'hj).val = b.val := by simp [hjeq, b]
              unfold isLowerB at hlow; unfold isTextKeySepB at h2; omega
          · intro _ _
            refine ⟨i1.val, hi_bl, by simp; omega, ?_⟩
            change ¬ isTextKeySepB b
            unfold isLowerB at hlow; unfold isTextKeySepB; omega
        | false =>
          simp only [Bool.false_eq_true, ↓reduceIte]
          obtain ⟨rd, hrd, hpd2⟩ := wp_to_exists (is_ascii_digit_spec b)
          rw [hrd, bind_ok]
          cases rd with
          | true =>
            simp only [↓reduceIte]
            obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
            rw [hi2e, bind_ok, WP.spec_ok]
            have hdig : isDigitB b := hpd2.mp rfl
            refine ⟨⟨by simp; omega, ?_, ?_, by simp, ?_⟩, by simp; omega⟩
            · intro _ j hj hjlt2
              dsimp only at hjlt2
              by_cases hjlt : j < i1.val
              · exact hc rfl j hj hjlt
              · have : j = i1.val := by omega
                subst this; exact Or.inr (Or.inl hdig)
            · intro _ j hj hjlt2
              dsimp only at hjlt2
              by_cases hjlt : j + 1 < i1.val
              · exact hns rfl j hj hjlt
              · have hjeq : j + 1 = i1.val := by omega
                intro ⟨_, h2⟩
                have : (bytes.val[j + 1]'hj).val = b.val := by simp [hjeq, b]
                unfold isDigitB at hdig; unfold isTextKeySepB at h2; omega
            · intro _ _
              refine ⟨i1.val, hi_bl, by simp; omega, ?_⟩
              change ¬ isTextKeySepB b
              unfold isDigitB at hdig; unfold isTextKeySepB; omega
          | false =>
            simp only [Bool.false_eq_true, ↓reduceIte]
            by_cases hsep : isTextKeySepB b
            · by_cases h46 : b = 46#u8
              · rw [ite_eq_left h46]
                cases ps with
                | true => simp only [↓reduceIte, WP.spec_ok]; exact ⟨⟨hi1, by simp, by simp, by simp, by simp⟩, by simp⟩
                | false =>
                  simp only [Bool.false_eq_true, ↓reduceIte]
                  obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
                  rw [hi2e, bind_ok, WP.spec_ok]
                  refine ⟨⟨by simp; omega, ?_, ?_, ?_, by simp⟩, by simp; omega⟩
                  · intro _ j hj hjlt2; dsimp only at hjlt2; by_cases hjlt : j < i1.val
                    · exact hc rfl j hj hjlt
                    · have : j = i1.val := by omega
                      subst this; exact Or.inr (Or.inr hsep)
                  · intro _ j hj hjlt2; dsimp only at hjlt2; by_cases hjlt : j + 1 < i1.val
                    · exact hns rfl j hj hjlt
                    · have hjeq : j + 1 = i1.val := by omega
                      obtain ⟨j', hj', hjeq', hne⟩ := hnps rfl rfl
                      have hjj : j' = j := by omega
                      subst hjj
                      exact fun ⟨h1, _⟩ => hne h1
                  · intro _ _; right; exact ⟨i1.val, hi_bl, by simp; omega, hsep⟩
              · rw [ite_eq_right h46]
                by_cases h95 : b = 95#u8
                · rw [ite_eq_left h95]
                  cases ps with
                  | true => simp only [↓reduceIte, WP.spec_ok]; exact ⟨⟨hi1, by simp, by simp, by simp, by simp⟩, by simp⟩
                  | false =>
                    simp only [Bool.false_eq_true, ↓reduceIte]
                    obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
                    rw [hi2e, bind_ok, WP.spec_ok]
                    refine ⟨⟨by simp; omega, ?_, ?_, ?_, by simp⟩, by simp; omega⟩
                    · intro _ j hj hjlt2; dsimp only at hjlt2; by_cases hjlt : j < i1.val
                      · exact hc rfl j hj hjlt
                      · have : j = i1.val := by omega
                        subst this; exact Or.inr (Or.inr hsep)
                    · intro _ j hj hjlt2; dsimp only at hjlt2; by_cases hjlt : j + 1 < i1.val
                      · exact hns rfl j hj hjlt
                      · have hjeq : j + 1 = i1.val := by omega
                        obtain ⟨j', hj', hjeq', hne⟩ := hnps rfl rfl
                        have hjj : j' = j := by omega
                        subst hjj
                        exact fun ⟨h1, _⟩ => hne h1
                    · intro _ _; right; exact ⟨i1.val, hi_bl, by simp; omega, hsep⟩
                · rw [ite_eq_right h95]
                  by_cases h45 : b = 45#u8
                  · rw [ite_eq_left h45]
                    cases ps with
                    | true => simp only [↓reduceIte, WP.spec_ok]; exact ⟨⟨hi1, by simp, by simp, by simp, by simp⟩, by simp⟩
                    | false =>
                      simp only [Bool.false_eq_true, ↓reduceIte]
                      obtain ⟨i2, hi2e, hi2v⟩ := usize_succ_eq i1 (by scalar_tac)
                      rw [hi2e, bind_ok, WP.spec_ok]
                      refine ⟨⟨by simp; omega, ?_, ?_, ?_, by simp⟩, by simp; omega⟩
                      · intro _ j hj hjlt2; dsimp only at hjlt2; by_cases hjlt : j < i1.val
                        · exact hc rfl j hj hjlt
                        · have : j = i1.val := by omega
                          subst this; exact Or.inr (Or.inr hsep)
                      · intro _ j hj hjlt2; dsimp only at hjlt2; by_cases hjlt : j + 1 < i1.val
                        · exact hns rfl j hj hjlt
                        · have hjeq : j + 1 = i1.val := by omega
                          obtain ⟨j', hj', hjeq', hne⟩ := hnps rfl rfl
                          have hjj : j' = j := by omega
                          subst hjj
                          exact fun ⟨h1, _⟩ => hne h1
                      · intro _ _; right; exact ⟨i1.val, hi_bl, by simp; omega, hsep⟩
                  · exfalso
                    unfold isTextKeySepB at hsep
                    rcases hsep with h | h | h
                    · exact h46 (UScalar.eq_of_val_eq h)
                    · exact h95 (UScalar.eq_of_val_eq h)
                    · exact h45 (UScalar.eq_of_val_eq h)
            · have h46 : b ≠ 46#u8 := fun h => hsep (Or.inl (by rw [h]; decide))
              have h95 : b ≠ 95#u8 := fun h => hsep (Or.inr (Or.inl (by rw [h]; decide)))
              have h45 : b ≠ 45#u8 := fun h => hsep (Or.inr (Or.inr (by rw [h]; decide)))
              simp only [h46, h95, h45, ↓reduceIte, WP.spec_ok]
              exact ⟨⟨hi1, by simp, by simp, by simp, by simp⟩, by simp⟩
    · simp only [hlt, ↓reduceIte, WP.spec_ok]
      have hieq : i1.val = bytes.val.length := by scalar_tac
      intro hok _
      exact ⟨fun j hj => hc hok j hj (by omega), fun j hj => hns hok j hj (by omega)⟩
  · exact ⟨hi, hc0, hns0, hps0, hnps0⟩

/-- `is_valid_text_key_bytes` is total and guarantees `1 ≤ len ≤ 80`, safe alphabet, and no adjacent separators. -/
theorem is_valid_text_key_spec (bytes : Slice Std.U8) :
    ∃ r : Bool,
      verified_rules.is_valid_text_key_bytes bytes = ok r ∧
        (r = true →
          1 ≤ bytes.val.length ∧ bytes.val.length ≤ 80 ∧
          (∀ j (hj : j < bytes.val.length), isTextKeyCharB (bytes.val[j]'hj)) ∧
          (∀ j (hj : j + 1 < bytes.val.length),
            ¬ (isTextKeySepB (bytes.val[j]'(by omega)) ∧ isTextKeySepB (bytes.val[j + 1]'hj)))) := by
  have hwp : verified_rules.is_valid_text_key_bytes bytes ⦃ r =>
      r = true →
        1 ≤ bytes.val.length ∧ bytes.val.length ≤ 80 ∧
        (∀ j (hj : j < bytes.val.length), isTextKeyCharB (bytes.val[j]'hj)) ∧
        (∀ j (hj : j + 1 < bytes.val.length),
          ¬ (isTextKeySepB (bytes.val[j]'(by omega)) ∧ isTextKeySepB (bytes.val[j + 1]'hj))) ⦄ := by
    unfold verified_rules.is_valid_text_key_bytes
    by_cases h0 : Slice.len bytes = 0#usize
    · simp [h0]
    · simp only [h0, ↓reduceIte]
      by_cases h80 : Slice.len bytes > 80#usize
      · simp [h80]
      · simp only [h80, ↓reduceIte]
        have hlen : (Slice.len bytes).val = bytes.val.length := rfl
        have hl := is_valid_text_key_loop_spec bytes (Slice.len bytes) hlen 0#usize true true
          (by scalar_tac) (by intro _ j _ hj; simp at hj) (by intro _ j _ hj; simp at hj)
          (by intro _ _; left; decide) (by simp)
        obtain ⟨⟨ps, ok1⟩, hle, hlp⟩ := wp_to_exists hl
        rw [hle, bind_ok]
        cases ok1 with
        | false => simp
        | true =>
          change (ok (!ps)) ⦃ _ ⦄
          cases ps with
          | true => simp
          | false =>
            rw [WP.spec_ok]
            intro _
            obtain ⟨hc, hns⟩ := hlp rfl rfl
            exact ⟨by scalar_tac, by scalar_tac, hc, hns⟩
  exact wp_to_exists hwp

/-! ## Backup filename validation (`is_valid_backup_name_bytes`) -/

private theorem wp_digit_step {p : Bool → Prop} (hp0 : p false)
    (bytes : Slice Std.U8) (idx : Std.Usize) (hidx : idx.val < bytes.val.length)
    (next : Result Bool)
    (hnext : isDigitB (bytes.val[idx.val]'hidx) → next ⦃ p ⦄) :
    (do let b ← Slice.index_usize bytes idx
        let okd ← verified_rules.is_ascii_digit b
        if okd then next else ok false) ⦃ p ⦄ := by
  rw [idx_eq bytes idx hidx, bind_ok]
  obtain ⟨r, hr, hpr⟩ := wp_to_exists (is_ascii_digit_spec (bytes.val[idx.val]'hidx))
  rw [hr, bind_ok]
  cases r with
  | false => simpa [WP.spec_ok] using hp0
  | true => simp only [↓reduceIte]; exact hnext (hpr.mp rfl)

private theorem wp_digit_off {p : Bool → Prop} (hp0 : p false)
    (bytes : Slice Std.U8) (base off : Std.Usize) (n : Nat) (hoff : off.val = n)
    (hadd : base.val + n < bytes.val.length)
    (next : Result Bool)
    (hnext : isDigitB (bytes.val[base.val + n]'hadd) → next ⦃ p ⦄) :
    (do let idx ← base + off
        let b ← Slice.index_usize bytes idx
        let okd ← verified_rules.is_ascii_digit b
        if okd then next else ok false) ⦃ p ⦄ := by
  obtain ⟨idx, hidx, hv⟩ := usize_add_eq base off (by scalar_tac)
  rw [hidx, bind_ok]
  exact wp_digit_step hp0 bytes idx (by omega) next (fun hd => hnext (by simpa [hv, hoff] using hd))

private theorem wp_byte_ne_off {p : Bool → Prop} (hp0 : p false)
    (bytes : Slice Std.U8) (base off : Std.Usize) (n : Nat) (hoff : off.val = n) (expected : Std.U8)
    (hadd : base.val + n < bytes.val.length)
    (next : Result Bool)
    (hnext : (bytes.val[base.val + n]'hadd).val = expected.val → next ⦃ p ⦄) :
    (do let idx ← base + off
        let b ← Slice.index_usize bytes idx
        if b != expected then ok false else next) ⦃ p ⦄ := by
  obtain ⟨idx, hidx, hv⟩ := usize_add_eq base off (by scalar_tac)
  rw [hidx, bind_ok, idx_eq bytes idx (by omega), bind_ok]
  by_cases hne : (bytes.val[idx.val]'(by omega) != expected) = true
  · simp [hne, WP.spec_ok, hp0]
  · rw [Bool.eq_false_iff.mpr hne]; simp only [Bool.false_eq_true, ↓reduceIte]
    have heq := congrArg UScalar.val (bne_eq_false_iff_eq.mp (Bool.eq_false_iff.mpr hne))
    exact hnext (by simpa [hv, hoff] using heq)

private theorem wp_byte_eq_off {p : Bool → Prop} (hp0 : p false)
    (bytes : Slice Std.U8) (base off : Std.Usize) (n : Nat) (hoff : off.val = n) (expected : Std.U8)
    (hadd : base.val + n < bytes.val.length)
    (next : Result Bool)
    (hnext : (bytes.val[base.val + n]'hadd).val = expected.val → next ⦃ p ⦄) :
    (do let idx ← base + off
        let b ← Slice.index_usize bytes idx
        if b = expected then next else ok false) ⦃ p ⦄ := by
  obtain ⟨idx, hidx, hv⟩ := usize_add_eq base off (by scalar_tac)
  rw [hidx, bind_ok, idx_eq bytes idx (by omega), bind_ok]
  by_cases heq : bytes.val[idx.val]'(by omega) = expected
  · simp only [heq, ↓reduceIte]
    exact hnext (by simpa [hv, hoff] using congrArg UScalar.val heq)
  · simp [heq, WP.spec_ok, hp0]

private theorem wp_byte_ne_idx {p : Bool → Prop} (hp0 : p false)
    (bytes : Slice Std.U8) (idx : Std.Usize) (n : Nat) (hidxv : idx.val = n) (expected : Std.U8)
    (hidx : n < bytes.val.length)
    (next : Result Bool)
    (hnext : (bytes.val[n]'hidx).val = expected.val → next ⦃ p ⦄) :
    (do let b ← Slice.index_usize bytes idx
        if b != expected then ok false else next) ⦃ p ⦄ := by
  rw [idx_eq bytes idx (by omega), bind_ok]
  by_cases hne : (bytes.val[idx.val]'(by omega) != expected) = true
  · simp [hne, WP.spec_ok, hp0]
  · rw [Bool.eq_false_iff.mpr hne]; simp only [Bool.false_eq_true, ↓reduceIte]
    have heq := congrArg UScalar.val (bne_eq_false_iff_eq.mp (Bool.eq_false_iff.mpr hne))
    exact hnext (by simpa [hidxv] using heq)

private theorem backup_timestamp_json_spec (bytes : Slice Std.U8) (p : Std.Usize) :
    ∃ r : Bool,
      verified_rules.is_backup_timestamp_json bytes p = ok r ∧
        (r = true →
          ∃ hl : bytes.val.length = p.val + 29,
            (∀ k (hk : k < 24),
              let b := bytes.val[p.val + k]'(by omega)
              isDigitB b ∨ b.val = 45 ∨ b.val = 84 ∨ b.val = 90) ∧
            (bytes.val[p.val + 24]'(by omega)).val = 46 ∧
            (bytes.val[p.val + 25]'(by omega)).val = 106 ∧
            (bytes.val[p.val + 26]'(by omega)).val = 115 ∧
            (bytes.val[p.val + 27]'(by omega)).val = 111 ∧
            (bytes.val[p.val + 28]'(by omega)).val = 110) := by
  have hp0 : (false = true →
      ∃ hl : bytes.val.length = p.val + 29,
        (∀ k (hk : k < 24),
          let b := bytes.val[p.val + k]'(by omega)
          isDigitB b ∨ b.val = 45 ∨ b.val = 84 ∨ b.val = 90) ∧
        (bytes.val[p.val + 24]'(by omega)).val = 46 ∧
        (bytes.val[p.val + 25]'(by omega)).val = 106 ∧
        (bytes.val[p.val + 26]'(by omega)).val = 115 ∧
        (bytes.val[p.val + 27]'(by omega)).val = 111 ∧
        (bytes.val[p.val + 28]'(by omega)).val = 110) := by
    intro h; cases h
  have hwp : verified_rules.is_backup_timestamp_json bytes p ⦃ r =>
      r = true →
        ∃ hl : bytes.val.length = p.val + 29,
          (∀ k (hk : k < 24),
            let b := bytes.val[p.val + k]'(by omega)
            isDigitB b ∨ b.val = 45 ∨ b.val = 84 ∨ b.val = 90) ∧
          (bytes.val[p.val + 24]'(by omega)).val = 46 ∧
          (bytes.val[p.val + 25]'(by omega)).val = 106 ∧
          (bytes.val[p.val + 26]'(by omega)).val = 115 ∧
          (bytes.val[p.val + 27]'(by omega)).val = 111 ∧
          (bytes.val[p.val + 28]'(by omega)).val = 110 ⦄ := by
    unfold verified_rules.is_backup_timestamp_json
    by_cases hltp : Slice.len bytes < p
    · simp [hltp]
    · simp only [hltp, ↓reduceIte]
      obtain ⟨d, hde, hdv⟩ := usize_sub_eq (Slice.len bytes) p (by scalar_tac)
      rw [hde, bind_ok]
      by_cases h29 : d != 29#usize
      · simp [h29]
      · rw [Bool.eq_false_iff.mpr h29]; simp only [Bool.false_eq_true, ↓reduceIte]
        have h29v : (29#usize : Std.Usize).val = 29 := by decide
        have hl : bytes.val.length = p.val + 29 := by
          have := bne_eq_false_iff_eq.mp (Bool.eq_false_iff.mpr h29)
          have h := congrArg UScalar.val this
          rw [h29v] at h; scalar_tac
        apply wp_digit_step hp0 bytes p (by omega); intro d0
        apply wp_digit_off hp0 bytes p 1#usize 1 (by decide) (by omega); intro d1
        apply wp_digit_off hp0 bytes p 2#usize 2 (by decide) (by omega); intro d2
        apply wp_digit_off hp0 bytes p 3#usize 3 (by decide) (by omega); intro d3
        apply wp_byte_ne_off hp0 bytes p 4#usize 4 (by decide) 45#u8 (by omega); intro h4
        apply wp_digit_off hp0 bytes p 5#usize 5 (by decide) (by omega); intro d5
        apply wp_digit_off hp0 bytes p 6#usize 6 (by decide) (by omega); intro d6
        apply wp_byte_ne_off hp0 bytes p 7#usize 7 (by decide) 45#u8 (by omega); intro h7
        apply wp_digit_off hp0 bytes p 8#usize 8 (by decide) (by omega); intro d8
        apply wp_digit_off hp0 bytes p 9#usize 9 (by decide) (by omega); intro d9
        apply wp_byte_ne_off hp0 bytes p 10#usize 10 (by decide) 84#u8 (by omega); intro h10
        apply wp_digit_off hp0 bytes p 11#usize 11 (by decide) (by omega); intro d11
        apply wp_digit_off hp0 bytes p 12#usize 12 (by decide) (by omega); intro d12
        apply wp_byte_ne_off hp0 bytes p 13#usize 13 (by decide) 45#u8 (by omega); intro h13
        apply wp_digit_off hp0 bytes p 14#usize 14 (by decide) (by omega); intro d14
        apply wp_digit_off hp0 bytes p 15#usize 15 (by decide) (by omega); intro d15
        apply wp_byte_ne_off hp0 bytes p 16#usize 16 (by decide) 45#u8 (by omega); intro h16
        apply wp_digit_off hp0 bytes p 17#usize 17 (by decide) (by omega); intro d17
        apply wp_digit_off hp0 bytes p 18#usize 18 (by decide) (by omega); intro d18
        apply wp_byte_ne_off hp0 bytes p 19#usize 19 (by decide) 45#u8 (by omega); intro h19
        apply wp_digit_off hp0 bytes p 20#usize 20 (by decide) (by omega); intro d20
        apply wp_digit_off hp0 bytes p 21#usize 21 (by decide) (by omega); intro d21
        apply wp_digit_off hp0 bytes p 22#usize 22 (by decide) (by omega); intro d22
        apply wp_byte_ne_off hp0 bytes p 23#usize 23 (by decide) 90#u8 (by omega); intro h23
        apply wp_byte_eq_off hp0 bytes p 24#usize 24 (by decide) 46#u8 (by omega); intro h24
        apply wp_byte_eq_off hp0 bytes p 25#usize 25 (by decide) 106#u8 (by omega); intro h25
        apply wp_byte_eq_off hp0 bytes p 26#usize 26 (by decide) 115#u8 (by omega); intro h26
        apply wp_byte_eq_off hp0 bytes p 27#usize 27 (by decide) 111#u8 (by omega); intro h27
        have h28ov : (28#usize : Std.Usize).val = 28 := by decide
        obtain ⟨i28, hi28, hv28⟩ := usize_add_eq p 28#usize (by scalar_tac)
        rw [hi28, bind_ok, idx_eq bytes i28 (by omega), bind_ok, WP.spec_ok]
        intro h28
        have h28v : (bytes.val[p.val + 28]'(by omega)).val = 110 := by
          have := congrArg UScalar.val (of_decide_eq_true h28)
          simpa [hv28, h28ov] using this
        refine ⟨hl, ?_, h24, h25, h26, h27, h28v⟩
        intro k hk
        have hcases : k = 0 ∨ k = 1 ∨ k = 2 ∨ k = 3 ∨ k = 4 ∨ k = 5 ∨ k = 6 ∨ k = 7 ∨
               k = 8 ∨ k = 9 ∨ k = 10 ∨ k = 11 ∨ k = 12 ∨ k = 13 ∨ k = 14 ∨ k = 15 ∨
               k = 16 ∨ k = 17 ∨ k = 18 ∨ k = 19 ∨ k = 20 ∨ k = 21 ∨ k = 22 ∨ k = 23 := by omega
        rcases hcases with rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl
        · left; exact d0
        · left; exact d1
        · left; exact d2
        · left; exact d3
        · right; left; exact h4
        · left; exact d5
        · left; exact d6
        · right; left; exact h7
        · left; exact d8
        · left; exact d9
        · right; right; left; exact h10
        · left; exact d11
        · left; exact d12
        · right; left; exact h13
        · left; exact d14
        · left; exact d15
        · right; left; exact h16
        · left; exact d17
        · left; exact d18
        · right; left; exact h19
        · left; exact d20
        · left; exact d21
        · left; exact d22
        · right; right; right; exact h23
  exact wp_to_exists hwp

/-- `is_valid_backup_name_bytes` is total and guarantees exact length, `.json` suffix, and zero `/`, `\`, NUL, or `..`. -/
theorem backup_name_no_path_traversal (bytes : Slice Std.U8) (is_articles : Bool) :
    ∃ r : Bool,
      verified_rules.is_valid_backup_name_bytes bytes is_articles = ok r ∧
        (r = true →
          bytes.val.length = (if is_articles then 38 else 36) ∧
          (∀ j (hj : j < bytes.val.length),
            let v := (bytes.val[j]'hj).val
            v ≠ 47 ∧ v ≠ 92 ∧ v ≠ 0) ∧
          (∀ j (hj : j + 1 < bytes.val.length),
            ¬ ((bytes.val[j]'(by omega)).val = 46 ∧ (bytes.val[j + 1]'hj).val = 46))) := by
  have hp0 : (false = true →
      bytes.val.length = (if is_articles then 38 else 36) ∧
      (∀ j (hj : j < bytes.val.length),
        let v := (bytes.val[j]'hj).val
        v ≠ 47 ∧ v ≠ 92 ∧ v ≠ 0) ∧
      (∀ j (hj : j + 1 < bytes.val.length),
        ¬ ((bytes.val[j]'(by omega)).val = 46 ∧ (bytes.val[j + 1]'hj).val = 46))) := by
    intro h; cases h
  have hwp : verified_rules.is_valid_backup_name_bytes bytes is_articles ⦃ r =>
      r = true →
        bytes.val.length = (if is_articles then 38 else 36) ∧
        (∀ j (hj : j < bytes.val.length),
          let v := (bytes.val[j]'hj).val
          v ≠ 47 ∧ v ≠ 92 ∧ v ≠ 0) ∧
        (∀ j (hj : j + 1 < bytes.val.length),
          ¬ ((bytes.val[j]'(by omega)).val = 46 ∧ (bytes.val[j + 1]'hj).val = 46)) ⦄ := by
    unfold verified_rules.is_valid_backup_name_bytes
    cases is_articles with
    | true =>
      simp only [↓reduceIte]
      by_cases hlen : Slice.len bytes != 38#usize; · simp [hlen]
      rw [Bool.eq_false_iff.mpr hlen]; simp only [Bool.false_eq_true, ↓reduceIte]
      have hl : bytes.val.length = 38 := by
        have h := congrArg UScalar.val (bne_eq_false_iff_eq.mp (Bool.eq_false_iff.mpr hlen))
        have h38v : (38#usize : Std.Usize).val = 38 := by decide
        rw [h38v] at h; exact h
      apply wp_byte_ne_idx hp0 bytes 0#usize 0 (by decide) 97#u8 (by omega); intro h0
      apply wp_byte_ne_idx hp0 bytes 1#usize 1 (by decide) 114#u8 (by omega); intro h1
      apply wp_byte_ne_idx hp0 bytes 2#usize 2 (by decide) 116#u8 (by omega); intro h2
      apply wp_byte_ne_idx hp0 bytes 3#usize 3 (by decide) 105#u8 (by omega); intro h3
      apply wp_byte_ne_idx hp0 bytes 4#usize 4 (by decide) 99#u8 (by omega); intro h4
      apply wp_byte_ne_idx hp0 bytes 5#usize 5 (by decide) 108#u8 (by omega); intro h5
      apply wp_byte_ne_idx hp0 bytes 6#usize 6 (by decide) 101#u8 (by omega); intro h6
      apply wp_byte_ne_idx hp0 bytes 7#usize 7 (by decide) 115#u8 (by omega); intro h7
      apply wp_byte_ne_idx hp0 bytes 8#usize 8 (by decide) 45#u8 (by omega); intro h8
      obtain ⟨r, hr, hp⟩ := backup_timestamp_json_spec bytes 9#usize
      rw [hr, WP.spec_ok]
      intro hrt
      obtain ⟨_, hts, h24, h25, h26, h27, h28⟩ := hp hrt
      have h9v : (9#usize : Std.Usize).val = 9 := by decide
      have hchar : ∀ j (hj : j < bytes.val.length),
          let v := (bytes.val[j]'hj).val
          v ≠ 47 ∧ v ≠ 92 ∧ v ≠ 0 ∧ (v = 46 → j = 33) := by
        intro j hj
        by_cases hj9 : j < 9
        · have : j = 0 ∨ j = 1 ∨ j = 2 ∨ j = 3 ∨ j = 4 ∨ j = 5 ∨ j = 6 ∨ j = 7 ∨ j = 8 := by omega
          rcases this with rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl|rfl <;> (simp only [h0, h1, h2, h3, h4, h5, h6, h7, h8]; decide)
        · by_cases hj33 : j < 33
          · have hk := hts (j - 9) (by omega)
            have hv : (bytes.val[j]'hj).val = (bytes.val[(9#usize).val + (j - 9)]'(by omega)).val := by
              congr 2; omega
            rcases hk with hd | hd | hd | hd
            · unfold isDigitB at hd; omega
            · omega
            · omega
            · omega
          · have : j = 33 ∨ j = 34 ∨ j = 35 ∨ j = 36 ∨ j = 37 := by omega
            rcases this with rfl|rfl|rfl|rfl|rfl
            · have : (bytes.val[33]'hj).val = (bytes.val[(9#usize).val + 24]'(by omega)).val := by congr 2
              omega
            · have : (bytes.val[34]'hj).val = (bytes.val[(9#usize).val + 25]'(by omega)).val := by congr 2
              omega
            · have : (bytes.val[35]'hj).val = (bytes.val[(9#usize).val + 26]'(by omega)).val := by congr 2
              omega
            · have : (bytes.val[36]'hj).val = (bytes.val[(9#usize).val + 27]'(by omega)).val := by congr 2
              omega
            · have : (bytes.val[37]'hj).val = (bytes.val[(9#usize).val + 28]'(by omega)).val := by congr 2
              omega
      exact ⟨hl, fun j hj => by have := hchar j hj; omega,
        fun j hj ⟨d1, d2⟩ => by
          have e1 := (hchar j (by omega)).2.2.2 d1
          have e2 := (hchar (j + 1) hj).2.2.2 d2
          omega⟩
    | false =>
      simp only [Bool.false_eq_true, ↓reduceIte]
      by_cases hlen : Slice.len bytes != 36#usize; · simp [hlen]
      rw [Bool.eq_false_iff.mpr hlen]; simp only [Bool.false_eq_true, ↓reduceIte]
      have hl : bytes.val.length = 36 := by
        have h := congrArg UScalar.val (bne_eq_false_iff_eq.mp (Bool.eq_false_iff.mpr hlen))
        have h36v : (36#usize : Std.Usize).val = 36 := by decide
        rw [h36v] at h; exact h
      apply wp_byte_ne_idx hp0 bytes 0#usize 0 (by decide) 101#u8 (by omega); intro h0
      apply wp_byte_ne_idx hp0 bytes 1#usize 1 (by decide) 118#u8 (by omega); intro h1
      apply wp_byte_ne_idx hp0 bytes 2#usize 2 (by decide) 101#u8 (by omega); intro h2
      apply wp_byte_ne_idx hp0 bytes 3#usize 3 (by decide) 110#u8 (by omega); intro h3
      apply wp_byte_ne_idx hp0 bytes 4#usize 4 (by decide) 116#u8 (by omega); intro h4
      apply wp_byte_ne_idx hp0 bytes 5#usize 5 (by decide) 115#u8 (by omega); intro h5
      apply wp_byte_ne_idx hp0 bytes 6#usize 6 (by decide) 45#u8 (by omega); intro h6
      obtain ⟨r, hr, hp⟩ := backup_timestamp_json_spec bytes 7#usize
      rw [hr, WP.spec_ok]
      intro hrt
      obtain ⟨_, hts, h24, h25, h26, h27, h28⟩ := hp hrt
      have h7v : (7#usize : Std.Usize).val = 7 := by decide
      have hchar : ∀ j (hj : j < bytes.val.length),
          let v := (bytes.val[j]'hj).val
          v ≠ 47 ∧ v ≠ 92 ∧ v ≠ 0 ∧ (v = 46 → j = 31) := by
        intro j hj
        by_cases hj7 : j < 7
        · have : j = 0 ∨ j = 1 ∨ j = 2 ∨ j = 3 ∨ j = 4 ∨ j = 5 ∨ j = 6 := by omega
          rcases this with rfl|rfl|rfl|rfl|rfl|rfl|rfl <;> (simp only [h0, h1, h2, h3, h4, h5, h6]; decide)
        · by_cases hj31 : j < 31
          · have hk := hts (j - 7) (by omega)
            have hv : (bytes.val[j]'hj).val = (bytes.val[(7#usize).val + (j - 7)]'(by omega)).val := by
              congr 2; omega
            rcases hk with hd | hd | hd | hd
            · unfold isDigitB at hd; omega
            · omega
            · omega
            · omega
          · have : j = 31 ∨ j = 32 ∨ j = 33 ∨ j = 34 ∨ j = 35 := by omega
            rcases this with rfl|rfl|rfl|rfl|rfl
            · have : (bytes.val[31]'hj).val = (bytes.val[(7#usize).val + 24]'(by omega)).val := by congr 2
              omega
            · have : (bytes.val[32]'hj).val = (bytes.val[(7#usize).val + 25]'(by omega)).val := by congr 2
              omega
            · have : (bytes.val[33]'hj).val = (bytes.val[(7#usize).val + 26]'(by omega)).val := by congr 2
              omega
            · have : (bytes.val[34]'hj).val = (bytes.val[(7#usize).val + 27]'(by omega)).val := by congr 2
              omega
            · have : (bytes.val[35]'hj).val = (bytes.val[(7#usize).val + 28]'(by omega)).val := by congr 2
              omega
      exact ⟨hl, fun j hj => by have := hchar j hj; omega,
        fun j hj ⟨d1, d2⟩ => by
          have e1 := (hchar j (by omega)).2.2.2 d1
          have e2 := (hchar (j + 1) hj).2.2.2 d2
          omega⟩
  exact wp_to_exists hwp

end GantClubAeneas.PathAndKeyProofs
