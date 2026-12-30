//! Measures how correctly Claude reads tables, and what each one costs.
//!
//! `measure_tables --show FOLDER` writes the pictures of the tables to a folder, without costs.
//! `measure_tables quick` and `measure_tables careful` read each table two times: in a clean PDF
//! file and in a scan of an old copy. They print the highest possible cost and wait for `yes`
//! before the first request.
//!
//! The requests use the key in `ANTHROPIC_API_KEY`, or the sign-in of `ant auth login`.

mod page;
mod score;
mod tables;

use std::error::Error;
use std::io::Write as _;
use std::path::Path;
use std::sync::Arc;

use data_encoding::BASE64;
use presswork_ai::{Claude, Models, Outcome, Reading, Trouble};
use presswork_api::TableReader;
use presswork_typst::Fonts;
use tokio::task::JoinSet;

use crate::page::{Page, pages};
use crate::score::{Score, score};
use crate::tables::{Sample, samples};

/// The requests that run at the same time.
const AT_ONCE: usize = 4;
/// The wrong cells of a table that the program prints.
const EXAMPLES: usize = 6;
const BILLIONTHS_PER_CENT: i64 = 10_000_000;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Task {
    sample: Arc<Sample>,
    kind: &'static str,
    page: Page,
    picture: String,
}

fn main() -> Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["--show", folder] => show(Path::new(folder)),
        ["quick"] => measure(TableReader::Quick),
        ["careful"] => measure(TableReader::Careful),
        _ => Err("Usage: measure_tables --show FOLDER | quick | careful".into()),
    }
}

fn tasks() -> Result<Vec<Task>> {
    let fonts = Arc::new(Fonts::embedded());
    let mut tasks = Vec::new();
    for sample in samples() {
        let sample = Arc::new(sample);
        let (clean, scan) = pages(&fonts, &sample)?;
        for (kind, page) in [("PDF", clean), ("scan", scan)] {
            tasks.push(Task {
                sample: Arc::clone(&sample),
                kind,
                picture: BASE64.encode(&presswork_lift::png(&page.picture)?),
                page,
            });
        }
    }
    Ok(tasks)
}

fn show(folder: &Path) -> Result<()> {
    std::fs::create_dir_all(folder)?;
    for task in tasks()? {
        let name = task.sample.name.replace(' ', "-").to_lowercase();
        let file = folder.join(format!("{name}-{}.png", task.kind.to_lowercase()));
        std::fs::write(&file, presswork_lift::png(&task.page.picture)?)?;
        println!("{}", file.display());
        let exact = score(&task.sample.content, &task.sample.content, &task.page.lines);
        if exact != Score::correct(&task.sample.content) {
            let doubts = presswork_lift::check(&task.sample.content, &task.page.lines);
            println!("  The check finds a fault in the correct table: {doubts:?}");
        }
    }
    Ok(())
}

fn measure(reader: TableReader) -> Result<()> {
    let claude = Claude::signed_in(Models::default())?;
    let tasks = tasks()?;
    let costs = tasks
        .iter()
        .map(|task| claude.highest_cost(reader, &task.page.text));
    println!(
        "{} tables. The highest possible cost is {} cents; the usual cost is much lower.",
        tasks.len(),
        cents(costs.sum())
    );
    print!("Type yes to start: ");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    if answer.trim() != "yes" {
        println!("No request was sent.");
        return Ok(());
    }
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(read_all(&claude, reader, tasks))
}

async fn read_all(claude: &Claude, reader: TableReader, tasks: Vec<Task>) -> Result<()> {
    println!(
        "\n{:<18} {:<5} {:>11} {:>7} {:>7} {:>7}  Other faults",
        "Table", "Page", "Correct", "Marked", "Missed", "Cents"
    );
    let (mut files, mut scans) = (Score::default(), Score::default());
    let mut cost = 0;
    let mut waiting = tasks.into_iter();
    let mut running = JoinSet::new();
    loop {
        while running.len() < AT_ONCE
            && let Some(task) = waiting.next()
        {
            let claude = claude.clone();
            running.spawn(async move {
                let answer = claude.read_table(reader, &task.picture, &task.page.text);
                let answer = answer.await;
                (task, answer)
            });
        }
        let Some(finished) = running.join_next().await else {
            break;
        };
        let (task, answer) = finished?;
        if let Err(trouble @ (Trouble::Key | Trouble::Money | Trouble::Request(_))) = answer {
            return Err(trouble.into());
        }
        let total = if task.page.lines.is_empty() {
            &mut scans
        } else {
            &mut files
        };
        cost += print(&task, answer, total);
    }
    println!(
        "\nPDF files: {} of {} cells are correct. Presswork marked {} of the {} wrong cells.",
        files.right,
        files.cells,
        files.marked,
        files.marked + files.missed
    );
    println!(
        "Scans: {} of {} cells are correct. These scans have no recognized text to compare with.",
        scans.right, scans.cells
    );
    println!("Cost: {} cents.", cents(cost));
    Ok(())
}

/// Prints the line of one table, and gives its cost.
fn print(task: &Task, answer: std::result::Result<Reading, Trouble>, total: &mut Score) -> i64 {
    let name = task.sample.name;
    let reading = match answer {
        Ok(reading) => reading,
        Err(trouble) => {
            println!("{name:<18} {:<5} {trouble}", task.kind);
            return 0;
        }
    };
    let Outcome::Table(table) = &reading.outcome else {
        println!("{name:<18} {:<5} {:?}", task.kind, reading.outcome);
        return reading.cost;
    };
    let score = score(&task.sample.content, table, &task.page.lines);
    println!(
        "{name:<18} {:<5} {:>11} {:>7} {:>7} {:>7}  {}",
        task.kind,
        format!("{} of {}", score.right, score.cells),
        score.marked,
        score.missed,
        cents(reading.cost),
        score.faults.join(", ")
    );
    for (expected, read) in score.wrong.iter().take(EXAMPLES) {
        println!("    {expected:?} was read as {read:?}");
    }
    if score.wrong.len() > EXAMPLES {
        println!("    and {} more", score.wrong.len() - EXAMPLES);
    }
    total.add(&score);
    reading.cost
}

fn cents(billionths: i64) -> String {
    let hundredths = billionths * 100 / BILLIONTHS_PER_CENT;
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}
