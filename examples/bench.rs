//! Dependency-free micro-benchmark.
//!
//!     cargo run --release --example bench
//!
//! Deliberately modest in what it claims. This is a timing harness, not a
//! rigorous benchmark: single-threaded, wall-clock, no warmup statistics, no
//! outlier rejection, and no comparison against the Python original. Use it to
//! notice a regression on the same machine, not to quote absolute figures.
//!
//! Build with `--release`. A debug build carries overflow checks and no
//! inlining; measured across repeated runs it is 3-12x slower depending on the
//! operation.
//!
//! Expect noise. On a 2-core mobile CPU with frequency scaling, repeated runs
//! of the same binary varied by up to ~300% on the cheapest operations. Take a
//! median over several runs before believing any single number.

use std::hint::black_box;
use std::time::Instant;

use semantic_version::Version;

/// Inputs spanning the cheap and expensive paths: bare cores, prereleases with
/// numeric and alphanumeric identifiers, and long build metadata.
const INPUTS: &[&str] = &[
    "1.2.3",
    "0.0.0",
    "10.20.30",
    "1.0.0-alpha",
    "1.0.0-alpha.1",
    "1.0.0-beta.11",
    "1.0.0-rc.1+build.1",
    "1.1.3-rc42.3-14-15.24+build.2012-04-13.223",
    "1.1.3+build.2012-04-13.HUY.alpha-12.1",
    "1.0.0-x.7.z.92",
];

fn bench<T>(label: &str, iters: u32, mut f: impl FnMut() -> T) {
    // One untimed pass so the first-call costs do not land in the measurement.
    black_box(f());

    let start = Instant::now();
    for _ in 0..iters {
        black_box(f());
    }
    let elapsed = start.elapsed();

    let total_ops = iters as u64 * INPUTS.len() as u64;
    let ns_per_op = elapsed.as_nanos() as f64 / total_ops as f64;
    println!(
        "  {:<26} {:>10.1} ns/op   {:>9.2} M ops/s   ({:?} for {} ops)",
        label,
        ns_per_op,
        1000.0 / ns_per_op,
        elapsed,
        total_ops
    );
}

fn main() {
    if cfg!(debug_assertions) {
        println!("WARNING: debug build. Re-run with --release; these numbers are not useful.\n");
    }

    let iters = 20_000;
    println!(
        "semantic-version micro-benchmark  ({} inputs x {} iterations)\n",
        INPUTS.len(),
        iters
    );

    let parsed: Vec<Version> = INPUTS.iter().map(|s| Version::parse(s).unwrap()).collect();

    println!("parse");
    bench("Version::parse", iters, || {
        for s in INPUTS {
            black_box(Version::parse(black_box(s)).unwrap());
        }
    });

    println!("\ndisplay");
    bench("to_string", iters, || {
        for v in &parsed {
            black_box(black_box(v).to_string());
        }
    });

    println!("\ncompare");
    bench("precedence_cmp", iters, || {
        for v in &parsed {
            black_box(black_box(v).precedence_cmp(&parsed[0]));
        }
    });
    bench("cmp_with_build", iters, || {
        for v in &parsed {
            black_box(black_box(v).cmp_with_build(&parsed[0]));
        }
    });
    bench("eq", iters, || {
        for v in &parsed {
            black_box(black_box(v) == &parsed[0]);
        }
    });

    println!("\nbump / truncate");
    bench("next_major", iters, || {
        for v in &parsed {
            black_box(black_box(v).next_major());
        }
    });
    bench("truncate(Patch)", iters, || {
        for v in &parsed {
            black_box(black_box(v).truncate(semantic_version::TruncateLevel::Patch));
        }
    });

    println!("\nround trip (parse + to_string)");
    bench("parse -> to_string", iters, || {
        for s in INPUTS {
            black_box(Version::parse(black_box(s)).unwrap().to_string());
        }
    });

    println!("\nNote: parse allocates a String per identifier, so inputs with long");
    println!("prerelease/build sections cost more than bare `1.2.3` cores. Comparison");
    println!("and truncation do no parsing and are correspondingly cheap.");
}
