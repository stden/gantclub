import Lake
open Lake DSL

package «gantclub_aeneas» where
  leanOptions := #[⟨`weak.linter.dupNamespace, false⟩]

require aeneas from git
  "https://github.com/AeneasVerif/aeneas.git" @ "f06cd91e15348b9f52dd41a932ba96f5c3cfbb95" / "backends/lean"

@[default_target]
lean_lib «GantClubAeneas» where
