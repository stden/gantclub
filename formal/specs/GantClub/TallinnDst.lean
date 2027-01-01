/-
  Formal specification and machine-checked proofs for Europe/Tallinn DST rules.

  Mirrors:
  - src/lib/events.ts (tallinnOffsetHours, parseTallinnDateTimeMs, toTallinnIsoDateTime)
-/

namespace GantClub.TallinnDst

/-- Milliseconds in one hour. -/
def hourMs : Int := 3600000

/-- Formula used in `events.ts`: `31 - weekday(day 31)` where Sunday = 0 .. Saturday = 6. -/
def lastSundayDay (wd31 : Nat) : Nat := 31 - wd31

/-- Weekday of any day `d ≤ 31` given the weekday `wd31` of day 31. -/
def weekdayOf (wd31 d : Nat) : Nat := (wd31 + 7 - (31 - d) % 7) % 7

/-- Europe/Tallinn UTC offset in hours (`+03:00` during DST, `+02:00` otherwise). -/
def tallinnOffsetHours (utcMs dstStart dstEnd : Int) : Int :=
  if dstStart ≤ utcMs ∧ utcMs < dstEnd then 3 else 2

/-- Convert UTC timestamp to local wall-clock timestamp. -/
def toLocalMs (utcMs offsetHours : Int) : Int :=
  utcMs + offsetHours * hourMs

/-- Inverse mapping verifying that the candidate offset actually matches `Europe/Tallinn`. -/
def parseTallinnUtc (localMs dstStart dstEnd offsetHours : Int) : Option Int :=
  if offsetHours = 2 ∨ offsetHours = 3 then
    let utcMs := localMs - offsetHours * hourMs
    if tallinnOffsetHours utcMs dstStart dstEnd = offsetHours then
      some utcMs
    else
      none
  else
    none

theorem lastSundayDay_bounds (wd31 : Nat) (h : wd31 < 7) :
    25 ≤ lastSundayDay wd31 ∧ lastSundayDay wd31 ≤ 31 := by
  unfold lastSundayDay
  omega

theorem lastSundayDay_is_sunday (wd31 : Nat) (h : wd31 < 7) :
    weekdayOf wd31 (lastSundayDay wd31) = 0 := by
  unfold weekdayOf lastSundayDay
  omega

theorem lastSundayDay_maximal (wd31 d : Nat) (h : wd31 < 7)
    (hgt : lastSundayDay wd31 < d) (hle : d ≤ 31) :
    weekdayOf wd31 d ≠ 0 := by
  unfold weekdayOf lastSundayDay at *
  omega

theorem tallinnOffset_two_or_three (utcMs dstStart dstEnd : Int) :
    tallinnOffsetHours utcMs dstStart dstEnd = 2 ∨
      tallinnOffsetHours utcMs dstStart dstEnd = 3 := by
  unfold tallinnOffsetHours
  by_cases h : dstStart ≤ utcMs ∧ utcMs < dstEnd
  · right; simp [h]
  · left; simp [h]

theorem tallinn_roundtrip_winter (utcMs dstStart dstEnd : Int) (hw : utcMs < dstStart) :
    parseTallinnUtc (toLocalMs utcMs 2) dstStart dstEnd 2 = some utcMs := by
  unfold parseTallinnUtc toLocalMs tallinnOffsetHours
  have hnot : ¬ (dstStart ≤ utcMs ∧ utcMs < dstEnd) := by omega
  have heq : utcMs + 2 * hourMs - 2 * hourMs = utcMs := by omega
  simp [heq, hnot]

theorem tallinn_roundtrip_summer (utcMs dstStart dstEnd : Int)
    (hs₁ : dstStart ≤ utcMs) (hs₂ : utcMs < dstEnd) :
    parseTallinnUtc (toLocalMs utcMs 3) dstStart dstEnd 3 = some utcMs := by
  unfold parseTallinnUtc toLocalMs tallinnOffsetHours
  have hin : dstStart ≤ utcMs ∧ utcMs < dstEnd := ⟨hs₁, hs₂⟩
  have heq : utcMs + 3 * hourMs - 3 * hourMs = utcMs := by omega
  simp [heq, hin]

/-- The skipped spring-forward hour (`03:00–03:59` local on the last Sunday of March)
    has no valid UTC representation under either `+02:00` or `+03:00`. -/
theorem spring_forward_gap_unmapped (localMs dstStart dstEnd : Int)
    (hg₁ : dstStart + 2 * hourMs ≤ localMs)
    (hg₂ : localMs < dstStart + 3 * hourMs)
    (hdst : dstStart + hourMs ≤ dstEnd) :
    parseTallinnUtc localMs dstStart dstEnd 2 = none ∧
      parseTallinnUtc localMs dstStart dstEnd 3 = none := by
  unfold parseTallinnUtc tallinnOffsetHours hourMs at *
  constructor
  · simp only [true_or, ↓reduceIte]
    have h2 : dstStart ≤ localMs - 7200000 ∧ localMs - 7200000 < dstEnd := by omega
    simp [h2]
  · simp only [or_true, ↓reduceIte]
    have h3 : ¬ (dstStart ≤ localMs - 10800000 ∧ localMs - 10800000 < dstEnd) := by omega
    simp [h3]

end GantClub.TallinnDst
