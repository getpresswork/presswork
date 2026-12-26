use std::sync::Arc;
use std::time::Duration;

use presswork_typst::{Output, PagedDocument, page_sizes, render_page};

const SYLLABLES: [&str; 16] = [
    "pa", "per", "ink", "ma", "ter", "fo", "lio", "ble", "ra", "ton", "se", "ver", "li", "na",
    "dor", "mi",
];

pub(crate) struct Numbers(pub(crate) u64);

impl Numbers {
    pub(crate) fn next(&mut self) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap_or(0)
    }

    pub(crate) fn word(&mut self) -> String {
        let count = 1 + self.next() % 4;
        (0..count)
            .map(|_| SYLLABLES[self.next() % SYLLABLES.len()])
            .collect()
    }

    pub(crate) fn words(&mut self, count: usize) -> String {
        let words: Vec<String> = (0..count).map(|_| self.word()).collect();
        words.join(" ")
    }
}

fn document(output: &Output) -> Option<&PagedDocument> {
    output.analysis.as_ref()?.shared_document().map(Arc::as_ref)
}

pub(crate) fn show(output: &Output, first: usize) -> usize {
    let Some(document) = document(output) else {
        return 0;
    };
    for index in first..first + 2 {
        let _ = render_page(document, index, 2.0, false);
    }
    page_sizes(document, false).len()
}

pub(crate) fn memory_in_mib(name: &str) -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|line| line.starts_with(name))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib / 1024)
}

pub(crate) fn slow_and_median(mut times: Vec<Duration>) -> (Duration, Duration) {
    times.sort();
    (times[times.len() * 9 / 10], times[times.len() / 2])
}
