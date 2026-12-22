use std::time::Instant;

fn pct(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

fn report(label: &str, laps: &mut [f64]) {
    laps.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "{label:<28} min {:5.2} median {:5.2} p95 {:5.2} p99 {:5.2} max {:5.2} ms",
        laps[0],
        pct(laps, 0.5),
        pct(laps, 0.95),
        pct(laps, 0.99),
        laps[laps.len() - 1]
    );
}

fn main() {
    let src = vec![7u8; 3 * 1024 * 1024];
    let mut dst = vec![0u8; 3 * 1024 * 1024];
    let mut laps = Vec::new();
    for _ in 0..3000 {
        let t = Instant::now();
        dst.copy_from_slice(&src);
        std::hint::black_box(&dst);
        laps.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    report("3 MB memcpy", &mut laps);

    let mut laps = Vec::new();
    let mut acc = 0.0f64;
    for _ in 0..3000 {
        let t = Instant::now();
        for i in 0..2_000_000u32 {
            acc += (i as f64).sqrt();
        }
        std::hint::black_box(acc);
        laps.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    report("2M sqrt (register only)", &mut laps);
}
