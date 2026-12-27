#!/usr/bin/env bash
set -euo pipefail

cargo about generate --locked --config about.toml licenses.hbs -o THIRD_PARTY_LICENSES.html
