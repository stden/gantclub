/-
  Formal specification and machine-checked proofs for event scheduling,
  partitioning, display status transitions, and calendar/offer eligibility.

  Mirrors:
  - src/lib/events.ts (isPastAt, partitionSchedule, getEventStatus, getTicketOffer)
  - src/lib/calendar.ts (getEventCalendarUrl)
-/

namespace GantClub.Schedule

inductive EventStatus where
  | scheduled
  | rescheduled
  | completed
  | cancelled
  | postponed
  deriving DecidableEq, Repr

inductive DisplayStatus where
  | upcoming
  | registrationOpen
  | soldOut
  | inProgress
  | completed
  | cancelled
  | postponed
  deriving DecidableEq, Repr

inductive OfferAvailability where
  | available
  | soldOut
  deriving DecidableEq, Repr

structure ClubEvent where
  slug : String
  status : EventStatus
  startMs : Int
  startDay : String
  endMs : Option Int
  offers : List OfferAvailability
  deriving DecidableEq, Repr

def isPastAt (event : ClubEvent) (nowMs : Int) (nowDay : String) : Bool :=
  match event.status with
  | .postponed => false
  | .completed => true
  | _ =>
    match event.endMs with
    | some endMs => decide (nowMs ≥ endMs)
    | none => decide (nowDay > event.startDay)

def partitionSchedule (events : List ClubEvent) (nowMs : Int) (nowDay : String) :
    List ClubEvent × List ClubEvent :=
  events.foldr
    (fun event acc =>
      if isPastAt event nowMs nowDay then
        (acc.1, event :: acc.2)
      else
        (event :: acc.1, acc.2))
    ([], [])

def getEventStatus (event : ClubEvent) (nowMs : Int) (nowDay : String) : DisplayStatus :=
  match event.status with
  | .cancelled => .cancelled
  | .postponed => .postponed
  | .completed => .completed
  | .scheduled | .rescheduled =>
    let ended :=
      match event.endMs with
      | some endMs => decide (nowMs ≥ endMs)
      | none => decide (nowDay > event.startDay)
    if ended then
      .completed
    else if nowMs ≥ event.startMs then
      .inProgress
    else if event.offers.any (fun o => o == .available) then
      .registrationOpen
    else if !event.offers.isEmpty && event.offers.all (fun o => o == .soldOut) then
      .soldOut
    else
      .upcoming

def getTicketOfferAllowed (event : ClubEvent) (nowMs : Int) : Bool :=
  match event.status with
  | .scheduled | .rescheduled =>
    decide (nowMs < event.startMs) && event.offers.any (fun o => o == .available)
  | _ => false

def getEventCalendarAllowed (status : DisplayStatus) : Bool :=
  match status with
  | .completed | .cancelled | .postponed => false
  | _ => true

theorem partitionSchedule_length (events : List ClubEvent) (nowMs : Int) (nowDay : String) :
    (partitionSchedule events nowMs nowDay).1.length +
      (partitionSchedule events nowMs nowDay).2.length = events.length := by
  induction events with
  | nil => rfl
  | cons hd tl ih =>
    simp only [partitionSchedule, List.foldr_cons] at ih ⊢
    by_cases h : isPastAt hd nowMs nowDay = true
    · simp only [h, ↓reduceIte, List.length_cons]
      omega
    · simp only [h, Bool.false_eq_true, ↓reduceIte, List.length_cons]
      omega

theorem partitionSchedule_mem_iff (events : List ClubEvent) (nowMs : Int) (nowDay : String)
    (e : ClubEvent) :
    e ∈ (partitionSchedule events nowMs nowDay).1 ∨
      e ∈ (partitionSchedule events nowMs nowDay).2 ↔ e ∈ events := by
  induction events with
  | nil => simp [partitionSchedule]
  | cons hd tl ih =>
    simp only [partitionSchedule, List.foldr_cons] at ih ⊢
    by_cases h : isPastAt hd nowMs nowDay = true
    · simp only [h, ↓reduceIte, List.mem_cons]
      constructor
      · intro hor
        cases hor with
        | inl h1 => exact Or.inr (ih.mp (Or.inl h1))
        | inr h2 =>
          cases h2 with
          | inl heq => exact Or.inl heq
          | inr htl => exact Or.inr (ih.mp (Or.inr htl))
      · intro hor
        cases hor with
        | inl heq => exact Or.inr (Or.inl heq)
        | inr htl =>
          cases ih.mpr htl with
          | inl h1 => exact Or.inl h1
          | inr h2 => exact Or.inr (Or.inr h2)
    · simp only [h, Bool.false_eq_true, ↓reduceIte, List.mem_cons]
      constructor
      · intro hor
        cases hor with
        | inl h1 =>
          cases h1 with
          | inl heq => exact Or.inl heq
          | inr htl => exact Or.inr (ih.mp (Or.inl htl))
        | inr h2 => exact Or.inr (ih.mp (Or.inr h2))
      · intro hor
        cases hor with
        | inl heq => exact Or.inl (Or.inl heq)
        | inr htl =>
          cases ih.mpr htl with
          | inl h1 => exact Or.inl (Or.inr h1)
          | inr h2 => exact Or.inr h2

