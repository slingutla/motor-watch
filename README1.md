# Motor Watch project and testing guide

Motor Watch is a Rust command-line program that compares one motor's shift
readings with known-healthy readings at the same load. A motor can draw more
current while carrying a heavier load, so the program learns a separate
baseline for each load percentage.

The project runs offline with the Rust standard library. It needs no external
crates, database, or motor hardware. The data and thresholds are for learning.
The report cannot diagnose a fault or establish that equipment is safe to run.

## 1. Project structure

```text
motor-watch/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── README1.md
├── example-report.csv
├── data/
│   ├── healthy.csv
│   └── shift.csv
├── src/
│   └── main.rs
└── target/
    └── debug/
```

| File or directory | Purpose |
| --- | --- |
| [Cargo.toml](Cargo.toml) | Defines the package name, version, Rust 2024 edition, and dependencies. |
| [Cargo.lock](Cargo.lock) | Cargo's generated record of resolved package versions. |
| [README.md](README.md) | Original quick start, data requirements, and learning exercise. |
| [README1.md](README1.md) | This walkthrough of the source code, data, and tests. |
| [data/healthy.csv](data/healthy.csv) | 120 training readings, split evenly between 40% and 80% load. |
| [data/shift.csv](data/shift.csv) | 30 simulated readings to evaluate, covering minutes 0 through 29. |
| [example-report.csv](example-report.csv) | Expected report for the supplied data and default thresholds. |
| [src/main.rs](src/main.rs) | Application code, test helpers, and all eight unit tests. |
| `target/` | Cargo-generated binaries, test executables, and build artifacts. The default development build goes under `debug/`. |

## 2. How the application works

```text
healthy.csv                         shift.csv
     |                                  |
 read_csv()                         read_csv()
     |                                  |
     +--------------- screen() ---------+
                         |
            Learn one baseline per load
                         |
            Check each shift reading
                         |
            Update the streak and status
                         |
              Print the CSV report
```

The CSV reader loads both files into memory. Only the healthy readings
contribute to the baselines. The program evaluates shift readings in time
order without updating the baselines.

## 3. Reading the source

Start with `main()` to follow program execution, or with `Sample` to understand
the data. All line numbers refer to [src/main.rs](src/main.rs).

| Line | Component | Responsibility |
| --- | --- | --- |
| 4 | Constants and `Signals` | Define the input header, sensor names, thresholds, and array type. |
| 13 | `Sample` | Store one minute of readings at one load. |
| 19 | `read_csv()` | Parse CSV text and validate each row. |
| 63 | `Baseline` | Store the count and running statistics for one load. |
| 70 | `Baseline::learn()` | Update the mean and sum of squared deviations for each sensor. |
| 78 | `Baseline::deviations()` | Return the names of unusual sensors. |
| 90 | `screen()` | Learn the baselines, evaluate the shift, and build the CSV report. |
| 130 | `run()` | Select input paths, read files, and print the report. |
| 147 | `main()` | Call `run()`, print errors to standard error, and return an exit code. |
| 157 | `mod tests` | Define test helpers and unit tests. |

### Input and the Sample structure

Both CSV files use this exact header. The second line is an example reading.

```csv
minute,load_pct,current_a,temp_c,vibration_mm_s,rpm
0,40,5.8,44.61,1.45,1769.79
```

The parser converts each row into a `Sample`.

```rust
type Signals = [f64; 4];

struct Sample {
    minute: u32,
    load: u8,
    values: Signals,
}
```

| Array entry | Measurement | Unit |
| --- | --- | --- |
| `values[0]` | Current | Amperes |
| `values[1]` | Temperature | Degrees Celsius |
| `values[2]` | Vibration velocity | mm/s |
| `values[3]` | Speed | RPM |

Each file must contain at least one reading. Minutes must be nonnegative,
whole, and strictly increasing. Load must be an integer from 0 to 100.
All four sensor readings must be finite. Current and vibration must be
nonnegative, and speed must be positive.

### Learning a baseline

```rust
struct Baseline {
    count: usize,
    mean: Signals,
    m2: Signals,
}
```

`learn()` uses Welford's algorithm. Each new reading updates the sample
count, the four running means, and the sums of squared deviations (`m2`).
The model can calculate sample variance as `m2 / (count - 1)` for each
sensor without keeping individual readings in the model.

