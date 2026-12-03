# Sourced by the scripts of the safety net (golden.sh, golden-images.sh,
# play-test.sh, soak-nightly.sh, frame-bench.sh, long-play.sh,
# look-compare.sh): they check the original's game, so a project's content
# set laid over the install by the environment (S2_CONTENT_DIR,
# docs/extending.md) is taken off first; its scripts and maps would change
# the hashes and the pictures, and only on the side that sees the variable.
if [[ -n "${S2_CONTENT_DIR:-}" ]]; then
  echo "$(basename "$0"): S2_CONTENT_DIR ($S2_CONTENT_DIR) is not used here" >&2
fi
unset S2_CONTENT_DIR