theorem partitionSchedule_sound_upcoming (events : List ClubEvent) (nowMs : Int) (nowDay : String)
    (e : ClubEvent) (h : e ∈ (partitionSchedule events nowMs nowDay).1) :
    isPastAt e nowMs nowDay = false := by
  induction events with
  | nil => simp [partitionSchedule] at h
  | cons hd tl ih =>
    simp only [partitionSchedule, List.foldr_cons] at ih h
    by_cases hp : isPastAt hd nowMs nowDay = true
    · simp only [hp, ↓reduceIte] at h
      exact ih h
    · simp only [hp, Bool.false_eq_true, ↓reduceIte, List.mem_cons] at h
      cases h with
      | inl heq => subst heq; exact Bool.eq_false_iff.mpr hp
      | inr htl => exact ih htl

theorem partitionSchedule_sound_past (events : List ClubEvent) (nowMs : Int) (nowDay : String)
    (e : ClubEvent) (h : e ∈ (partitionSchedule events nowMs nowDay).2) :
    isPastAt e nowMs nowDay = true := by
  induction events with
  | nil => simp [partitionSchedule] at h
  | cons hd tl ih =>
    simp only [partitionSchedule, List.foldr_cons] at ih h
    by_cases hp : isPastAt hd nowMs nowDay = true
    · simp only [hp, ↓reduceIte, List.mem_cons] at h
      cases h with
      | inl heq => subst heq; exact hp
      | inr htl => exact ih htl
    · simp only [hp, Bool.false_eq_true, ↓reduceIte] at h
      exact ih h

theorem partitionSchedule_disjoint (events : List ClubEvent) (nowMs : Int) (nowDay : String)
    (e : ClubEvent) (hup : e ∈ (partitionSchedule events nowMs nowDay).1) :
    e ∉ (partitionSchedule events nowMs nowDay).2 := by
  intro hpast
  have h1 := partitionSchedule_sound_upcoming events nowMs nowDay e hup
  have h2 := partitionSchedule_sound_past events nowMs nowDay e hpast
  rw [h1] at h2
  contradiction

theorem postponed_never_past (event : ClubEvent) (nowMs : Int) (nowDay : String)
    (h : event.status = .postponed) :
    isPastAt event nowMs nowDay = false := by
  simp [isPastAt, h]

theorem completed_always_past (event : ClubEvent) (nowMs : Int) (nowDay : String)
    (h : event.status = .completed) :
    isPastAt event nowMs nowDay = true := by
  simp [isPastAt, h]

theorem inactive_status_no_calendar (status : DisplayStatus)
    (h : status = .completed ∨ status = .cancelled ∨ status = .postponed) :
    getEventCalendarAllowed status = false := by
  rcases h with rfl | rfl | rfl <;> rfl

theorem inactive_status_no_offer (event : ClubEvent) (nowMs : Int)
    (h : event.status = .completed ∨ event.status = .cancelled ∨ event.status = .postponed) :
    getTicketOfferAllowed event nowMs = false := by
  unfold getTicketOfferAllowed
  rcases h with hs | hs | hs <;> simp [hs]

theorem completed_is_absorbing (event : ClubEvent) (endMs t₁ t₂ : Int) (day₁ day₂ : String)
    (hs : event.status = .scheduled)
    (hend : event.endMs = some endMs)
    (hle : t₁ ≤ t₂)
    (hc : getEventStatus event t₁ day₁ = .completed) :
    getEventStatus event t₂ day₂ = .completed := by
  unfold getEventStatus at hc ⊢
  simp only [hs, hend] at hc ⊢
  by_cases h1 : t₁ ≥ endMs
  · have h2 : t₂ ≥ endMs := by omega
    simp [h2]
  · simp only [h1, decide_false, Bool.false_eq_true, ↓reduceIte] at hc
    split at hc
    · contradiction
    · split at hc
      · contradiction
      · split at hc <;> contradiction

end GantClub.Schedule