```rust
let mut models = BTreeMap::<u8, Baseline>::new();
```

The map key is the exact load percentage. With the supplied data, the 40%
and 80% baselines each have 60 samples. A reading at 70% has no matching
baseline and receives `UNTRAINED`.

### Detecting unusual readings

The main thresholds are near line 7 of `src/main.rs`.

```rust
const FLOOR: [f64; 4] = [0.1, 0.5, 0.05, 2.0];
const LIMIT: f64 = 3.0;
const PERSIST: usize = 3;
```

For each sensor, the program checks whether the following condition is true.

```text
|reading - mean| > LIMIT × max(sample standard deviation, sensor noise floor)
```

The noise floors follow the same order as the sensor array. They prevent
tiny changes from triggering warnings when healthy readings vary very little.
A reading exactly at the threshold does not trigger a flag.

### Assigning a status

| Status | Meaning |
| --- | --- |
| `UNTRAINED` | Fewer than 20 healthy readings exist for the exact load, including an unseen load. |
| `NORMAL` | A trained baseline exists and no sensors are unusual. |
| `WATCH` | At least one sensor is unusual and the review rule has yet to be met. |
| `REVIEW` | At least two sensors are unusual in each of three or more consecutive minutes at the same load. |

The `streak` column counts consecutive minutes with at least two unusual
signals. The flagged sensors can change between minutes. A gap or load change
resets the count before the current row is evaluated. A row with fewer than
two flags or an untrained load also resets it. One unusual sensor can stay
at `WATCH` indefinitely with a streak of zero. Missing minutes produce no rows.

## 4. Building and running the application

Install Rust and Cargo with support for the Rust 2024 edition. The original
README records testing with Rust 1.85. Open PowerShell in the directory
containing `Cargo.toml`. If you saved the project under `Downloads\rust`, run

```powershell
Set-Location "$HOME\Downloads\rust\motor-watch"
```

Build the development executable and run the supplied example.

```powershell
cargo build
cargo run --quiet
```

`cargo run` also builds the program when needed. The `--quiet` option
suppresses Cargo's routine messages so the report is easy to read.

To select the files explicitly and save the output, run

```powershell
cargo run --quiet -- data/healthy.csv data/shift.csv > report.csv
```

The `--` separator passes the remaining arguments to Motor Watch. Supply
either zero paths for the defaults or two paths in healthy-then-shift order.
The redirection operator creates or overwrites `report.csv`.

### Selected rows from the example report

```csv
minute,load_pct,status,unusual_signals,streak
8,80,NORMAL,,0
12,80,WATCH,vibration,0
13,80,NORMAL,,0
20,80,WATCH,current|vibration,1
21,80,WATCH,current|vibration,2
22,80,REVIEW,current|temperature|vibration,3
```

At minute 8, the load changes to 80% and the readings fit that baseline.
At minute 12, a vibration spike produces `WATCH`. The readings recover at
minute 13. Current and vibration both become unusual at minute 20. At
minute 22, the streak reaches three and temperature is also unusual.
This is the first `REVIEW` in the report.

## 5. How the tests are organized

The test module starts at line 157 of `src/main.rs`.

```rust
#[cfg(test)]
mod tests {
    use super::*;
```

- `#[cfg(test)]` includes the module when compiling the test build.
- `mod tests` groups the tests and their helpers.
- `use super::*` brings the parent module's types and functions into scope.
- `#[test]` marks a function for the Rust test harness to discover and run.

Three helpers keep the test inputs small and predictable.

| Helper | Purpose |
| --- | --- |
| `sample(minute)` | Create a healthy 40% load reading with values `[6.0, 44.0, 1.4, 1770.0]`. |
| `abnormal(minute)` | Start from `sample()` and raise current to 8.0 A and vibration to 3.0 mm/s. |
| `check(rows)` | Train on 20 identical healthy samples and call `screen()` on the supplied rows. |

Most tests construct readings directly in memory. The parser test uses CSV
strings. The `demo` test uses `include_str!` to embed the supplied CSV files
at compile time, then calls `read_csv()` and `screen()`.

## 6. What all eight tests verify

