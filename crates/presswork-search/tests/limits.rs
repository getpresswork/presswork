use std::time::{Duration, Instant};

use presswork_search::PageIndex;
use uuid::Uuid;

const PRESS: Uuid = Uuid::from_u128(1);
const EDITIONS: u128 = 25;
const PAGES: usize = 400;
const WORDS_ON_A_PAGE: usize = 300;
const VOCABULARY: u64 = 4_000;
const SEARCHES: u64 = 200;
const LIMIT: Duration = Duration::from_millis(100);

struct Numbers(u64);

impl Numbers {
    fn next(&mut self, end: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % end
    }

    fn page(&mut self) -> String {
        let words: Vec<String> = (0..WORDS_ON_A_PAGE)
            .map(|_| {
                let number = self.next(VOCABULARY).min(self.next(VOCABULARY));
                format!("word{number}")
            })
            .collect();
        words.join(" ")
    }
}

#[test]
#[ignore = "a performance limit, which the CI job Performance checks in a release build"]
fn a_search_in_ten_thousand_pages_is_fast() {
    let folder = tempfile::tempdir().unwrap();
    let index = PageIndex::open(folder.path()).unwrap();
    let mut numbers = Numbers(1455);
    for edition in 0..EDITIONS {
        let pages: Vec<String> = (0..PAGES).map(|_| numbers.page()).collect();
        let work = Uuid::from_u128(100 + edition);
        let edition = Uuid::from_u128(1_000 + edition);
        index.put(PRESS, work, edition, &pages).unwrap();
    }

    let mut found = 0;
    let mut times: Vec<Duration> = (0..SEARCHES)
        .map(|number| {
            let words = format!("word{} word{}", number % 20, number * 7 % 200);
            let start = Instant::now();
            found += index.search(PRESS, &words, 50).unwrap().len();
            start.elapsed()
        })
        .collect();
    times.sort();
    let slow = times[times.len() * 95 / 100];

    eprintln!("search in 10,000 pages: {slow:?} (limit {LIMIT:?})");
    assert!(found > 1_000, "only {found} pages found");
    assert!(slow <= LIMIT, "a search took {slow:?}");
}
