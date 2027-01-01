/-
  Formal specification and machine-checked proofs for:
  - Site text override resolution and reset round-trip
  - ICS text escaping (prevents CRLF/LF VEVENT property injection)
  - Draft article exclusion from public feeds (sitemap / RSS / llms-full)
  - Local Ollama catalog exclusion of `:cloud` and `remote_host` entries

  Mirrors:
  - src/lib/site-texts.ts & backend/src/site_texts.rs
  - src/lib/calendar.ts (escapeIcsText)
  - src/lib/sitemap.ts & src/lib/ai-feeds.ts
  - src/lib/ollama.ts & backend/src/ollama.rs
-/

namespace GantClub.CatalogAndFeeds

/-- Site text lookup returning an override if present, otherwise the default string. -/
def resolveSiteText (overrides : List (String × String)) (defaults : String → String)
    (key : String) : String :=
  match overrides.find? (fun p => p.1 == key) with
  | some (_, v) => if v.isEmpty then defaults key else v
  | none => defaults key

/-- Resetting a key removes every override entry for that key. -/
def resetOverride (overrides : List (String × String)) (key : String) : List (String × String) :=
  overrides.filter (fun p => p.1 ≠ key)

theorem resolveSiteText_nonempty (overrides : List (String × String)) (defaults : String → String)
    (key : String) (hd : (defaults key).isEmpty = false) :
    (resolveSiteText overrides defaults key).isEmpty = false := by
  unfold resolveSiteText
  cases overrides.find? (fun p => p.1 == key) with
  | none => exact hd
  | some pair =>
    by_cases hv : pair.2.isEmpty = true
    · simp [hv, hd]
    · simp [hv]

theorem reset_restores_default (overrides : List (String × String)) (defaults : String → String)
    (key : String) :
    resolveSiteText (resetOverride overrides key) defaults key = defaults key := by
  unfold resolveSiteText resetOverride
  have hnone : (overrides.filter (fun p => decide (p.1 ≠ key))).find? (fun p => p.1 == key) = none := by
    induction overrides with
    | nil => rfl
    | cons hd tl ih =>
      simp only [List.filter_cons]
      by_cases hne : hd.1 ≠ key
      · have hbeq : (hd.1 == key) = false := beq_eq_false_iff_ne.mpr hne
        simp [hne, hbeq]
      · simp [hne]
  rw [hnone]

/-- Character-level model of `escapeIcsText` in `src/lib/calendar.ts`. -/
def escapeIcsChars : List Char → List Char
  | [] => []
  | c :: cs =>
    if c = '\\' then '\\' :: '\\' :: escapeIcsChars cs
    else if c = ';' then '\\' :: ';' :: escapeIcsChars cs
    else if c = ',' then '\\' :: ',' :: escapeIcsChars cs
    else if c = '\n' ∨ c = '\r' then '\\' :: 'n' :: escapeIcsChars cs
    else c :: escapeIcsChars cs

theorem escapeIcsChars_no_raw_newline (cs : List Char) :
    '\n' ∉ escapeIcsChars cs ∧ '\r' ∉ escapeIcsChars cs := by
  induction cs with
  | nil => simp [escapeIcsChars]
  | cons c rest ih =>
    simp only [escapeIcsChars]
    by_cases h1 : c = '\\'
    · subst h1; simp [ih.1, ih.2]
    · by_cases h2 : c = ';'
      · subst h2; simp [ih.1, ih.2]
      · by_cases h3 : c = ','
        · subst h3; simp [ih.1, ih.2]
        · by_cases h4 : c = '\n' ∨ c = '\r'
          · simp [h1, h2, h3, h4, ih.1, ih.2]
          · simp only [not_or] at h4
            have hn : c ≠ '\n' := h4.1
            have hr : c ≠ '\r' := h4.2
            simp only [h1, h2, h3, hn, hr, or_self, ↓reduceIte, List.mem_cons, not_or]
            exact ⟨⟨fun heq => hn heq.symm, ih.1⟩, ⟨fun heq => hr heq.symm, ih.2⟩⟩

inductive ArticleStatus where
  | published
  | draft
  deriving DecidableEq, Repr

structure ArticleItem where
  slug : String
  status : ArticleStatus
  deriving DecidableEq, Repr

def publishedArticles (items : List ArticleItem) : List ArticleItem :=
  items.filter (fun a => a.status == .published)

theorem publishedFeed_excludes_drafts (items : List ArticleItem) (a : ArticleItem)
    (h : a.status = .draft) :
    a ∉ publishedArticles items := by
  unfold publishedArticles
  intro hmem
  simp only [List.mem_filter, beq_iff_eq] at hmem
  rw [h] at hmem
  exact ArticleStatus.noConfusion hmem.2

structure ModelEntry where
  name : String
  hasRemoteHost : Bool
  isCloudTag : Bool
  deriving DecidableEq, Repr

def isLocalModel (m : ModelEntry) : Bool :=
  !m.name.isEmpty && !m.hasRemoteHost && !m.isCloudTag

def filterLocalModels (models : List ModelEntry) : List ModelEntry :=
  models.filter isLocalModel

theorem localOllamaFilter_excludes_remote_and_cloud (models : List ModelEntry) (m : ModelEntry)
    (h : m ∈ filterLocalModels models) :
    m.name.isEmpty = false ∧ m.hasRemoteHost = false ∧ m.isCloudTag = false := by
  unfold filterLocalModels isLocalModel at h
  simp only [List.mem_filter, Bool.and_eq_true, Bool.not_eq_true'] at h
  exact ⟨h.2.1.1, h.2.1.2, h.2.2⟩

end GantClub.CatalogAndFeeds
