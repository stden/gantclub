#!/usr/bin/env bash
set -euo pipefail

export PATH="$HOME/.elan/bin:$PATH"

if ! command -v lake >/dev/null 2>&1; then
    echo "Install elan (https://elan.lean-lang.org) to run the Aeneas Lean 4 proofs." >&2
    exit 1
fi

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
aeneas_dir="$repo_root/formal/aeneas"
lean_dir="$aeneas_dir/lean"

if grep -rnE '\b(sorry|axiom)\b' "$lean_dir/GantClubAeneas" "$lean_dir/GantClubAeneas.lean"; then
    echo "Aeneas proof check failed: forbidden 'sorry' or 'axiom' keyword found." >&2
    exit 1
fi

# When Charon + Aeneas are installed locally, verify extracted Lean matches real Rust source.
if command -v charon >/dev/null 2>&1 && command -v aeneas >/dev/null 2>&1; then
    toolchain="${AENEAS_RUST_TOOLCHAIN:-nightly-2026-11-25}"
    sysroot="$(rustc +"$toolchain" --print sysroot)"
    tmpdir="$(mktemp -d)"
    trap 'rm -rf "$tmpdir"' EXIT
    (cd "$aeneas_dir/rust" && RUSTUP_TOOLCHAIN="$toolchain" \
        CARGO_TARGET_DIR="$tmpdir/target" \
        LD_LIBRARY_PATH="$sysroot/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" \
        charon cargo --preset=aeneas --dest-file "$tmpdir/gantclub_availability.llbc" -- --manifest-path Cargo.toml >/dev/null)
    aeneas -backend lean -dest "$tmpdir/out_avail" "$tmpdir/gantclub_availability.llbc" >/dev/null
    diff -u "$lean_dir/GantClubAeneas/GantclubAvailability.lean" "$tmpdir/out_avail/GantclubAvailability.lean"

    (cd "$repo_root" && RUSTUP_TOOLCHAIN="$toolchain" \
        LD_LIBRARY_PATH="$sysroot/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" \
        charon rustc --preset=aeneas --dest-file "$tmpdir/gantclub_verified_rules.llbc" \
        -- --crate-type=lib --crate-name=gantclub_verified_rules formal/aeneas/rust_rules_entry.rs >/dev/null)
    aeneas -backend lean -dest "$tmpdir/out_rules" "$tmpdir/gantclub_verified_rules.llbc" >/dev/null
    diff -u "$lean_dir/GantClubAeneas/VerifiedRules.lean" "$tmpdir/out_rules/GantclubVerifiedRules.lean"
fi

cd "$lean_dir"
exec lake build
