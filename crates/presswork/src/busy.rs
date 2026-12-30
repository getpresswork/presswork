use std::collections::HashSet;
use std::time::Duration;

use iced::Subscription;
use iced::futures::channel::mpsc;
use iced::futures::{SinkExt, Stream};
use sysinfo::{
    MINIMUM_CPU_UPDATE_INTERVAL, Pid, ProcessRefreshKind, ProcessesToUpdate, System,
    get_current_pid,
};

const TICK: Duration = Duration::from_secs(5);
/// The part of all processors that other programs use, from 0 to 1.
const HIGH: f32 = 0.7;
const LOW: f32 = 0.5;
const TICKS_TO_START: u8 = 4;
const TICKS_TO_END: u8 = 2;

/// Reports when other programs keep the computer busy, and when they stop.
#[derive(Debug, Default)]
struct Watch {
    is_busy: bool,
    ticks: u8,
}

impl Watch {
    fn see(&mut self, others: f32) -> Option<bool> {
        let (changes, needed) = if self.is_busy {
            (others < LOW, TICKS_TO_END)
        } else {
            (others >= HIGH, TICKS_TO_START)
        };
        self.ticks = if changes { self.ticks + 1 } else { 0 };
        if self.ticks < needed {
            return None;
        }
        self.ticks = 0;
        self.is_busy = !self.is_busy;
        Some(self.is_busy)
    }
}

/// Reads how much of the processors all programs use together.
struct Meter {
    system: System,
    own: Option<Pid>,
    /// The use of each program is the use since the last look at all programs.
    knows_programs: bool,
}

impl Meter {
    fn new() -> Option<Self> {
        let mut system = System::new().ok()?;
        system.refresh_cpu_usage();
        Some(Self {
            system,
            own: get_current_pid().ok(),
            knows_programs: false,
        })
    }

    /// The part of the processors that programs other than Presswork use.
    fn others(&mut self) -> f32 {
        self.system.refresh_cpu_usage();
        let all = self.system.global_cpu_usage() / 100.0;
        if all < LOW {
            self.knows_programs = false;
            return all;
        }
        let programs = ProcessRefreshKind::nothing().with_cpu().without_tasks();
        self.system
            .refresh_processes_specifics(ProcessesToUpdate::All, true, programs);
        let knew = std::mem::replace(&mut self.knows_programs, true);
        if knew {
            (all - self.own_part()).max(0.0)
        } else {
            0.0
        }
    }

    /// The windows of Presswork and the programs that they started, for example the tests.
    fn own_part(&self) -> f32 {
        let programs = self.system.processes();
        let Some(name) = self
            .own
            .and_then(|own| programs.get(&own))
            .map(sysinfo::Process::name)
        else {
            return 0.0;
        };
        let parents = programs
            .iter()
            .map(|(id, program)| (*id, program.parent(), program.name() == name));
        let used: f32 = family(parents)
            .iter()
            .filter_map(|id| programs.get(id))
            .map(sysinfo::Process::cpu_usage)
            .sum();
        let processors = u16::try_from(self.system.cpus().len()).unwrap_or(u16::MAX);
        used / 100.0 / f32::from(processors.max(1))
    }
}

/// The first programs and all programs that these started.
fn family(programs: impl Iterator<Item = (Pid, Option<Pid>, bool)>) -> HashSet<Pid> {
    let mut others = Vec::new();
    let mut family = HashSet::new();
    for (id, parent, is_first) in programs {
        if is_first {
            family.insert(id);
        } else if let Some(parent) = parent {
            others.push((id, parent));
        }
    }
    loop {
        let before = family.len();
        for (id, parent) in &others {
            if family.contains(parent) {
                family.insert(*id);
            }
        }
        if family.len() == before {
            return family;
        }
    }
}

/// Sends a message only when the state changes, because each message draws the window.
fn watch() -> impl Stream<Item = bool> {
    iced::stream::channel(1, async |mut output: mpsc::Sender<bool>| {
        let Some(mut meter) = Meter::new() else {
            return;
        };
        let mut watch = Watch::default();
        loop {
            tokio::time::sleep(TICK.max(MINIMUM_CPU_UPDATE_INTERVAL)).await;
            let read = tokio::task::spawn_blocking(move || {
                let others = meter.others();
                (meter, others)
            });
            let Ok((used, others)) = read.await else {
                return;
            };
            meter = used;
            if let Some(is_busy) = watch.see(others) {
                tracing::info!(is_busy, others, "The load from other programs changed");
                if output.send(is_busy).await.is_err() {
                    return;
                }
            }
        }
    })
}

pub(crate) fn changes() -> Subscription<bool> {
    Subscription::run(watch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(loads: &[f32]) -> Vec<Option<bool>> {
        let mut watch = Watch::default();
        loads.iter().map(|load| watch.see(*load)).collect()
    }

    #[test]
    fn a_short_load_is_not_a_busy_computer() {
        assert_eq!(seen(&[0.9, 0.9, 0.9, 0.2, 0.9, 0.9, 0.9]), [None; 7]);
    }

    #[test]
    fn a_load_that_stays_makes_the_computer_busy_until_it_falls() {
        let changes = seen(&[0.9, 0.9, 0.9, 0.9, 0.6, 0.3, 0.6, 0.3, 0.3]);

        let mut expected = [None; 9];
        expected[3] = Some(true);
        expected[8] = Some(false);
        assert_eq!(changes, expected);
    }

    #[test]
    fn a_program_that_a_program_of_presswork_started_belongs_to_presswork() {
        let pid = Pid::from_u32;
        let programs = [
            (pid(4), Some(pid(3)), false),
            (pid(3), Some(pid(2)), false),
            (pid(2), Some(pid(1)), true),
            (pid(5), Some(pid(1)), false),
        ];

        let family = family(programs.into_iter());

        assert_eq!(family, HashSet::from([pid(2), pid(3), pid(4)]));
    }

    #[test]
    fn the_meter_gives_a_part_of_the_processors() {
        let mut meter = Meter::new().unwrap();

        let others = meter.others();

        assert!((0.0..=1.0).contains(&others), "{others}");
    }
}
