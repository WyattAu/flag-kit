//! Dual-run evidence for the chrono/jiff migration (CHRONO-JIFF-DUALRUN.md).
//!
//! Compiled only when both engines are enabled:
//! `cargo test --features "jiff chrono"`.
//!
//! The differential compares the exact instants both libraries derive from
//! the same integer inputs, and the store mappings flag-kit applies on the
//! read/write path (`Option<i64>` seconds <-> timestamp type).

#![cfg(all(feature = "chrono", feature = "jiff"))]

use chrono::{DateTime, Datelike, SecondsFormat, TimeZone, Utc};
use jiff::Timestamp;

/// (seconds, nanoseconds) instants: named edges plus a seeded sweep.
fn corpus() -> Vec<(i64, u32)> {
    let mut out = vec![
        (0, 0),                // epoch
        (0, 1),                // first nanosecond after the epoch
        (0, 999_999_999),      // last nanosecond before 1s
        (-1, 0),               // one second before the epoch
        (-1, 1),               // negative instant, sub-second
        (-1, 999_999_999),     // just before the epoch
        (951_782_400, 0),      // 2000-02-29 (leap day, leap century)
        (1_709_164_800, 0),    // 2024-02-29 (leap day)
        (1_704_067_199, 0),    // month end
        (1_735_689_599, 0),    // year end
        (2_147_483_647, 0),    // 2038 (i32 time_t boundary)
        (4_102_444_800, 0),    // 2100-01-01 (non-leap century starts)
        (253_402_300_799, 0),  // jiff upper extreme
        (-253_402_300_800, 0), // jiff lower extreme
        (253_402_300_800, 0),  // one past jiff's upper extreme
        (-253_402_300_801, 0), // one past jiff's lower extreme
        (86_399, 0),           // last second of 1970-01-01
        (86_400, 0),           // first second of 1970-01-02
        (i64::MAX, 0),
        (i64::MIN, 0),
    ];
    let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
    for _ in 0..256 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let secs = (x % 500_000_000_000) as i64 - 250_000_000_000;
        let nanos = ((x >> 40) % 1_000_000_000) as u32;
        out.push((secs, nanos));
    }
    out
}

/// Exact instant in nanoseconds plus the chrono value, if chrono can
/// represent it.
fn chrono_instant(secs: i64, nanos: u32) -> Option<(i128, DateTime<Utc>)> {
    let dt = DateTime::from_timestamp(secs, nanos)?;
    let total =
        i128::from(dt.timestamp()) * 1_000_000_000 + i128::from(dt.timestamp_subsec_nanos());
    Some((total, dt))
}

/// Exact instant in nanoseconds plus the jiff value, if jiff can
/// represent it.
fn jiff_instant(secs: i64, nanos: u32) -> Option<(i128, Timestamp)> {
    let ts = Timestamp::new(secs, i32::try_from(nanos).ok()?).ok()?;
    Some((ts.as_nanosecond(), ts))
}

#[test]
fn chrono_jiff_value_differential() {
    let mut compared = 0_u32;
    let mut mismatches = 0_u32;
    let mut classified_out_of_range = 0_u32;
    for (secs, nanos) in corpus() {
        match (chrono_instant(secs, nanos), jiff_instant(secs, nanos)) {
            (Some((c, _)), Some((j, _))) => {
                compared += 1;
                if c != j {
                    mismatches += 1;
                }
            }
            // jiff's window is year +-9999; chrono goes wider. A value
            // only chrono accepts is classified, never silently dropped.
            (Some(_), None) => classified_out_of_range += 1,
            // jiff must never accept an instant chrono rejects.
            (None, Some(_)) => mismatches += 1,
            (None, None) => {}
        }
    }
    eprintln!(
        "value differential: compared={compared} mismatches={mismatches} \
         classified_out_of_range={classified_out_of_range}"
    );
    assert!(compared > 256, "the corpus must exercise the common range");
    assert_eq!(mismatches, 0, "instant mismatches inside the shared range");
}

