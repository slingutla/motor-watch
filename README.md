# Motor Watch | Rust lab 01

A conveyor runs light and heavy batches. More current under heavier load can be normal. Can a maintenance planner spot a sustained change compared with healthy runs at the same load?

## Run the example

Extract the archive. Open the folder containing Cargo.toml in VS Code. In its terminal, with Rust and Cargo installed, run

```sh
cargo test
cargo run --quiet
```

No third-party crates or hardware needed. Tested with Rust 1.85. Compare the output with example-report.csv. To replay another set of files, run

```sh
cargo run --quiet -- data/healthy.csv data/shift.csv > report.csv
```

## Read the simulated shift

| Minute | Observation | Result |
| --- | --- | --- |
| 8 | Load moves from 40% to 80%. Both have healthy histories. | NORMAL |
| 12 | One vibration spike | WATCH |
| 13 | Back within baseline | NORMAL |
| 20–21 | Current and vibration depart from baseline | WATCH |
| 22 | Third consecutive unusual sample. Temperature is also unusual. | REVIEW |

These cases are deliberately constructed to test the logic. The load change assumes stable readings immediately. Real motors have thermal lag and transient behavior.

## Read the Rust

Start with Sample in src/main.rs. It stores a minute index, a load setting and four numbers in a fixed-size array. Baseline::learn updates averages and variance without storing past values in the model. BTreeMap keeps a separate model for each exact load setting. screen walks forward through the shift. The CSV reader loads both files into memory.

Each signal is unusual when its distance from the healthy mean exceeds three times the larger of the sample standard deviation and a demo noise floor. At least two unusual signals per minute for three consecutive minutes at the same load produce REVIEW. The signals need not be identical each minute. A gap, load change or fewer than two unusual signals resets the count. One persistent unusual signal stays WATCH indefinitely. Missing minutes have no output row. UNTRAINED means fewer than 20 healthy samples for that exact load.

## First exercise

Change PERSIST from 3 to 5. Run cargo run --quiet again. Predict the first REVIEW minute before you scroll. It should move to minute 24. Run cargo test and see which expectations depend on the old rule. Restore 3 afterward or update the tests for the new rule.

## Use your own data

Use one running motor at a fixed speed command and consistent sensor positions. Supply separate known-healthy and evaluation files. Match the header and units in data/healthy.csv exactly. Use increasing whole minutes, a measured or commanded integer load percentage independent of the current reading, current in amperes, temperature in Celsius, vibration velocity in mm/s and speed in RPM. Use consistent measurement methods. Zero speed is outside this demo. Exclude startup and shutdown transients. The exact load matching suits discrete operating modes. For continuously varying loads the model needs redesign.

This is an offline learning exercise. The thresholds are illustrative. It cannot diagnose failures, establish safe operation, or control equipment. Validate against independent operating records and maintenance events before considering a pilot. Measure false reviews per shift, missed events and warning lead time.
