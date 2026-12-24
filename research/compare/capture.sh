#!/bin/bash
# Record clean runs and deliberate defects of eight small open source projects.
#
#   ./capture.sh OUT [PROJECT...]        all eight projects when none is named
#
# OUT/src/PROJECT is the checkout, OUT/logs/PROJECT.good1.log and so on are the captures.
# Needs git, network, and per project: cmake and a C compiler (zlib, lz4), go (cobra),
# uv (click), node and npm (express, commander), cargo with clippy (ripgrep, hexyl).
# The captures behind the published figures used cmake 3.28.3, go 1.27.5, uv 0.11.32,
# node 22.24.0, npm 10.9.9 and cargo 1.97.0 on Linux, 4 jobs. Allow about an hour in all.
#
# "Good" means unchanged code, not a passing build. Two projects failed tests in every
# captured run: commander (it is run with jest, which is not its test runner, "node --test"
# is; 109 test files fail to load) and hexyl (3 colour tests fail, probably because of NO_COLOR).
# The runs still repeat each other, which is all the comparison needs.
set -u
[ $# -ge 1 ] || { sed -n '2,5p' "$0"; exit 2; }
mkdir -p "$1/src" "$1/logs"
out=$(cd "$1" && pwd)
shift
export CI=true CARGO_TERM_COLOR=never NO_COLOR=1

projects="zlib cobra click express ripgrep hexyl commander lz4"

source_of() { # repository, commit
  case $1 in
    zlib) echo https://github.com/madler/zlib.git 3a4e51569cbdf19726935cd308e69d395d051935 ;;
    cobra) echo https://github.com/spf13/cobra.git 7e347144575b042e329f09a3d14110197f6d293a ;;
    click) echo https://github.com/pallets/click.git 656c391b60c93f2cb052967f7e9c66a8d678900d ;;
    express) echo https://github.com/expressjs/express.git 43fca52d28a422c8be48fd489cbd4f2d6152bab6 ;;
    ripgrep) echo https://github.com/BurntSushi/ripgrep.git 496a9db8afade4e21334133af92fabff15f7cf4e ;;
    hexyl) echo https://github.com/sharkdp/hexyl.git 6ecc29b9c8c84d08a7e860f7f69c22b113b480ea ;;
    commander) echo https://github.com/tj/commander.js.git 6d7d1143f1a681dae2116f216cf255212a6208f8 ;;
    lz4) echo https://github.com/lz4/lz4.git 20bcf738bbc2b0539146125c8eecb19e75d93736 ;;
  esac
}

runs_of() { # number of clean runs, then the defects
  case $1 in
    zlib) echo 6 dropstep dropfile ;; # dropfile here leaves out the last step, "ls -l"
    cobra) echo 6 dropstep skiptest ;;
    click) echo 6 dropstep skiptest dropfile ;;
    express) echo 6 dropstep skiptest dropfile ;;
    ripgrep) echo 6 dropstep skiptest droptarget ;;
    hexyl) echo 4 dropstep ;;
    commander) echo 4 dropstep dropfile ;;
    lz4) echo 4 dropstep ;;
  esac
}

fetch() {
  read -r url commit <<<"$(source_of "$1")"
  [ -d "$out/src/$1" ] || git clone --quiet "$url" "$out/src/$1" || return 1
  git -C "$out/src/$1" checkout --quiet "$commit" || return 1
  if [ "$1" = click ] && [ ! -d "$out/src/click/.venv" ]; then
    (cd "$out/src/click" && uv venv --quiet .venv &&
      uv pip install --quiet -p .venv -e . pytest pytest-xdist)
  fi
}

# Print a step the way a CI log does: a header with the command, its output, an end mark.
step() {
  echo "##[group]Run $*"
  "$@" 2>&1
  echo "##[endgroup]"
}

unless() { # unless DEFECT command...: the command runs in every run but that one
  [ "$defect" = "$1" ] || "${@:2}"
}

