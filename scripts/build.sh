#!/usr/bin/env sh
set -eu

if [ ! -d "web/node_modules" ]; then
  npm --prefix web ci
fi

npm --prefix web run build
worker-build --release
