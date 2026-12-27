//! Shared measurement helpers: counting allocator, percentiles, CSV rows.
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::{Duration, Instant},
};

pub struct Counting;
pub static ALLOCS: AtomicU64 = AtomicU64::new(0);
pub static BYTES: AtomicU64 = AtomicU64::new(0);
pub static LIVE: AtomicU64 = AtomicU64::new(0);
pub static PEAK: AtomicU64 = AtomicU64::new(0);

fn grow(n: u64) {
    ALLOCS.fetch_add(1, Relaxed);
    BYTES.fetch_add(n, Relaxed);
    let live = LIVE.fetch_add(n, Relaxed) + n;
    PEAK.fetch_max(live, Relaxed);
}
// SAFETY: forwards every call unchanged to the system allocator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        grow(l.size() as u64);
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        grow(l.size() as u64);
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size() as u64, Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        LIVE.fetch_sub(l.size() as u64, Relaxed);
        grow(n as u64);
        unsafe { System.realloc(p, l, n) }
    }
}
pub fn live() -> u64 {
    LIVE.load(Relaxed)
}

pub struct Stats {
    pub n: usize,
    pub mean: f64,
    pub p50: u64,
    pub p95: u64,
    pub p99: u64,
    pub min: u64,
    pub max: u64,
}
pub fn stats(mut v: Vec<u64>) -> Stats {
    v.sort_unstable();
    let n = v.len().max(1);
    if v.is_empty() {
        v.push(0);
    }
    let p = |q: usize| v[(q * n).div_ceil(100) - 1];
    Stats {
        n,
        mean: v.iter().sum::<u64>() as f64 / n as f64,
        p50: p(50),
        p95: p(95),
        p99: p(99),
        min: v[0],
        max: v[n - 1],
    }
}
pub const HEADER: &str = "scenario,n,samples,mean_ns,p50_ns,p95_ns,p99_ns,min_ns,max_ns,allocs_per_op,bytes_per_op";
/// Warm up, then sample until 500 samples or the time budget is used up.
pub fn bench(name: &str, n: usize, warm: usize, mut f: impl FnMut(usize)) -> u64 {
    let begin = Instant::now();
    for i in 0..warm {
        f(i);
        if begin.elapsed() > Duration::from_millis(400) {
            break;
        }
    }
    let mut v = Vec::with_capacity(500);
    let (a, b) = (ALLOCS.load(Relaxed), BYTES.load(Relaxed));
    let begin = Instant::now();
    while v.len() < 500 && (v.len() < 5 || begin.elapsed() < Duration::from_millis(900)) {
        let i = warm + v.len();
        let t = Instant::now();
        f(i);
        v.push(t.elapsed().as_nanos() as u64);
    }
    let k = v.len() as f64;
    let (a, b) = (ALLOCS.load(Relaxed) - a, BYTES.load(Relaxed) - b);
    let s = stats(v);
    println!(
        "{name},{n},{},{:.0},{},{},{},{},{},{:.1},{:.0}",
        s.n, s.mean, s.p50, s.p95, s.p99, s.min, s.max, a as f64 / k, b as f64 / k
    );
    s.p50
}
/// Single measurement for work that cannot be repeated cheaply.
pub fn once<T>(name: &str, n: usize, f: impl FnOnce() -> T) -> T {
    let (a, b) = (ALLOCS.load(Relaxed), BYTES.load(Relaxed));
    let t = Instant::now();
    let r = f();
    let e = t.elapsed().as_nanos();
    println!(
        "{name},{n},1,{e},{e},{e},{e},{e},{e},{},{}",
        ALLOCS.load(Relaxed) - a, BYTES.load(Relaxed) - b
    );
    r
}
/// xorshift, so every run is reproducible.
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (self.next() % 10_000) as f32 / 10_000. * (b - a)
    }
}
pub fn label(i: usize) -> String {
    format!("Item {i} value {}", i * 7919 % 10007)
}
