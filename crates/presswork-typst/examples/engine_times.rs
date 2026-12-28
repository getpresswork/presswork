//! Measures the time and the memory that Typst needs for one book.
//!
//! `engine_times BOOK official|corrected` opens the book, adds five words one at a time, and
//! changes one title. It prints the result as one line of JavaScript Object Notation (JSON).

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use presswork_typst::{Datetime, Fonts, Output, PageLayout, Stop, World, analyze_then};

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

const MAIN: &str = "main.typ";
const WORDS: [&str; 5] = [" ink", " paper", " thread", " glue", " board"];
const LIMIT: Duration = Duration::from_mins(15);

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Book {
    world: Mutex<World>,
    main: String,
    output: Option<Output>,
}

impl Book {
    fn new(folder: &Path, layout: PageLayout) -> Result<Self> {
        let fonts = Arc::new(Fonts::embedded());
        let today = Datetime::from_ymd(2026, 12, 26);
        let world = World::open(fonts, today, folder.to_path_buf(), Path::new(MAIN));
        Ok(Self {
            world: Mutex::new(world.with_page_layout(layout)),
            main: fs::read_to_string(folder.join(MAIN))?,
            output: None,
        })
    }

    /// Gives the seconds until the pages are ready. The checks that follow do not count.
    fn compile(&mut self) -> Result<f64> {
        let start = Instant::now();
        let mut ready = None;
        let stop = Stop::new(LIMIT);
        analyze_then(&self.world, &self.main, &stop, |output: Output| {
            ready = output.has_pages().then(|| start.elapsed());
            self.output = Some(output);
        });
        Ok(ready.ok_or("Typst made no pages.")?.as_secs_f64())
    }

    fn change(&mut self, file: &Path, text: &str) -> Result<f64> {
        let mut world = self.world.lock().map_err(|_| "The compiler stopped.")?;
        world.set_text(file, text);
        drop(world);
        self.compile()
    }

    fn pages(&self) -> Result<usize> {
        let analysis = self.output.as_ref().and_then(|it| it.analysis.as_ref());
        let document = analysis.and_then(|it| it.shared_document());
        Ok(document.ok_or("The book has no pages.")?.pages().len())
    }
}

fn middle_chapter(folder: &Path) -> Result<PathBuf> {
    let mut names = fs::read_dir(folder.join("chapters"))?
        .map(|entry| entry.map(|it| PathBuf::from("chapters").join(it.file_name())))
        .collect::<std::io::Result<Vec<_>>>()?;
    names.retain(|name| name.extension().is_some_and(|it| it == "typ"));
    names.sort();
    let middle = names.len() / 2;
    Ok(names
        .into_iter()
        .nth(middle)
        .ok_or("The book has no chapters.")?)
}

/// Adds a word before the last word of the paragraph that ends nearest to the middle.
fn with_word(text: &str, word: &str) -> Result<String> {
    let (end, _) = text
        .match_indices("\n\n")
        .filter(|&(end, _)| text[..end].ends_with('.'))
        .min_by_key(|&(end, _)| end.abs_diff(text.len() / 2))
        .ok_or("The chapter has no paragraph.")?;
    let at = text[..end - 1]
        .rfind(' ')
        .ok_or("The paragraph has only one word.")?;
    Ok(format!("{}{word}{}", &text[..at], &text[at..]))
}

fn most_memory_in_mib() -> Result<u64> {
    let status = fs::read_to_string("/proc/self/status")?;
    let line = status.lines().find(|line| line.starts_with("VmHWM:"));
    let kib = line.and_then(|line| line.split_whitespace().nth(1));
    Ok(kib
        .ok_or("Linux did not give the memory.")?
        .parse::<u64>()?
        / 1024)
}

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [folder, layout] = arguments.as_slice() else {
        return Err("Usage: engine_times BOOK official|corrected".into());
    };
    let folder = Path::new(folder);
    let layout = match layout.as_str() {
        "official" => PageLayout::Official,
        "corrected" => PageLayout::Corrected,
        _ => return Err("The pages are official or corrected.".into()),
    };

    let mut book = Book::new(folder, layout)?;
    let open = book.compile()?;
    let pages = book.pages()?;
    let file = middle_chapter(folder)?;
    let mut text = fs::read_to_string(folder.join(&file))?;
    let mut words = Vec::new();
    for word in WORDS {
        text = with_word(&text, word)?;
        words.push(book.change(&file, &text)?);
    }
    let title = match text.find("\n== ") {
        Some(at) => {
            text.insert_str(at + 4, "New ");
            book.change(&file, &text)?
        }
        None => 0.0,
    };
    let memory = most_memory_in_mib()?;
    println!(
        "{{\"pages\":{pages},\"open\":{open:.3},\"words\":{words:.3?},\"title\":{title:.3},\
         \"memory\":{memory}}}"
    );
    Ok(())
}
