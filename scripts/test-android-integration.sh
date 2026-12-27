#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/../app"
log="$(mktemp)"
trap 'rm -f -- "$log"' EXIT

# Flutter 3.47 uses DDS for the integration_test golden-file service. Retry
# once if DDS alone failed to start before the device ran any tests.
run_engine_test() {
  flutter test integration_test/mobile_engine_test.dart -d emulator-5554 --reporter github
}

if run_engine_test > "$log" 2>&1; then
  cat "$log"
elif grep -Fq 'mobile_engine_test.dart": Failed to start Dart Development Service' "$log" &&
     grep -Fq '::error::0 tests passed, 1 failed.' "$log"; then
  echo "::warning::Dart Development Service failed to start. Retrying the Android integration test once."
  run_engine_test
else
  cat "$log"
  exit 1
fi
