#!/usr/bin/env bash
set -euo pipefail

if ! command -v bazel >/dev/null; then
    echo "Install Bazelisk as bazel to run the Rattle checks." >&2
    exit 1
fi

# A symlink on PATH can point into an existing bootstrapped checkout.
if [[ -z ${RATTLE_DIR:-} ]] && command -v rattle >/dev/null; then
    compiler=$(realpath "$(command -v rattle)")
    RATTLE_DIR=${compiler%/build/rattle}
fi
if [[ -z ${RATTLE_DIR:-} || ! -f $RATTLE_DIR/MODULE.bazel || ! -x $RATTLE_DIR/build/rattle ]]; then
    echo "Set RATTLE_DIR to the Rattle module containing MODULE.bazel and build/rattle (see README.md)." >&2
    exit 1
fi

rattle_dir=$(realpath "$RATTLE_DIR")
cd "$(dirname "$0")/../backend"
# Use the default output group, which includes the theorem and typing checks.
exec bazel --ignore_all_rc_files build --override_module="rattle=$rattle_dir" \
    --symlink_prefix=/ --lockfile_mode=off --show_result=0 //:availability
