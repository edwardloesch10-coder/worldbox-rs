#!/bin/bash
# Runs the game on this computer and opens it in the browser. Worlds and characters are kept in
# data/local-game.json, so they are still there next time. PORT=8081 ./play.sh for another port.
cd "$(dirname "$0")" || exit 1
export PORT="${PORT:-8080}"
export PUBLIC_BASE_URL="http://localhost:$PORT"
export WORLDBOX_SAVE_FILE="${WORLDBOX_SAVE_FILE:-$PWD/data/local-game.json}"
export MAX_OPEN_WORLDS="${MAX_OPEN_WORLDS:-12}"
URL="http://localhost:$PORT/?world=norcal-town&api=http://localhost:$PORT"
if curl -s -o /dev/null -m 2 "http://localhost:$PORT/api/ways"; then
  echo "Already running: $URL"
  [ -z "$NO_OPEN" ] && open "$URL"
  exit 0
fi
export PATH="$HOME/.cargo/bin:$PATH"
[ -x target/release/worldbox-server ] || cargo build -p worldbox-server --release || exit 1
[ -z "$NO_OPEN" ] && (sleep 2; open "$URL") &
exec ./target/release/worldbox-server web
