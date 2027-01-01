#!/bin/bash
# Record clean runs and deliberate defects of sixteen small open source projects.
#
#   sudo ./record.sh WORK LOGS                    every run of every project
#   sudo ./record.sh WORK LOGS zlib cobra.good1   one project, one run
#
# WORK is a new folder for checkouts, caches and builds, such as /work/trial. It must not lie
# below /home, /root or /tmp: those are hidden from the builds.
# LOGS receives PROJECT.good1.log and so on. It may lie anywhere.
# Two copies may run side by side, for different projects. All of it took about an hour that way.
#
# The projects are strangers' code, so this is how they run:
#   - as the user "builder", which has no rights and is made here if it does not exist;
#   - with a clean environment: no token, no name, nothing of yours;
#   - first "fetch", with network: clone the pinned commit and fill the package caches.
#     Install scripts of npm and composer are switched off there;
#   - then "record", without any network: this is where their code is built and tested.
#     The only exception is the run "coldcache", which is there to show downloads.
# Root is needed to change the user, to take the network away and to hide the folders.
#
# Needs git, python3, cmake, make, a C and C++ compiler, cargo with clippy, go, uv, node, npm,
# pnpm, java, mvn, php, composer, ruby and bundle. The header of every step that failed is
# printed at the end of its run: a clean run should print none.
# Behind a proxy: https_proxy, no_proxy and SSL_CERT_FILE are used for fetching, if they are set.
set -u
[ $# -ge 2 ] || { sed -n '2,11p' "$0"; exit 2; }
[ "$(id -u)" = 0 ] || { echo "run this as root: see the top of the script" >&2; exit 2; }
mkdir -p "$1" "$2"
work=$(cd "$1" && pwd -P)
logs=$(cd "$2" && pwd -P)
shift 2
case $work/ in
  /home/* | /root/* | /tmp/*) echo "$work would be hidden from the builds" >&2; exit 2 ;;
esac

projects="zlib lz4 fmt cobra mux click jinja express commander ufo ripgrep hexyl anstyle
  commons-cli league-csv rack"

source_of() { # repository, commit
  case $1 in
    zlib) echo https://github.com/madler/zlib.git 3a4e51569cbdf19726935cd308e69d395d051935 ;;
    lz4) echo https://github.com/lz4/lz4.git 20bcf738bbc2b0539146125c8eecb19e75d93736 ;;
    fmt) echo https://github.com/fmtlib/fmt.git d7148382a8d8d2407a1a11e5cb05980b06999232 ;;
    cobra) echo https://github.com/spf13/cobra.git 7e347144575b042e329f09a3d14110197f6d293a ;;
    mux) echo https://github.com/gorilla/mux.git db9d1d0073d27a0a2d9a8c1bc52aa0af4374d265 ;;
    click) echo https://github.com/pallets/click.git 656c391b60c93f2cb052967f7e9c66a8d678900d ;;
    jinja) echo https://github.com/pallets/jinja.git b09c8735acaa4c2672efd24a254c417c161c0ded ;;
    express) echo https://github.com/expressjs/express.git 43fca52d28a422c8be48fd489cbd4f2d6152bab6 ;;
    commander) echo https://github.com/tj/commander.js.git 6d7d1143f1a681dae2116f216cf255212a6208f8 ;;
    ufo) echo https://github.com/unjs/ufo.git f06c800d0c59f2a4a1b9ba65eb6cb61a84419be6 ;;
    ripgrep) echo https://github.com/BurntSushi/ripgrep.git 496a9db8afade4e21334133af92fabff15f7cf4e ;;
    hexyl) echo https://github.com/sharkdp/hexyl.git 6ecc29b9c8c84d08a7e860f7f69c22b113b480ea ;;
    anstyle) echo https://github.com/rust-cli/anstyle.git 68b5cf0eb9981517fd55a0f1313486b1e13144bd ;;
    commons-cli) echo https://github.com/apache/commons-cli.git bc5e8591eb97f6ec3234a6b7ac824eab7559d258 ;;
    league-csv) echo https://github.com/thephpleague/csv.git b52c38cf8cf634be83675b76602c26b640380739 ;;
    rack) echo https://github.com/rack/rack.git 9ea4721aa55ca62e02f2083ffa1e3a1a2cea730e ;;
  esac
}

# What goes missing. For each run with a defect: the project, the run, and a text that every
# good run shows and this run must not show. It is checked after recording.
defects() {
  cat <<END
zlib dropstep ##[group]Run ctest --test-dir $work/build/zlib
zlib skiptest zlib_example64 .
lz4 dropstep ##[group]Run make -C examples test
fmt dropstep ##[group]Run cmake --install $work/build/fmt
fmt dropfile chrono-test .
cobra dropstep ##[group]Run go vet ./...
cobra skiptest --- PASS: TestTraverseWithTwoSubcommands
cobra dropfile --- PASS: TestGenManDoc
mux dropstep ##[group]Run go build -v ./...
mux skiptest === RUN   TestSchemeMatchers
click dropstep ##[group]Run uv pip list -p .venv
click skiptest PASSED tests/test_basic.py::test_basic_group
click dropfile PASSED tests/test_chain.py
jinja dropstep ##[group]Run .venv/bin/python -m pytest -v -n 4 -p no:cacheprovider tests
jinja skiptest PASSED tests/test_filters.py::TestFilter::test_capitalize
jinja dropfile PASSED tests/test_imports.py
express dropstep ##[group]Run npm run lint
express skiptest ✔ should use first callback parameter with jsonp
express dropfile .jsonp(object)
commander dropstep ##[group]Run npm run check:lint
commander skiptest ✔ when async hook everything then hooks called nested
commander dropfile Command.hook()
ufo dropstep ##[group]Run pnpm exec unbuild
ufo dropfile test/query.test.ts >
ripgrep dropstep ##[group]Run cargo clippy --locked
ripgrep skiptest test regression::r1319 ...
ripgrep dropfile Doc-tests globset
hexyl dropstep ##[group]Run cargo doc --no-deps --locked
hexyl skiptest test tests::display_offset_in_last_line ...
anstyle dropstep ##[group]Run cargo test --locked --workspace
anstyle skiptest strip_bytes_no_escapes ...
anstyle dropfile Doc-tests anstyle_git
commons-cli dropstep ##[group]Run mvn -B checkstyle:check
commons-cli dropfile org.apache.commons.cli.OptionGroupTest
league-csv dropstep ##[group]Run composer validate
league-csv skiptest Xml element triggers exception
league-csv dropfile XMLConverter (League\Csv\XMLConverter)
rack dropstep ##[group]Run gem build rack.gemspec
rack skiptest set etag if none is set if status is 201
rack dropfile Rack::ETag#
END
}

runs_of() { # every run of a project
  echo good1 good2 good3 good4 good5 good6
  defects | awk -v p="$1" '$1 == p { print $2 }'
  case $1 in
    lz4 | cobra | mux) echo older1 older2 older3 ;; # the code as it was up to three changes ago
    hexyl) echo coldcache ;;
  esac
}

# ---- Inside the sandbox: everything from here to the next line of dashes runs as "builder". ----

# The commit of a run. olderN is the Nth change to the code before the pinned commit.
commit_of() { # project, pinned commit, run
  case $3 in
    older*)
      case $1 in
        lz4) code=(lib programs examples) ;;
        *) code=('*.go') ;;
      esac
      git log --first-parent --format=%H "$2~1" -- "${code[@]}" | sed -n "${3#older}p"
      ;;
    *) echo "$2" ;;
  esac
}

fetch() { # project, url, commit
  [ -d "$work/src/$1" ] || git clone --quiet "$2" "$work/src/$1" || return 1
  cd "$work/src/$1" && git checkout --quiet --force "$3" && git clean -qfdx || return 1
  case $1 in
    cobra | mux) go mod download all ;;
    click | jinja)
      uv venv --quiet .venv && uv pip install --quiet -p .venv -e . $(python_tools "$1") &&
        uv build --quiet --wheel -o "$build"
      ;;
    express) npm install --ignore-scripts --no-audit --no-fund ;;
    commander) npm ci --ignore-scripts --no-audit --no-fund ;;
    ufo) pnpm install --frozen-lockfile --ignore-scripts ;;
    ripgrep | hexyl | anstyle) cargo fetch --locked ;;
    commons-cli)
      mvn -B -q dependency:go-offline &&
        # The test runner is chosen only when tests run, so Maven overlooks these two.
        mvn -B -q dependency:get -Dartifact=org.apache.maven.surefire:surefire-junit-platform:3.6.1 &&
        mvn -B -q dependency:get -Dartifact=org.junit.platform:junit-platform-launcher:1.14.4
      ;;
    league-csv) composer install --no-scripts --no-plugins --ignore-platform-req=ext-xdebug ;;
    rack) bundle install ;;
  esac
}

python_tools() { # what the tests of a Python project need
  case $1 in
    click) echo pytest pytest-xdist ;;
    jinja) echo pytest pytest-xdist pytest-timeout trio ;;
  esac
}

# Print a step the way a CI log does: a header with the command, its output, an end mark.
# A failure goes to descriptor 3, which is not part of the log.
step() {
  echo "##[group]Run $*"
  "$@" 2>&1 3>&- || echo "$project.$run: exit code $? from: $*" >&3
  echo "##[endgroup]"
}

unless() { # unless RUN command...: the command runs in every run but that one
  [ "$run" = "$1" ] || "${@:2}"
}

steps() { # project, pinned commit, run
  project=$1 run=$3
  cd "$work/src/$project" || return 1
  # From scratch: every file that git does not know goes away, and so do all build products.
  git checkout --quiet --force "$(commit_of "$@")" && git clean -qfdx || return 1
  rm -rf "$build" "$GOCACHE"
  mkdir -p "$build"
  less=() # the arguments that leave something out
  case $project in
    zlib)
      [ "$run" = skiptest ] && less=(-E 'zlib_example64$')
      step cmake -S . -B "$build" -DCMAKE_INSTALL_PREFIX="$build/inst"
      step cmake --build "$build" -j4
      unless dropstep step ctest --test-dir "$build" "${less[@]}"
      step cmake --install "$build"
      step ls -l "$build/inst/lib"
      ;;
    lz4)
      step make clean
      step make -j4 V=1
      unless dropstep step make -C examples test
      step ls -l lib
      ;;
    fmt)
      [ "$run" = dropfile ] && less=(-E chrono-test)
      step cmake -S . -B "$build" -DCMAKE_BUILD_TYPE=Debug -DCMAKE_INSTALL_PREFIX="$build/inst"
      step cmake --build "$build" -j4
      unless dropstep step cmake --install "$build"
      step ctest --test-dir "$build" -j4 "${less[@]}"
      ;;
    cobra)
      [ "$run" = skiptest ] && less=(-skip TestTraverseWithTwoSubcommands)
      packages=(./...)
      [ "$run" = dropfile ] && packages=(.)
      step go build -v ./...
      unless dropstep step go vet ./...
      step go test -v -count=1 "${less[@]}" "${packages[@]}"
      ;;
    mux)
      [ "$run" = skiptest ] && less=(-skip TestSchemeMatchers)
      unless dropstep step go build -v ./...
      step go vet ./...
      step go test -v -count=1 "${less[@]}" ./...
      ;;
    click)
      case $run in
        skiptest) less=(--deselect tests/test_basic.py::test_basic_group) ;;
        dropfile) less=(--ignore=tests/test_chain.py) ;;
      esac
      step uv venv .venv
      step uv pip install -p .venv -e . $(python_tools click)
      unless dropstep step uv pip list -p .venv
      step .venv/bin/python -m pytest -v -n 4 -p no:cacheprovider "${less[@]}" tests
      step uv build --wheel -o "$build"
      ;;
    jinja)
      case $run in
        skiptest) less=(--deselect tests/test_filters.py::TestFilter::test_capitalize) ;;
        dropfile) less=(--ignore=tests/test_imports.py) ;;
      esac
      step uv venv .venv
      step uv pip install -p .venv -e . $(python_tools jinja)
      unless dropstep step .venv/bin/python -m pytest -v -n 4 -p no:cacheprovider "${less[@]}" tests
      step uv build --wheel -o "$build"
      ;;
    express)
      case $run in
        skiptest) less=(--grep "should use first callback parameter with jsonp" --invert) ;;
        dropfile) less=(--ignore test/res.jsonp.js) ;;
      esac
      step npm install --no-audit --no-fund
      unless dropstep step npm run lint
      step npx mocha --require test/support/env --reporter spec --check-leaks --parallel --jobs 4 \
        "${less[@]}" test/ test/acceptance/
      step npm pack --dry-run
      ;;
    commander)
      # Here the file itself is gone, and the command stays the same.
      [ "$run" = dropfile ] && rm tests/command.hook.test.js
      [ "$run" = skiptest ] && less=(--test-skip-pattern="when async hook everything then hooks called nested")
      step npm ci --no-audit --no-fund
      unless dropstep step npm run check:lint
      step node --test --test-reporter=spec --test-concurrency=4 "${less[@]}"
      step npm run check:type
      ;;
    ufo)
      [ "$run" = dropfile ] && less=(--exclude test/query.test.ts)
      step pnpm install --frozen-lockfile
      step pnpm exec eslint .
      unless dropstep step pnpm exec unbuild
      step pnpm exec vitest run --typecheck --reporter=verbose "${less[@]}"
      ;;
    ripgrep)
      [ "$run" = skiptest ] && less=(-- --skip regression::r1319)
      [ "$run" = dropfile ] && less=(--exclude globset)
      step cargo build --locked
      unless dropstep step cargo clippy --locked
      step cargo test --locked --all "${less[@]}"
      ;;
    hexyl)
      unset NO_COLOR # three of its tests expect colours
      [ "$run" = skiptest ] && less=(-- --skip display_offset_in_last_line)
      step cargo build --locked
      step cargo test --locked "${less[@]}"
      unless dropstep step cargo doc --no-deps --locked
      ;;
    anstyle)
      [ "$run" = skiptest ] && less=(-- --skip strip_bytes_no_escapes)
      [ "$run" = dropfile ] && less=(--exclude anstyle-git)
      step cargo build --locked --workspace
      unless dropstep step cargo test --locked --workspace "${less[@]}"
      step cargo clippy --locked --workspace
      step cargo doc --locked --workspace --no-deps
      ;;
    commons-cli)
      [ "$run" = dropfile ] && less=('-Dtest=!OptionGroupTest')
      step mvn -B clean
      step mvn -B test -DforkCount=4 "${less[@]}"
      unless dropstep step mvn -B checkstyle:check
      step mvn -B package -DskipTests
      ;;
    league-csv)
      less=(--exclude-filter '/external uri/') # this test needs the network
      [ "$run" = skiptest ] && less=(--exclude-filter '/external uri|testXmlElementTriggersException/')
      [ "$run" = dropfile ] && rm src/XMLConverterTest.php # again under the same command
      unless dropstep step composer validate
      step composer install --ignore-platform-req=ext-xdebug
      step vendor/bin/phpunit --no-coverage --testdox "${less[@]}"
      step vendor/bin/php-cs-fixer check -v --allow-risky=yes
      ;;
    rack)
      # The command stays the same here too.
      [ "$run" = dropfile ] && rm test/spec_etag.rb
      options=-v
      [ "$run" = skiptest ] && options="-v --exclude=/none.is.set.if.status.is.201/"
      step bundle install --local
      step bundle exec rubocop --only Style,Lint lib
      step bundle exec rake test:regular TESTOPTS="$options"
      unless dropstep step gem build rack.gemspec
      ;;
  esac
}

# ---- Outside the sandbox, as root. ----

# A folder that "builder" can read: a tool installed below /root is copied, without its settings.
path_for_builder() {
  local tool real dir list=$work/toolchains/bin
  mkdir -p "$work/toolchains/bin"
  if command -v rustc >/dev/null; then
    dir=$(cd / && rustc --print sysroot)
    case $dir in
      /root/* | /home/*)
        [ -d "$work/toolchains/rust" ] || cp -r "$dir" "$work/toolchains/rust"
        dir=$work/toolchains/rust
        ;;
    esac
    list+=:$dir/bin
  fi
  for tool in uv go node npm pnpm java mvn php composer ruby bundle cmake; do
    real=$(command -v "$tool") || { echo "not installed: $tool" >&2; continue; }
    case $(readlink -f "$real") in
      /root/* | /home/*) cp -L "$real" "$work/toolchains/bin/$tool" ;;
      *) case $tool in
           go | mvn | ruby) dir=$(dirname "$(readlink -f "$real")") ;;
           *) dir=$(dirname "$real") ;;
         esac
         case :$list: in *:$dir:*) ;; *) list+=:$dir ;; esac ;;
    esac
  done
  echo "$list:/usr/bin:/bin"
}

id builder >/dev/null 2>&1 ||
  useradd --system --user-group --no-create-home --home-dir "$work/home" --shell /bin/bash builder
for folder in src build cache home; do
  [ -d "$work/$folder" ] || install -d -o builder -g builder "$work/$folder"
done
mkdir -p "$work/fetched" # notes of root, out of reach of the builds
builder_path=$(path_for_builder)

# Certificates are public. They are copied because the original may lie in a closed folder.
certificates=${SSL_CERT_FILE:-/etc/ssl/certs/ca-certificates.crt}
cmp -s "$certificates" "$work/toolchains/ca.crt" ||
  install -m 644 "$certificates" "$work/toolchains/ca.crt"
case ${https_proxy:-} in *@*) echo "https_proxy holds a password: refused" >&2; exit 2 ;; esac

sandbox() { # online or offline, project, name of the cache, function, arguments...
  local net=$1 project=$2 cache=$work/cache/$3 isolate=() vars
  shift 3
  vars=(
    PATH="$builder_path" HOME="$work/home" LANG=C.UTF-8 CI=true NO_COLOR=1 CARGO_TERM_COLOR=never
    work="$work" build="$work/build/$project"
    CARGO_HOME="$cache/cargo" GOPATH="$cache/go" GOCACHE="$work/build/$project.go" GOTOOLCHAIN=local
    npm_config_cache="$cache/npm" npm_config_store_dir="$cache/pnpm" npm_config_update_notifier=false
    npm_config_manage_package_manager_versions=false UV_CACHE_DIR="$cache/uv"
    MAVEN_ARGS="-Dmaven.repo.local=$cache/maven" COMPOSER_HOME="$cache/composer" BUNDLE_PATH="$cache/gems"
    BUNDLE_APP_CONFIG="$cache/bundle" BUNDLE_USER_HOME="$cache/bundle" BUNDLE_WITH=maintenance
  )
  if [ "$net" = offline ]; then
    isolate=(--net)
    vars+=(CARGO_NET_OFFLINE=true GOPROXY=off GOFLAGS=-mod=mod npm_config_offline=true UV_OFFLINE=1
      COMPOSER_DISABLE_NETWORK=1)
    vars+=(MAVEN_ARGS="-o -Dmaven.repo.local=$cache/maven")
  else
    vars+=(SSL_CERT_FILE="$work/toolchains/ca.crt" GIT_SSL_CAINFO="$work/toolchains/ca.crt"
      NODE_EXTRA_CA_CERTS="$work/toolchains/ca.crt" CARGO_HTTP_CAINFO="$work/toolchains/ca.crt")
    if [ -n "${https_proxy:-}" ]; then
      local address=${https_proxy#*://}
      address=${address%/}
      # Maven does not read https_proxy, and bundler reads only http_proxy.
      vars+=(https_proxy="$https_proxy" no_proxy="${no_proxy:-}" http_proxy="$https_proxy")
      vars+=(MAVEN_ARGS="-Dmaven.repo.local=$cache/maven -Dhttps.proxyHost=${address%:*} -Dhttps.proxyPort=${address##*:}")
    fi
  fi
  # A process space of its own: whatever a build leaves running ends with the run.
  unshare --mount --pid --fork --kill-child "${isolate[@]}" bash -c '
    mount -t proc proc /proc && mount -t tmpfs tmpfs /home && mount -t tmpfs tmpfs /tmp || exit 1
    python3 -I -c "
import fcntl, socket, struct  # the same as: ip link set lo up
fcntl.ioctl(socket.socket(), 0x8914, struct.pack(\"16sh22x\", b\"lo\", 1))" || exit 1
    cd / && exec setpriv --reuid builder --regid builder --clear-groups --no-new-privs \
      --inh-caps=-all --bounding-set=-all env -i "$@"' sandbox \
    "${vars[@]}" bash -c "$(declare -f commit_of fetch python_tools step unless steps); \"\$@\"" bash "$@" </dev/null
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

# Is the thing really gone, and was it there before? The first trial got one of these wrong.
check() { # project, run
  local word log bad=0
  word=$(defects | awk -v p="$1" -v r="$2" '$1 == p && $2 == r { sub(/^[^ ]+ +[^ ]+ +/, ""); print }')
  [ -n "$word" ] || return 0
  grep -qF -- "$word" "$logs/$1.$2.log" && { echo "$1.$2: still shows: $word"; bad=1; }
  for log in "$logs/$1".good?.log; do
    grep -qF -- "$word" "$log" || { echo "$(basename "$log") does not show: $word"; bad=1; }
  done
  [ $bad = 1 ] || echo "$1.$2: gone, and in every good run: $word"
}

defects >"$logs/defects.txt" # cargo score --like reads it
[ $# -gt 0 ] || set -- $projects
for name in "$@"; do
  project=${name%%.*}
  read -r url commit <<<"$(source_of "$project")"
  [ -n "${url:-}" ] || { echo "unknown project: $project" >&2; exit 2; }
  if [ "$name" = "$project" ]; then runs=$(runs_of "$project"); else runs=${name#*.}; fi
  if [ ! -e "$work/fetched/$project" ]; then
    sandbox online "$project" "$project" fetch "$project" "$url" "$commit" >"$work/fetched/$project.log" 2>&1 ||
      { echo "cannot fetch $project: see $work/fetched/$project.log" >&2; continue; }
    touch "$work/fetched/$project"
  fi
  for run in $runs; do
    net=offline cache=$project
    if [ "$run" = coldcache ]; then
      net=online cache=$project.cold
      rm -rf "$work/cache/$cache"
    fi
    sandbox $net "$project" "$cache" steps "$project" "$commit" "$run" 3>&2 | stamp >"$logs/$project.$run.log"
    echo "$project.$run: $(wc -l <"$logs/$project.$run.log") lines"
  done
  for run in $runs; do check "$project" "$run"; done
done
