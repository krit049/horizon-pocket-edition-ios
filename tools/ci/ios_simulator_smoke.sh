#!/bin/bash
# The app's start in the iOS Simulator, checked before any phone sees it (IOS-SYNC.md): it is installed
# in a fresh iPhone simulator and launched, and after a while its logs must show Starling's own start
# (its log opened, the iOS layer's start line, the renderer starting or saying why it can't), with no
# panic in stderr and no crash report. GitHub's macOS machines may give the Simulator no Metal device:
# then the renderer's "No Metal graphics device" is what the start reaches, which still proves every
# step before it.
# A fresh install starts in the launcher (M1), whose log is its own beside the game's
# (Starling/launcher/logs): then the launcher's start and first frame are what the start must reach,
# and the game's checks below don't apply.
# HORIZON_LAUNCHER_AUTOPLAY=1 drives the launcher's Play once it drew (nothing taps in a Simulator):
# then the game's start must follow in this same process, and both sides are read.
#   tools/ci/ios_simulator_smoke.sh path/to/HorizonPE.app [CATALOG_MODS]
# With CATALOG_MODS (`id@version,id@version`, the mods the app was built with:
# tools/ios_native_sdk.py), the start must also say it read each mod's package from the bundle.
#   tools/ci/ios_simulator_smoke.sh --boot
# only starts that simulator and returns: ios.yml does so while the app is bundled, as a Simulator
# just started took 2 to 12 minutes more to take the app (installing after its own first start).
# The check above is the same either way.
set -euo pipefail
device=$(xcrun simctl list devices available -j | python3 -c '
import json, sys
devices = json.load(sys.stdin)["devices"]
phones = [d for runtime, list_ in devices.items() if "iOS" in runtime for d in list_ if d["name"].startswith("iPhone")]
print(phones[-1]["udid"] if phones else "")
')
test -n "$device" || { echo '::error::no iPhone simulator on this machine'; exit 1; }
if [ "${1:-}" = --boot ]; then
  echo "Simulator: $device, started while the app is bundled"
  # Not a failure here: the check boots it again and fails there if it cannot.
  xcrun simctl boot "$device" || echo "::warning::the Simulator did not start now; the check starts it"
  exit 0
fi
app=$1
catalog_mods=${2:-}
bundle=dev.horizon.pocketedition
# The launcher's Play is driven itself (see above).
autoplay=1
echo "Simulator: $device"
# Already started (--boot) or not: either way it is waited for until it has.
xcrun simctl boot "$device" || true
xcrun simctl bootstatus "$device" -b
xcrun simctl install "$device" "$app"
launch_marker=$(mktemp)
trap 'rm -f "$launch_marker"' EXIT
# Voice chat's calls into the system are gone through once at the start (the microphone allowed
# beforehand, so no prompt waits for a tap nobody makes).
xcrun simctl privacy "$device" grant microphone "$bundle" || true
SIMCTL_CHILD_HORIZON_VOICE_SELFTEST=1 SIMCTL_CHILD_HORIZON_LAUNCHER_AUTOPLAY=$autoplay xcrun simctl launch "$device" "$bundle"
sleep 120
data=$(xcrun simctl get_app_container "$device" "$bundle" data)
logs="$data/Documents/logs"
game_log="$logs/latest.log"
launcher_logs="$data/Library/Application Support/Starling/launcher/logs"
# A slow machine gets more time: a Simulator's first start can take minutes there, and after two
# the log had only its first lines, which read as a start that never drew (it passed when run
# again). The start is read once its log says the title screen is being made (or the launcher drew
# its first frame, without autoplay), or it stopped, or five more minutes have gone.
settled() {
  grep -q 'panicked at' "$logs/stderr.log" 2>/dev/null && return 0
  # Play hands off in-process. The process logger may still write to the launcher log.
  if grep -qF 'Horizon: iOS, game folder' "$launcher_logs/latest.log" 2>/dev/null; then
    game_log="$launcher_logs/latest.log"
  fi
  grep -qF 'Horizon: loading the title artwork'  "$game_log" 2>/dev/null     && grep -qF 'Horizon voice self-test: done' "$game_log" 2>/dev/null && return 0
  [ -z "$autoplay" ] && grep -qF 'Horizon: the launcher drew its first frame' "$launcher_logs/latest.log" 2>/dev/null
}
waited=120
until settled || [ $waited -ge 420 ]; do
  sleep 15
  waited=$((waited + 15))
done
echo "The start was read $waited seconds in."
echo "::group::stderr.log"; cat "$logs/stderr.log" 2>/dev/null || true; echo "::endgroup::"
echo "::group::latest.log"; cat "$game_log" 2>/dev/null || true; echo "::endgroup::"
echo "::group::launcher.log"; cat "$launcher_logs/latest.log" 2>/dev/null || true; echo "::endgroup::"
failed=0
# The Simulator's GPU is not of Apple's family 4, so wgpu gives it 15 inter-stage shader variables
# where every iPhone iOS 16 runs on (A11 and later) has 31: the renderer's pipelines stop there,
# in the Simulator only. Any other panic is the app's.
simulator_limit='max_inter_stage_shader_variables` limit (15)'
simulator_stop=0
if grep -qF "$simulator_limit" "$logs/stderr.log" 2>/dev/null; then
  simulator_stop=1
  echo "The Simulator's own shader-variable limit stopped the renderer's pipelines, as expected there."
elif grep -q 'panicked at' "$logs/stderr.log" 2>/dev/null; then
  echo '::error::the app panicked in the Simulator (stderr.log above)'
  failed=1
fi
ran_launcher=0
if grep -qF 'Horizon: iOS, launcher over game folder' "$launcher_logs/latest.log" 2>/dev/null; then
  echo 'The app started in the launcher.'
  ran_launcher=1
  if ! grep -qF 'Horizon: the launcher drew its first frame' "$launcher_logs/latest.log" 2>/dev/null; then
    echo "::error::the launcher did not draw its first frame (launcher.log above)"
    failed=1
  fi
fi
# Without the launcher (the game first), or after its Play (autoplay): the game's start.
if [ $ran_launcher = 0 ] || [ -n "$autoplay" ]; then
  # The app here has no game files (they are fetched on the phone), so from the 0.9.0 engine on the
  # start ends on the setup screen, drawn by the loading screen's own small renderer: its first
  # frame is as far as it goes. (With game files the game's renderer follows, and stops at the
  # Simulator's limit above.)
  if ! grep -qE 'Horizon: loading screen shown|Horizon renderer: creating the pipelines' "$game_log" 2>/dev/null; then
    echo "::error::the game did not draw its loading screen (latest.log above)"
    failed=1
  fi
  if ! grep -q 'Horizon renderer: device ready' "$game_log" 2>/dev/null; then
    echo "::error::the renderer got no device (latest.log above)"
    failed=1
  fi
  # Voice chat's self-test went through every call without the system refusing one as unknown
  # (what a machine with no microphone answers is shown, not judged).
  grep -F 'Horizon voice self-test' "$game_log" 2>/dev/null | sed 's/^/  /' || true
  if ! grep -qF 'Horizon voice self-test: done' "$game_log" 2>/dev/null; then
    echo "::error::voice chat's self-test did not finish (latest.log above)"
    failed=1
  fi
  if ! grep -qE 'Horizon: iOS, game folder' "$game_log" 2>/dev/null; then
    echo "::error::Starling's start did not reach its log (latest.log above)"
    failed=1
  fi
fi
if [ -n "$catalog_mods" ]; then
  if grep -q 'the mods this app was built with are left out' "$logs/stderr.log" 2>/dev/null; then
    echo '::error::the app left out the mods it was built with (stderr.log above)'
    failed=1
  fi
  built=$(grep -F 'Horizon: mods built into this app:' "$logs/stderr.log" 2>/dev/null || true)
  for mod in ${catalog_mods//,/ }; do
    if case "$built" in *"${mod%%@*} ${mod#*@}"*) false ;; *) true ;; esac; then
      echo "::error::the app did not say it was built with $mod (stderr.log above)"
      failed=1
    fi
  done