steps() { # project, defect
  defect=$2
  build=$out/build/$1
  cd "$out/src/$1" || return 1
  case $1 in
    zlib)
      rm -rf "$build" && mkdir -p "$build"
      step cmake -S . -B "$build" -DCMAKE_INSTALL_PREFIX="$build/inst"
      step cmake --build "$build" -j4
      unless dropstep step ctest --test-dir "$build"
      step cmake --install "$build"
      unless dropfile step ls -l "$build/inst/lib"
      ;;
    cobra)
      go clean -cache
      step go build -v ./...
      unless dropstep step go vet ./...
      case $defect in
        skiptest) step go test -v -count=1 -skip TestTraverseWithTwoSubcommands ./... ;;
        *) step go test -v -count=1 ./... ;;
      esac
      ;;
    click)
      step uv pip list -p .venv
      case $defect in
        skiptest) less=(--deselect tests/test_basic.py::test_basic_group) ;;
        dropfile) less=(--ignore=tests/test_chain.py) ;;
        *) less=() ;;
      esac
      step .venv/bin/python -m pytest -v -n 4 -p no:cacheprovider "${less[@]}" tests
      unless dropstep step uv build --wheel -o "$build"
      ;;
    express)
      rm -rf node_modules
      step npm install --no-audit --no-fund
      unless dropstep step npm run lint
      # The captured skiptest filter had two spaces before "charset" and matched nothing,
      # so that capture lacks no test. The space is corrected here and has not been run.
      case $defect in
        skiptest) less=(--grep "should set the correct charset for the Content-Type" --invert) ;;
        dropfile) less=(--ignore test/res.jsonp.js) ;;
        *) less=() ;;
      esac
      step npx mocha --require test/support/env --reporter spec --check-leaks "${less[@]}" \
        test/ test/acceptance/
      step npm pack --dry-run
      ;;
    ripgrep)
      rm -rf target
      step cargo build --locked
      unless dropstep step cargo clippy --locked
      case $defect in
        skiptest) step cargo test --locked --all -- --skip regression::r1319 ;;
        droptarget) step cargo test --locked --all --exclude globset ;;
        *) step cargo test --locked --all ;;
      esac
      ;;
    hexyl)
      rm -rf target
      step cargo build --locked
      step cargo test --locked
      unless dropstep step cargo doc --no-deps --locked
      ;;
    commander)
      rm -rf node_modules
      step npm ci --no-audit --no-fund
      case $defect in
        dropfile) step npx jest --verbose --testPathIgnorePatterns command.hook ;;
        *) step npx jest --verbose ;;
      esac
      unless dropstep step npm run check:type
      ;;
    lz4)
      step make clean
      step make -j4 V=1
      unless dropstep step make -C examples test
      step ls -l lib
      ;;
  esac
}

# Put the time in front of every line, as CI services do.
stamp() {
  python3 -I -u -c '
import datetime, sys
for line in sys.stdin.buffer:
    now = datetime.datetime.now(datetime.timezone.utc).replace(tzinfo=None)
    text = line.decode("utf-8", "replace").rstrip("\n")
    print(now.isoformat(timespec="microseconds") + "Z", text, flush=True)'
}

[ $# -gt 0 ] || set -- $projects
for project in "$@"; do
  [ -n "$(source_of "$project")" ] || { echo "unknown project: $project" >&2; exit 2; }
  fetch "$project" || { echo "cannot fetch $project" >&2; continue; }
  read -r clean defects <<<"$(runs_of "$project")"
  for ((i = 1; i <= clean; i++)); do
    (steps "$project" none) | stamp >"$out/logs/$project.good$i.log"
  done
  for name in $defects; do
    (steps "$project" "$name") | stamp >"$out/logs/$project.$name.log"
  done
  echo "$project: $clean clean runs, defects: $defects"
done
