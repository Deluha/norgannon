# Recorded builds

Logs of real builds, for the trial of `--like` in [compare.md](../../docs/compare.md) section 5. We ran the builds and recorded the logs on 1 January 2027, in a container, with [`record.sh`](record.sh). The projects are public, and each was built at the commit below.

| Project | Commit | Licence | Tools | Lines |
|---|---|---|---|---|
| [zlib](https://github.com/madler/zlib) | `3a4e51569cbd` | Zlib | cmake 3.28.3, make -j4, ctest, gcc 13 | 165 |
| [lz4](https://github.com/lz4/lz4) | `20bcf738bbc2` | BSD-2-Clause (lib) and GPL-2.0-or-later (everything else) | make -j4, gcc 13 | 264 |
| [fmt](https://github.com/fmtlib/fmt) | `d7148382a8d8` | MIT (with fmt's optional exception) | cmake 3.28.3 (Debug build), make -j4, ctest -j4, g++ 13 | 223 |
| [cobra](https://github.com/spf13/cobra) | `7e347144575b` | Apache-2.0 | go 1.27.5 build, vet, test | 1,259 |
| [mux](https://github.com/gorilla/mux) | `db9d1d0073d2` | BSD-3-Clause | go 1.27.5 build, vet, test | 904 |
| [click](https://github.com/pallets/click) | `656c391b60c9` | BSD-3-Clause | uv, python 3.13, pytest with 4 xdist workers | 5,466 |
| [jinja](https://github.com/pallets/jinja) | `b09c8735acaa` | BSD-3-Clause | uv, python 3.13, pytest with 4 xdist workers | 1,870 |
| [express](https://github.com/expressjs/express) | `43fca52d28a4` | MIT | node 22.24.0, npm, eslint, mocha --parallel --jobs 4 | 2,104 |
| [commander](https://github.com/tj/commander.js) | `6d7d1143f1a6` | MIT | node 22.24.0, npm, eslint, node --test with 4 at a time, tsc and tsd | 1,867 |
| [ufo](https://github.com/unjs/ufo) | `f06c800d0c59` | MIT | node 22.24.0, pnpm, eslint, unbuild, vitest 4.1.5 | 552 |
| [ripgrep](https://github.com/BurntSushi/ripgrep) | `496a9db8afad` | Unlicense OR MIT | cargo 1.101.0 workspace, clippy | 4,917 |
| [hexyl](https://github.com/sharkdp/hexyl) | `6ecc29b9c8c8` | MIT OR Apache-2.0 | cargo 1.101.0, rustdoc | 204 |
| [anstyle](https://github.com/rust-cli/anstyle) | `68b5cf0eb998` | MIT OR Apache-2.0 | cargo 1.101.0 workspace, clippy, rustdoc | 721 |
| [commons-cli](https://github.com/apache/commons-cli) | `bc5e8591eb97` | Apache-2.0 | Maven 3.9.11, Java 21, surefire with 4 forks, checkstyle | 312 |
| [league-csv](https://github.com/thephpleague/csv) | `b52c38cf8cf6` | MIT | PHP 8.3.6, composer, phpunit --testdox, php-cs-fixer in parallel; output has colour codes | 2,206 |
| [rack](https://github.com/rack/rack) | `9ea4721aa55c` | MIT | ruby 3.3.6, bundler, rubocop, rake with minitest in random order | 1,360 |

Every project was built six times from unchanged code, from scratch each time, and every one of these 96 runs passed. 40 more runs each lack one thing on purpose: a step, a test or a test file. `defects.txt`, which the script writes beside the logs, says what. Each was checked: the thing is in all six good runs and not in this one. Three projects were also built at three older commits, and hexyl once with an empty cache.

## In this repository

[`logs/`](logs/) holds 19 of these logs, from the three small projects zlib, fmt and hexyl. `cargo test -p score` compares them. They hold compiler output, names of tests and files, and a few lines of hexyl's `Cargo.toml` that the compiler quoted. Those words are the projects' own, under the licences above. Nothing private is in them: the builds ran as a user without rights, below `/work/trial`, without a token and without network.

The other logs are not kept here, because all of them together are 20 MB. To record them again:

```
sudo score/runs/record.sh /work/trial LOGS
cargo score --like LOGS
```

The first takes about an hour on four cores. The second takes about a minute.

## logfold

[`logfold.py`](logfold.py) runs [logfold](https://github.com/AndreyKilanov/logfold) on the same folder. The comment at its top says how.
