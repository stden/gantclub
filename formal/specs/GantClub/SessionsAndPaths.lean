/-
  Formal specification and machine-checked proofs for:
  - Image preview filename validation (anti-path-traversal)
  - Session expiry and empty-user rejection
  - OTP issuance cap per email address

  Mirrors:
  - backend/src/admin_http.rs (preview_image)
  - backend/src/auth.rs (verify_session)
  - backend/src/member/email.rs (member_email_codes cap of 6)
-/

namespace GantClub.SessionsAndPaths

/-- Character predicate matching `preview_image` allowlist in `backend/src/admin_http.rs`. -/
def isAllowedPreviewChar (c : Char) : Bool :=
  c.isLower || c.isDigit || c == '-' || c == '.'

/-- Returns true when no adjacent pair of characters is `".."`. -/
def hasNoDotDot : List Char → Bool
  | [] => true
  | [_] => true
  | c₁ :: c₂ :: rest =>
    if c₁ == '.' && c₂ == '.' then false
    else hasNoDotDot (c₂ :: rest)

/-- Character-list model of `preview_image` filename validation. -/
def validPreviewName (cs : List Char) : Bool :=
  cs.all isAllowedPreviewChar && hasNoDotDot cs

theorem allowedPreviewChar_ne_slash (c : Char) (h : isAllowedPreviewChar c = true) :
    c ≠ '/' := by
  intro heq
  subst heq
  simp [isAllowedPreviewChar] at h

theorem allowedPreviewChar_ne_backslash (c : Char) (h : isAllowedPreviewChar c = true) :
    c ≠ '\\' := by
  intro heq
  subst heq
  simp [isAllowedPreviewChar] at h

theorem validPreviewName_no_slash (cs : List Char) (h : validPreviewName cs = true) :
    '/' ∉ cs := by
  unfold validPreviewName at h
  simp only [Bool.and_eq_true, List.all_eq_true] at h
  intro hmem
  exact allowedPreviewChar_ne_slash '/' (h.1 '/' hmem) rfl

theorem validPreviewName_no_backslash (cs : List Char) (h : validPreviewName cs = true) :
    '\\' ∉ cs := by
  unfold validPreviewName at h
  simp only [Bool.and_eq_true, List.all_eq_true] at h
  intro hmem
  exact allowedPreviewChar_ne_backslash '\\' (h.1 '\\' hmem) rfl

theorem validPreviewName_no_dotdot (cs : List Char) (h : validPreviewName cs = true) :
    hasNoDotDot cs = true := by
  unfold validPreviewName at h
  simp only [Bool.and_eq_true] at h
  exact h.2

/-- Model of the expiration and empty-username check in `verify_session`. -/
def verifySessionExpiry (username : String) (expMs nowMs : Int) : Option String :=
  if username.isEmpty || nowMs > expMs then none else some username

theorem session_expired_rejected (username : String) (expMs nowMs : Int) (h : expMs < nowMs) :
    verifySessionExpiry username expMs nowMs = none := by
  unfold verifySessionExpiry
  have hgt : nowMs > expMs := by omega
  simp [hgt]

theorem session_empty_user_rejected (expMs nowMs : Int) :
    verifySessionExpiry "" expMs nowMs = none := by
  unfold verifySessionExpiry
  simp

/-- Model of the PostgreSQL OTP guard in `MemberEmailService::start` (max 6 active codes). -/
def canIssueOtp (activeCount : Nat) (recentExists : Bool) : Bool :=
  !recentExists && decide (activeCount < 6)

theorem otp_cap_enforced (activeCount : Nat) (recentExists : Bool) (h : 6 ≤ activeCount) :
    canIssueOtp activeCount recentExists = false := by
  unfold canIssueOtp
  have hnot : ¬ (activeCount < 6) := by omega
  simp [hnot]

theorem otp_recent_blocks_resend (activeCount : Nat) :
    canIssueOtp activeCount true = false := by
  unfold canIssueOtp
  simp

end GantClub.SessionsAndPaths
