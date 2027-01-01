/-
  Formal specification and machine-checked proofs for authentication, RBAC,
  single-use OAuth flow consumption, and optimistic If-Match locking.

  Mirrors:
  - backend/src/member/http.rs (effective_role, role change guards)
  - backend/src/member/store.rs (single-use take_oauth_flow)
  - backend/src/store.rs (optimistic If-Match versioning)
-/

namespace GantClub.AuthRbac

inductive MemberRole where
  | member
  | admin
  deriving DecidableEq, Repr

/-- Exact model of `MemberService::effective_role`. -/
def effectiveRole (envAdmins : List String) (email : String) (dbRole : MemberRole) : MemberRole :=
  if dbRole = .admin ∨ email ∈ envAdmins then .admin else .member

inductive RoleChangeResult where
  | allowed
  | forbidden
  | cannotSelfDemote
  deriving DecidableEq, Repr

/-- Exact model of `POST /api/member/role` authorization checks. -/
def authorizeRoleChange (envAdmins : List String) (actorEmail : String) (actorDbRole : MemberRole)
    (targetEmail : String) (nextRole : MemberRole) : RoleChangeResult :=
  if effectiveRole envAdmins actorEmail actorDbRole ≠ .admin then
    .forbidden
  else if targetEmail = actorEmail ∧ nextRole ≠ .admin then
    .cannotSelfDemote
  else
    .allowed

theorem env_admin_always_admin (envAdmins : List String) (email : String) (dbRole : MemberRole)
    (h : email ∈ envAdmins) :
    effectiveRole envAdmins email dbRole = .admin := by
  unfold effectiveRole
  simp [h]

theorem non_admin_cannot_change_role (envAdmins : List String) (actorEmail : String)
    (actorDbRole : MemberRole) (targetEmail : String) (nextRole : MemberRole)
    (h : effectiveRole envAdmins actorEmail actorDbRole = .member) :
    authorizeRoleChange envAdmins actorEmail actorDbRole targetEmail nextRole = .forbidden := by
  unfold authorizeRoleChange
  simp [h]

theorem admin_cannot_self_demote (envAdmins : List String) (actorEmail : String)
    (actorDbRole : MemberRole)
    (h : effectiveRole envAdmins actorEmail actorDbRole = .admin) :
    authorizeRoleChange envAdmins actorEmail actorDbRole actorEmail .member = .cannotSelfDemote := by
  unfold authorizeRoleChange
  simp [h]

/-- Single-use OAuth flow store modeled as a finite list of active tokens. -/
def takeFlow (store : List String) (tok : String) : Option (List String) :=
  if tok ∈ store then
    some (store.filter (fun t => t ≠ tok))
  else
    none

theorem oauth_flow_single_use (store : List String) (tok : String) (nextStore : List String)
    (h : takeFlow store tok = some nextStore) :
    takeFlow nextStore tok = none := by
  unfold takeFlow at h ⊢
  by_cases hmem : tok ∈ store
  · simp only [hmem, ↓reduceIte, Option.some.injEq] at h
    subst h
    have hnot : tok ∉ store.filter (fun t => t ≠ tok) := by
      simp [List.mem_filter]
    simp only [hnot, ↓reduceIte]
  · simp [hmem] at h

/-- Optimistic concurrency control (`If-Match`) for catalog mutations. -/
structure Versioned (α : Type) where
  version : Nat
  value : α
  deriving DecidableEq, Repr

def applyIfMatch {α : Type} (cur : Versioned α) (expectedVersion : Nat) (next : α) :
    Option (Versioned α) :=
  if cur.version = expectedVersion then
    some { version := cur.version + 1, value := next }
  else
    none

theorem if_match_no_lost_update {α : Type} (cur : Versioned α) (expected : Nat)
    (v₁ v₂ : α) (after₁ : Versioned α)
    (h₁ : applyIfMatch cur expected v₁ = some after₁) :
    applyIfMatch after₁ expected v₂ = none := by
  unfold applyIfMatch at h₁ ⊢
  by_cases h : cur.version = expected
  · simp only [h, ↓reduceIte, Option.some.injEq] at h₁
    subst h₁
    simp
  · simp [h] at h₁

end GantClub.AuthRbac
