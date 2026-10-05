//! Gold-set accuracy vs the previous substring rules, plus a microbench.

use crate::classify::{AiClass, classify_name};
use crate::classify_baseline::{classify_legacy, GOLD};

fn hits(classify: fn(&str) -> AiClass) -> usize {
    GOLD.iter()
        .filter(|(name, gold)| classify(name) == *gold)
        .count()
}

fn false_clean_on_secret(classify: fn(&str) -> AiClass) -> usize {
    GOLD.iter()
        .filter(|(name, gold)| {
            *gold == AiClass::Secret && classify(name).can_clean()
        })
        .count()
}

#[test]
fn bench_classify_accuracy_and_speed() {
    let old = hits(classify_legacy);
    let new = hits(classify_name);
    let old_leak = false_clean_on_secret(classify_legacy);
    let new_leak = false_clean_on_secret(classify_name);
    eprintln!(
        "classify gold {}/{}  legacy {}/{}  secret-false-clean legacy={} now={}",
        new,
        GOLD.len(),
        old,
        GOLD.len(),
        old_leak,
        new_leak
    );
    for (name, gold) in GOLD {
        let was = classify_legacy(name);
        let now = classify_name(name);
        if was != now {
            eprintln!("  delta {name}: {was:?} -> {now:?} (gold {gold:?})");
        }
    }
    assert_eq!(new_leak, 0, "must never mark a gold Secret as cleanable");
    assert!(
        new > old,
        "expected accuracy to rise: now {new} vs legacy {old}"
    );

    let names: Vec<&str> = GOLD.iter().map(|(name, _)| *name).collect();
    let warmup = names.iter().fold(0_u64, |acc, name| {
        acc.wrapping_add(u64::from(classify_name(name).can_clean()))
    });
    let rounds = 50_000_u32;
    let start = std::time::Instant::now();
    let mut sink = warmup;
    for _ in 0..rounds {
        for name in &names {
            sink = sink.wrapping_add(u64::from(classify_name(name).can_clean()));
        }
    }
    let elapsed = start.elapsed();
    let calls = u64::from(rounds) * names.len() as u64;
    let ns = elapsed.as_nanos() / u128::from(calls);
    eprintln!("classify_name {calls} calls in {elapsed:?} (~{ns} ns/call) sink={sink}");
    assert!(ns < 50_000, "classify_name got slower than 50µs/call: {ns} ns");
}
