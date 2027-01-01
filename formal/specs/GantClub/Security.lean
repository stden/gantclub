/-
  Formal specification and machine-checked proofs for security invariants:
  - Loopback-only Ollama URL guard (anti-SSRF)
  - JSON-LD `<` escaping (anti-XSS inside `<script type="application/ld+json">`)

  Mirrors:
  - src/lib/ollama.ts & backend/src/ollama.rs (isLoopbackOllamaUrl)
  - src/lib/site.ts (serializeJsonLd)
-/

namespace GantClub.Security

/-- Loopback-only check used before querying a local Ollama daemon. -/
def isLoopbackOllama (scheme host : String) : Bool :=
  decide (scheme = "http") &&
    (decide (host = "127.0.0.1") || decide (host = "localhost") || decide (host = "[::1]"))

theorem loopback_implies_http_and_local_host (scheme host : String)
    (h : isLoopbackOllama scheme host = true) :
    scheme = "http" ∧ (host = "127.0.0.1" ∨ host = "localhost" ∨ host = "[::1]") := by
  unfold isLoopbackOllama at h
  simp only [Bool.and_eq_true, Bool.or_eq_true, decide_eq_true_eq] at h
  refine ⟨h.1, ?_⟩
  rcases h.2 with (h1 | h2) | h3
  · exact Or.inl h1
  · exact Or.inr (Or.inl h2)
  · exact Or.inr (Or.inr h3)

theorem loopback_rejects_https (host : String) :
    isLoopbackOllama "https" host = false := by
  unfold isLoopbackOllama
  simp

theorem loopback_rejects_external_host (scheme host : String)
    (h1 : host ≠ "127.0.0.1") (h2 : host ≠ "localhost") (h3 : host ≠ "[::1]") :
    isLoopbackOllama scheme host = false := by
  unfold isLoopbackOllama
  simp [h1, h2, h3]

/-- Character-level escaping of `<` to `\u003c`, mirroring `serializeJsonLd`. -/
def escapeJsonLdChars : List Char → List Char
  | [] => []
  | c :: cs =>
    if c = '<' then
      '\\' :: 'u' :: '0' :: '0' :: '3' :: 'c' :: escapeJsonLdChars cs
    else
      c :: escapeJsonLdChars cs

theorem escapeJsonLdChars_no_lt (cs : List Char) :
    '<' ∉ escapeJsonLdChars cs := by
  induction cs with
  | nil => simp [escapeJsonLdChars]
  | cons c rest ih =>
    simp only [escapeJsonLdChars]
    by_cases h : c = '<'
    · subst h
      simp [ih]
    · simp only [h, ↓reduceIte, List.mem_cons]
      intro hor
      cases hor with
      | inl heq => exact h heq.symm
      | inr hrest => exact ih hrest

theorem escapeJsonLdChars_preserves_safe (cs : List Char) (h : '<' ∉ cs) :
    escapeJsonLdChars cs = cs := by
  induction cs with
  | nil => rfl
  | cons c rest ih =>
    simp only [List.mem_cons, not_or] at h
    have hne : c ≠ '<' := fun heq => h.1 heq.symm
    simp [escapeJsonLdChars, hne, ih h.2]

end GantClub.Security