fi
crashes=$(find "$HOME/Library/Logs/DiagnosticReports" -newer "$launch_marker" -name 'Starling*' 2>/dev/null || true)
if [ -n "$crashes" ]; then
  while IFS= read -r report; do
    echo "::group::$report"
    head -120 "$report"
    echo "::endgroup::"
  done <<< "$crashes"
  # The Simulator-only stop above ends the app too.
  if [ $simulator_stop = 0 ]; then
    echo '::error::the app crashed in the Simulator (reports above)'
    failed=1
  fi
fi
# (Listed whole, then searched without a pipe: a search that stops at its first match closes the
# pipe on whatever writes to it, and that "Broken pipe" was read here as the app having left.)
services=$(xcrun simctl spawn "$device" launchctl list 2>/dev/null || true)
if case "$services" in *"UIKitApplication:$bundle"*) true ;; *) false ;; esac; then
  echo 'The app is still running.'
elif [ $simulator_stop = 1 ]; then
  echo "The app stopped at the Simulator's limit."
else
  # Two minutes in, a start that got this far and then left is a crash or an exit nobody asked for.
  echo '::error::the app is no longer running'
  failed=1
fi
# The job log lives on a host this repo's tooling cannot read back: on failure, the logs' own last
# lines go into annotations (one per file) so a failed start can still be read.
if [ $failed = 1 ]; then
  for f in "$launcher_logs/latest.log" "$game_log" "$logs/stderr.log"; do
    [ -f "$f" ] || continue
    excerpt=$(tail -6 "$f" 2>/dev/null | sed ':a;N;$!ba;s/\n/%0A/g' || true)
    if [ -n "$excerpt" ]; then echo "::error::tail ${f##*/}: %0A$excerpt"; fi
  done
fi
xcrun simctl shutdown "$device" || true
exit $failed