#[test]
fn chrono_jiff_rfc3339_render_differential() {
    let mut compared = 0_u32;
    let mut mismatches = 0_u32;
    let mut classified = 0_u32;
    // Whole seconds only: sub-second values use different fraction policies
    // (chrono groups by 3/6/9 digits, jiff prints the exact fraction), a
    // formatting policy delta, not a value delta.
    for (secs, _) in corpus() {
        let (Some((_, dt)), Some((_, ts))) = (chrono_instant(secs, 0), jiff_instant(secs, 0))
        else {
            continue;
        };
        compared += 1;
        // chrono's RFC3339 writer has no era for year <= 0; jiff extends the
        // ISO year field. Compare the civil range both dialects share.
        if !(1..=9999).contains(&dt.year()) {
            classified += 1;
            continue;
        }
        let c = dt.to_rfc3339_opts(SecondsFormat::Secs, true);
        let j = ts.to_string();
        if c != j {
            mismatches += 1;
            eprintln!("render mismatch: {secs}s chrono={c} jiff={j}");
        }
    }
    eprintln!(
        "render differential: compared={compared} mismatches={mismatches} classified={classified}"
    );
    assert!(compared > 200);
    assert_eq!(mismatches, 0, "RFC3339 render mismatches in the shared era");
}

#[test]
fn chrono_jiff_store_mapping_differential() {
    // flag-kit's sqlite path maps stored i64 seconds to a timestamp on read
    // and back on write. Compare both mappings on whole-second values.
    let mut compared = 0_u32;
    let mut mismatches = 0_u32;
    let mut classified_out_of_range = 0_u32;
    for (secs, _) in corpus() {
        let chrono_read = Utc.timestamp_opt(secs, 0).single().map(|dt| dt.timestamp());
        let jiff_read = Timestamp::from_second(secs).ok().map(|ts| ts.as_second());
        match (chrono_read, jiff_read) {
            (Some(c), Some(j)) => {
                compared += 1;
                if c != j || c != secs {
                    mismatches += 1;
                }
            }
            (Some(_), None) => classified_out_of_range += 1,
            (None, Some(_)) => mismatches += 1,
            (None, None) => {}
        }
    }
    eprintln!(
        "store differential: compared={compared} mismatches={mismatches} \
         classified_out_of_range={classified_out_of_range}"
    );
    assert!(compared > 256);
    assert_eq!(mismatches, 0, "store round-trip mismatches");
}

#[test]
fn chrono_jiff_now_agrees() {
    // Both clock reads are the same system clock; allow one second of skew.
    let jiff_now = flag_kit::FlagChange::now(
        flag_kit::FlagName::new("dualrun_now").unwrap(),
        false,
        true,
        "test",
    )
    .when;
    let chrono_now = Utc::now().timestamp();
    eprintln!("now: jiff={jiff_now} chrono={chrono_now}");
    assert!(
        (jiff_now - chrono_now).abs() <= 1,
        "the two clock reads disagree by more than one second"
    );
}

#[test]
fn chrono_jiff_subsecond_second_field_classified() {
    // The store writes `as_second`/`timestamp` of a possibly sub-second
    // timestamp. For whole seconds the two agree (covered above). For
    // sub-second values chrono floors and jiff truncates: the second field
    // can differ by one, only for instants before the epoch. Classify it
    // instead of hiding it.
    let mut compared = 0_u32;
    let mut deltas = 0_u32;
    for (secs, nanos) in corpus() {
        let (Some((_, dt)), Some((_, ts))) =
            (chrono_instant(secs, nanos), jiff_instant(secs, nanos))
        else {
            continue;
        };
        compared += 1;
        // chrono floors, jiff truncates toward zero: for a negative
        // sub-second instant the second fields differ by exactly one
        // (chrono the more negative). Never for whole seconds or after
        // the epoch.
        let d = dt.timestamp() - ts.as_second();
        if d != 0 {
            deltas += 1;
            assert!(
                d == -1,
                "second-field delta outside the classified set: {d} at {secs}s+{nanos}ns"
            );
            assert!(
                dt.timestamp() < 0 && nanos != 0,
                "second-field delta must only occur for sub-second instants before the epoch"
            );
        }
    }
    eprintln!("subsecond second-field: compared={compared} classified_deltas={deltas}");
    assert!(compared > 256);
}
