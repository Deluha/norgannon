# Examples

Ten small files to try `nor` on. Everything in them is invented. Lines were left out of some of them on purpose, and nor should find out which.

| File | Lines | What it is | What was left out |
|---|---|---|---|
| `checkout.log` | 2,229 | An order service: numbered jobs, a gauge every 30 seconds, and some noise | The end of job 9128, and four readings of the gauge |
| `auth.log` | 1,350 | An SSH server: sessions of four users, and failed logins for root | One "session opened" and one "session closed" |
| `beats.log` | 2,544 | A mail server for two days, with a heartbeat every two minutes | Three hours of heartbeats. The other lines went on meanwhile |
| `sales.csv` | 4,413 | One row per store per day | Store 107 on one day, and store 131 on three days in a row |
| `good-1.log` to `good-5.log` | 25 each | Five runs of a deployment, as `gh run view --log` prints them | Nothing |
| `bad.log` | 18 | A sixth run, which failed | The migration `0042_ledger`. A test fails because of it, and the run stops |

To try one:

```
cargo run -- examples/checkout.log
```

In `beats.log` nor calls nothing missing. A heartbeat that stops once and then comes back may have been switched off by somebody, so nor calls the silence unusual.

## Making them again

```
python3 examples/make_examples.py            writes them here
python3 examples/make_examples.py FOLDER     writes them into another folder
python3 examples/make_examples.py --check    writes nothing, and fails if a file here differs
```

They come out the same on every run. The script knows a sum of each file, because the documents quote their lines and line numbers. Do not edit the files by hand.
