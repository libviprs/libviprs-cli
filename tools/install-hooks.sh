#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
chmod +x tools/gate.sh tools/hooks/pre-commit tools/hooks/pre-push
git config core.hooksPath tools/hooks
echo "hooks: core.hooksPath = tools/hooks (gates run through busfactory depot, see tools/gate.sh)"