| Test | Line | Expected behavior |
| --- | --- | --- |
| `waits_for_three` | 177 | The third consecutive abnormal reading produces the first and only `REVIEW` in a three-row shift. |
| `missing_minute_resets` | 183 | Abnormal readings at minutes 0, 1, and 3 do not trigger `REVIEW`. |
| `recovery_resets` | 187 | A healthy reading interrupts the streak. |
| `single_channel_stays_watch` | 191 | Six vibration-only anomalies produce six `WATCH` rows. |
| `insufficient_history` | 201 | Both 19 training readings and an unseen load produce `UNTRAINED`. |
| `load_change_resets` | 212 | Changing from 40% to 80% interrupts the streak even when both loads are trained. |
| `rejects_invalid_rows` | 236 | The parser rejects NaN, load above 100%, negative vibration, and duplicate minutes. |
| `demo` | 247 | The example is normal at minute 8, flags vibration at minute 12, and first reaches `REVIEW` at minute 22. |

### Walkthrough of waits_for_three

```rust
#[test]
fn waits_for_three() {
    let result = check(&[abnormal(0), abnormal(1), abnormal(2)]);
    assert_eq!(result.matches("REVIEW").count(), 1);
    assert!(result.contains("2,40,REVIEW,current|vibration,3"));
}
```

1. **Arrange** three consecutive abnormal readings at minutes 0, 1, and 2.
2. **Act** by passing the readings to `check()`, which returns a CSV report.
3. **Assert** that the report contains exactly one `REVIEW` and that its row
   has the expected minute, load, signals, and streak.

| Minute | Expected status | Streak |
| --- | --- | --- |
| 0 | `WATCH` | 1 |
| 1 | `WATCH` | 2 |
| 2 | `REVIEW` | 3 |

`assert_eq!` checks equality and `assert!` checks a Boolean condition.
If either assertion fails, the test harness reports the test as failed.

## 7. Running tests

Run these commands from the project root.

| Command | Purpose |
| --- | --- |
| `cargo test` | Run all eight tests. |
| `cargo test waits_for_three` | Run the test for the three-minute rule. |
| `cargo test demo` | Run the test that uses the supplied CSV files. |
| `cargo test resets` | Run the three tests with `resets` in their names. |
| `cargo test -- --list` | List discovered tests without running them. |
| `cargo test -- --nocapture` | Show output printed by tests as they run. |
| `cargo test --release` | Run tests with release optimizations. |

Cargo reads `Cargo.toml`, builds the test executable from `src/main.rs`,
and launches the Rust test harness. The harness selects tests matching any
name filter, executes them, and summarizes the results. Arguments after
`--` go to the test harness. Test output order can vary.

## 8. Verification results

The walkthrough was verified with the default thresholds. The Windows
Rustup launcher encountered a home-directory error during this run, so the
checks used Cargo and Rust directly from the installed stable toolchain.

```text
running 8 tests
test tests::load_change_resets ... ok
test tests::recovery_resets ... ok
test tests::rejects_invalid_rows ... ok
test tests::single_channel_stays_watch ... ok
test tests::insufficient_history ... ok
test tests::missing_minute_resets ... ok
test tests::waits_for_three ... ok
test tests::demo ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The `demo` test checks selected rows. A separate comparison confirmed that
the complete output of `cargo run --quiet` matched `example-report.csv` line
for line. To repeat that comparison in PowerShell, run

```powershell
$actual = cargo run --quiet
if ($LASTEXITCODE -ne 0) { throw 'Motor Watch failed' }
$expected = Get-Content -LiteralPath example-report.csv
($actual -join [Environment]::NewLine) -ceq ($expected -join [Environment]::NewLine)
```

`True` means the lines match in content, case, and order.

## 9. Learning exercise

In `src/main.rs` at line 9, change `const PERSIST: usize = 3;` to

```rust
const PERSIST: usize = 5;
```

Predict the first review minute, then run

```powershell
cargo run --quiet
cargo test
```

The streak begins at minute 20, so the fifth consecutive abnormal reading
should move the first `REVIEW` to minute 24. Expect `waits_for_three` and
`demo` to fail because they encode the original three-minute rule.

Restore `PERSIST` to 3 and rerun `cargo test` to return to the original
behavior. If you intentionally keep the new rule, update the affected tests
and the example report to match.
