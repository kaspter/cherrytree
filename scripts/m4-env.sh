# Shared build environment for the M4 GPUI tasks.
# Source this file instead of passing per-command overrides:
#   source scripts/m4-env.sh
#
# Keep every worker on the exact same target directory and RUSTFLAGS so Cargo
# does not invalidate GPUI build fingerprints and trigger full rebuilds.
# Serialize builds when multiple workers share the target (locks avoid races,
# CARGO_BUILD_JOBS=1 avoids lld memory spikes).

export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="/home/user/Doubao/chats/38461984709403650/cherrytree/spikes/gpui_linux/target"
export RUSTFLAGS="-L /tmp/ct-ui-lib"
export CARGO_BUILD_JOBS=1
export CARGO_NET_OFFLINE=true
