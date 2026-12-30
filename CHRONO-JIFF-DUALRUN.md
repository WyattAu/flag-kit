# CHRONO-JIFF-DUALRUN: ZZ1 tier-1 batch 2 on flag-kit

Date: 2026-12-22. Lane ZZ1. Source inventory:
`engineering-standards/docs/CHRONO-INVENTORY.md` (flag-kit is tier 1,
effort S). Precedents: clock-kit `CHRONO-JIFF-PILOT.md` (83b1d7d), time-kit
`CHRONO-JIFF-DUALRUN.md` (30ceda1), XX2 batch 1 (auditlog 593e391, authbox
76eb4dc, billing-kit c7f0996).

## Verdict

flag-kit's chrono surface is one optional typed field (`Flag::created_at`),
two constructors around it, and the sqlite store conversions. Timestamp-only:
no timezone-aware code, no parsing, no formatting. The jiff arm agrees with
the chrono arm everywhere both can represent a value: **0 mismatches**
across 272 compared instants, 272 render checks, and 272 store round-trips.
The `jiff` feature now selects jiff's `Timestamp`; chrono stays the default
for one release.

## Inventory (before this change)

| file:line | item | kind |
|---|---|---|
| Cargo.toml:23 | `chrono = { version = "0.4", features = ["serde"], optional = true }` | dependency edge |
| Cargo.toml:38 | `chrono = ["dep:chrono"]` | feature edge |
| src/flag.rs:114 | `pub created_at: Option<DateTime<Utc>>` | typed field |
| src/flag.rs:142 | `Flag::with_created_at(..., DateTime<Utc>)` | constructor |
| src/flag.rs:218 | `chrono::Utc::now().timestamp()` in `FlagChange::now` | timestamp |
| src/store.rs:258 | read conversion `i64` seconds to `DateTime<Utc>` (get) | timestamp |
| src/store.rs:279 | write conversion `DateTime<Utc>` to `i64` seconds (set) | timestamp |
| src/store.rs:328 | read conversion in `list` | timestamp |
| tests/config_matrix.rs:138 | chrono arm of `knob_with_created_at_default_none_vs_set_some` | test |

Classification: 0 date-only; 3 timestamp conversions plus 1 now(); 0
timezone-aware; 0 parse/format; 2 typed surfaces (field, constructor); 2
dependency edges.

## What was built (strangler phase 0 to 2)

- `jiff = { version = "1.1", features = ["serde"], optional = true }` and a
  plain `jiff` feature (`jiff = ["dep:jiff"]`). Non-default.
- When both features are on, jiff wins: `Flag::created_at` is
  `Option<jiff::Timestamp>`, `Flag::with_created_at` takes a `Timestamp`,
  `FlagChange::now` uses `Timestamp::now().as_second()`, and the sqlite
  store maps `i64` seconds to and from `Timestamp` (out-of-range values fall
  back to now, the same fallback shape as the chrono arm).
- The chrono arms are unchanged, re-gated `all(feature = "chrono",
  not(feature = "jiff"))`. The no-feature arm (`Option<i64>`) is re-gated
  `not(any(chrono, jiff))`. Nothing chrono-typed was deleted.
- `tests/config_matrix.rs` keeps the i64 arm, keeps the chrono arm, and adds
  the jiff arm of the same knob test.

## Differential corpus

`tests/chrono_jiff_dualrun.rs`, gated on both engines
(`cargo test --features "jiff chrono"`): 20 named edges plus a 256-value
seeded xorshift sweep, as (seconds, nanoseconds) instants. Edges include the
epoch and sub-second neighbours on both sides, leap days 2000-02-29 and
2024-02-29, month end, year end, the 2038 boundary, 2100-01-01, jiff's
extremes (plus or minus 253402300799/800), and `i64::MIN`/`i64::MAX`.

## Differential result

- Exact instants (nanoseconds): 272 compared, **0 mismatches**. Classified:
  2 values accepted by chrono but outside jiff's year range (about
  plus or minus 9999); `i64::MIN`/`i64::MAX` are rejected by both.
- RFC3339 render (whole seconds, shared era): 272 compared, **0
  mismatches**. Classified: 99 values outside the year 1 to 9999 window
  where chrono's writer and jiff's ISO year field use different dialects.
- Store mapping (`i64` seconds round trip, the get/set/list conversions):
  272 compared, **0 mismatches**, 2 classified out of range.
- Clock reads: `FlagChange::now` (jiff arm) and `Utc::now().timestamp()`
  returned the identical second (1797950838 == 1797950838).
- Classified, not hidden: the store's second field for sub-second values
  differs by exactly one before the epoch, because chrono floors and jiff
  truncates toward zero (126 corpus instants, every delta -1). Whole-second
  values, which is what the store ever persists, never differ.

## Switch and deletion step

- The reads switched behind the feature in this commit: the field type, the
  constructors, the store conversions, and the tests. chrono remains the
  default for one release.
- Deletion step (next release, after the chrono to jiff ADR): remove the
  chrono dependency and its feature, drop the `all(chrono, not(jiff))`
  gates to plain `not(jiff)` re-gating, delete the `jiff` feature toggle,
  and read jiff unconditionally. If the ADR is no-go, delete the jiff
  dependency, feature, and arms instead. The chrono path is not deleted in
  this lane.

## Notes

- With `--all-features` the chrono crate is compiled but unreferenced (the
  jiff arm wins), so cargo emits its `unused_dependencies` manifest warning.
  That is inherent to the dual-run phase and disappears with the deletion
  step above.

## Deletion executed (lane J1, RUSTSEC-2026-0543)

The documented deletion step is applied (77876a5, version 3.0.0): chrono
left the dependency graph, jiff is the only engine, the dual-run
differential harness is retired. Classified-delta notes above are retained
as the migration evidence. The advisory deny (cargo deny advisories,
RUSTSEC-2026-0543) is clear.
