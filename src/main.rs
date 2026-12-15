//! Offline anomaly screening for one motor in repeatable operating states.
use std::{collections::BTreeMap, env, fs, process::ExitCode};

const HEADER: &str = "minute,load_pct,current_a,temp_c,vibration_mm_s,rpm";
const NAMES: [&str; 4] = ["current", "temperature", "vibration", "speed"];
// Demo noise floors in A, degrees C, mm/s and RPM. Calibrate for each sensor.
const FLOOR: [f64; 4] = [0.1, 0.5, 0.05, 2.0];
const LIMIT: f64 = 3.0;
const PERSIST: usize = 3;
type Signals = [f64; 4];

#[derive(Clone, Copy)]
struct Sample {
    minute: u32,
    load: u8,
    values: Signals,
}

fn read_csv(input: &str) -> Result<Vec<Sample>, String> {
    let mut lines = input.lines();
    if lines.next() != Some(HEADER) {
        return Err(format!("Expected {HEADER}"));
    }
    let mut samples = Vec::new();
    let mut last = None;
    for (i, line) in lines.enumerate() {
        let error = format!("Invalid reading or non-increasing time at row {}", i + 2);
        let cols: Vec<_> = line.split(',').map(str::trim).collect();
        if cols.len() != 6 {
            return Err(error);
        }
        let minute = cols[0].parse::<u32>().map_err(|_| &error)?;
        let load = cols[1].parse::<u8>().map_err(|_| &error)?;
        let mut values = [0.0_f64; 4];
        for (v, col) in values.iter_mut().zip(&cols[2..]) {
            *v = col.parse().map_err(|_| &error)?;
            if !v.is_finite() {
                return Err(error);
            }
        }
        if last.is_some_and(|t| t >= minute)
            || load > 100
            || values[0] < 0.0
            || values[2] < 0.0
            || values[3] <= 0.0
        {
            return Err(error);
        }
        last = Some(minute);
        samples.push(Sample {
            minute,
            load,
            values,
        });
    }
    if samples.is_empty() {
        return Err("No readings".into());
    }
    Ok(samples)
}

#[derive(Default)]
struct Baseline {
    count: usize,
    mean: Signals,
    m2: Signals,
}
impl Baseline {
    // Welford's running mean and sum of squared deviations.
    fn learn(&mut self, values: Signals) {
        self.count += 1;
        for (i, x) in values.into_iter().enumerate() {
            let delta = x - self.mean[i];
            self.mean[i] += delta / self.count as f64;
            self.m2[i] += delta * (x - self.mean[i]);
        }
    }
    fn deviations(&self, values: Signals) -> Vec<&'static str> {
        let mut found = Vec::new();
        for (i, x) in values.into_iter().enumerate() {
            let sd = (self.m2[i] / (self.count - 1) as f64).sqrt().max(FLOOR[i]);
            if (x - self.mean[i]).abs() > LIMIT * sd {
                found.push(NAMES[i]);
            }
        }
        found
    }
}

fn screen(healthy: &[Sample], shift: &[Sample]) -> String {
    let mut models = BTreeMap::<u8, Baseline>::new();
    for s in healthy {
        models.entry(s.load).or_default().learn(s.values);
    }
    let mut report = String::from("minute,load_pct,status,unusual_signals,streak\n");
    let mut expected = None;
    let mut streak = 0;
    for s in shift {
        // A gap or a load change interrupts the evidence for a persistent anomaly.
        if expected != Some((s.minute, s.load)) {
            streak = 0;
        }
        expected = s.minute.checked_add(1).map(|t| (t, s.load));
        let (status, signals) = match models.get(&s.load).filter(|b| b.count >= 20) {
            None => {
                streak = 0;
                ("UNTRAINED", String::new())
            }
            Some(model) => {
                let flags = model.deviations(s.values);
                streak = if flags.len() >= 2 { streak + 1 } else { 0 };
                let state = if streak >= PERSIST {
                    "REVIEW"
                } else if !flags.is_empty() {
                    "WATCH"
                } else {
                    "NORMAL"
                };
                (state, flags.join("|"))
            }
        };
        report.push_str(&format!(
            "{},{},{status},{signals},{streak}\n",
            s.minute, s.load
        ));
    }
    report
}

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let (training, monitor) = match args.as_slice() {
        [] => ("data/healthy.csv", "data/shift.csv"),
        [a, b] => (a.as_str(), b.as_str()),
        _ => return Err("Usage: motor-watch [healthy.csv shift.csv]".into()),
    };
    let load = |path: &str| {
        fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|s| read_csv(&s))
            .map_err(|e| format!("{path} - {e}"))
    };
    let report = screen(&load(training)?, &load(monitor)?);
    print!("{report}");
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(minute: u32) -> Sample {
        Sample {
            minute,
            load: 40,
            values: [6.0, 44.0, 1.4, 1770.0],
        }
    }
    fn abnormal(t: u32) -> Sample {
        Sample {
            values: [8.0, 44.0, 3.0, 1770.0],
            ..sample(t)
        }
    }
    fn check(rows: &[Sample]) -> String {
        screen(&[sample(0); 20], rows)
    }
    #[test]
    fn waits_for_three() {
        let result = check(&[abnormal(0), abnormal(1), abnormal(2)]);
        assert_eq!(result.matches("REVIEW").count(), 1);
        assert!(result.contains("2,40,REVIEW,current|vibration,3"));
    }
    #[test]
    fn missing_minute_resets() {
        assert!(!check(&[abnormal(0), abnormal(1), abnormal(3)]).contains("REVIEW"));
    }
    #[test]
    fn recovery_resets() {
        assert!(!check(&[abnormal(0), abnormal(1), sample(2), abnormal(3)]).contains("REVIEW"));
    }
    #[test]
    fn single_channel_stays_watch() {
        let rows: Vec<_> = (0..6)
            .map(|t| Sample {
                values: [6.0, 44.0, 4.0, 1770.0],
                ..sample(t)
            })
            .collect();
        assert_eq!(check(&rows).matches("WATCH").count(), 6);
    }
    #[test]
    fn insufficient_history() {
        assert!(screen(&[sample(0); 19], &[sample(1)]).contains("UNTRAINED"));
        assert!(
            check(&[Sample {
                load: 70,
                ..sample(1)
            }])
            .contains("UNTRAINED")
        );
    }
    #[test]
    fn load_change_resets() {
        let mut training = vec![sample(0); 20];
        training.extend(
            [Sample {
                load: 80,
                ..sample(0)
            }; 20],
        );
        assert!(
            !screen(
                &training,
                &[
                    abnormal(0),
                    abnormal(1),
                    Sample {
                        load: 80,
                        ..abnormal(2)
                    }
                ]
            )
            .contains("REVIEW")
        );
    }
    #[test]
    fn rejects_invalid_rows() {
        for line in [
            "0,40,NaN,44,1,1700",
            "0,101,6,44,2,1500",
            "0,40,6,44,-1,1500",
            "0,40,6,44,1,1700\n0,40,6,44,1,1700",
        ] {
            assert!(read_csv(&format!("{HEADER}\n{line}")).is_err());
        }
    }
    #[test]
    fn demo() {
        let a = read_csv(include_str!("../data/healthy.csv")).unwrap();
        let b = read_csv(include_str!("../data/shift.csv")).unwrap();
        let r = screen(&a, &b);
        assert!(r.contains("8,80,NORMAL"));
        assert!(r.contains("12,80,WATCH,vibration,0"));
        assert!(
            r.lines()
                .find(|s| s.contains("REVIEW"))
                .unwrap()
                .starts_with("22,")
        );
    }
}
