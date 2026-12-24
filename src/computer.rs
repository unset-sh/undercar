//! What the computer that an agent works on can still take. Several agents share one, and none of
//! them sees what the others run. A value that a system does not give is left out. Nothing here
//! goes into the log, because the log can be public.
use crate::{Result, connect::home};
use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs::{self, File},
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant, SystemTime},
};
use sysinfo::{
    CpuRefreshKind, DiskRefreshKind, Disks, MemoryRefreshKind, ProcessRefreshKind,
    ProcessesToUpdate, RefreshKind, System,
};

/// Programs that run or wait for a processor core, per core. One full test run comes to about 1.
const OVERLOADED: f64 = 2.0;
/// How long an agent that heard about it is left alone.
const AGAIN: Duration = Duration::from_secs(15 * 60);
/// With less in use than this, there is room for one more large run.
const ROOM: f32 = 75.0;
/// With less free memory than this, one more program makes all of them slow.
const TIGHT: f64 = 0.05;
/// How long the use of the processor is watched. A test run has short pauses.
const SAMPLE: Duration = Duration::from_secs(3);
/// How long a run needs until it can be seen, before the next one may look.
const BEGIN: Duration = Duration::from_secs(10);
/// Programs named as the busiest, and how many cores one of them has to use.
const BUSIEST: usize = 5;
const USES: f32 = 0.3;
const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

/// The load of the last minute, and the cores that it is shared by. `UNDERCAR_LOAD` replaces
/// both, or a test would depend on what else runs. With `quick`, nothing if it is surely low.
fn load(quick: bool) -> Option<(f64, usize)> {
    if let Ok(set) = std::env::var("UNDERCAR_LOAD") {
        let (load, cores) = set.split_once('/')?;
        return Some((load.parse().ok()?, cores.parse().ok()?));
    }
    // Windows has no such number, and the library begins to count only when it is asked.
    if cfg!(windows) {
        return None;
    }
    let load = System::load_average().ok()?.one;
    // The library reads much more to count the cores, and mostly there is nothing to say.
    #[allow(clippy::cast_precision_loss)]
    if quick && load < OVERLOADED * allowed().unwrap_or(1) as f64 {
        return None;
    }
    // Not the cores that a container may use, because the load is that of the whole computer.
    let kind = RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing());
    let cores = System::new_with_specifics(kind).ok()?.cpus().len();
    (cores > 0).then_some((load, cores))
}

/// The cores that programs here may use. In a container it can be fewer than there are.
fn allowed() -> Option<usize> {
    Some(thread::available_parallelism().ok()?.get())
}

fn overloaded((load, cores): (f64, usize)) -> bool {
    #[allow(clippy::cast_precision_loss)]
    let cores = cores as f64;
    load >= OVERLOADED * cores
}

/// The file that notes when something was said. Its name tells nothing.
fn mark(kind: &str, what: impl Hash) -> Option<PathBuf> {
    let mut hasher = DefaultHasher::new();
    what.hash(&mut hasher);
    let name = format!("{kind}{:016x}", hasher.finish());
    Some(home().ok()?.join("computer").join(name))
}

fn age(path: &Path) -> Option<Duration> {
    fs::metadata(path).ok()?.modified().ok()?.elapsed().ok()
}

/// Whether something was said less than `again` ago.
pub(crate) fn told(kind: &str, what: impl Hash, again: Duration) -> bool {
    let age = mark(kind, what).and_then(|told| age(&told));
    age.is_some_and(|age| age < again)
}

/// Writes down that something happened now, and returns when it did, or did last.
pub(crate) fn happened(kind: &str, what: impl Hash, now: bool) -> Option<SystemTime> {
    let mark = mark(kind, what)?;
    if now {
        fs::create_dir_all(mark.parent()?).ok()?;
        fs::write(&mark, "").ok()?;
    }
    fs::metadata(&mark).ok()?.modified().ok()
}

/// Notes that something is said now. `None` if it was said less than `again` ago, or if that
/// cannot be noted, because then it would come every time.
pub(crate) fn untold(kind: &str, what: impl Hash, again: Duration) -> Option<()> {
    let told = mark(kind, what)?;
    if age(&told).is_some_and(|age| age < again) {
        return None;
    }
    let folder = told.parent()?;
    fs::create_dir_all(folder).ok()?;
    for old in fs::read_dir(folder).ok()?.flatten() {
        let mine = old.file_name().to_string_lossy().starts_with(kind);
        if mine && age(&old.path()).is_some_and(|age| age >= again) {
            let _ = fs::remove_file(old.path());
        }
    }
    fs::write(&told, "").ok()
}

/// What an agent hears before its next command if the computer is overloaded. `who` is the
/// session and the agent. It hears it again only after a while.
pub(crate) fn warning(who: (&str, &str)) -> Option<String> {
    let (load, cores) = load(true).filter(|l| overloaded(*l))?;
    untold("told-", who, AGAIN)?;
    Some(format!(
        "This computer is overloaded: load {load:.0} on {cores} cores. Run only the tests for what you change. Before a run of all tests or a large build, wait for room: undercar computer --wait; COMMAND. It waits up to 10 minutes, so run it in the background or allow the time. If a test only timed out, run it alone before you look for a fault in the code.\n"
    ))
}

/// How much of the memory is free, and all of it, in bytes. Inside a container with a limit, its
/// own numbers count.
fn memory(system: &System) -> Option<(u64, u64)> {
    // On macOS, what the library calls available includes memory that is in use.
    let all = system.total_memory();
    let here = (all.saturating_sub(system.used_memory()), all);
    let limit = system.cgroup_limits();
    // What the group calls free leaves out files kept in memory, which the system gives back.
    let limit = limit.map(|l| (l.total_memory.saturating_sub(l.rss), l.total_memory));
    let limit = limit.filter(|l| l.1 > 0 && l.1 < all);
    let least = limit.filter(|l| l.0 < here.0).unwrap_or(here);
    (all > 0).then_some(least)
}

fn system() -> Result<System> {
    let kind = RefreshKind::nothing()
        .with_cpu(CpuRefreshKind::nothing().with_usage())
        .with_memory(MemoryRefreshKind::nothing().with_ram());
    Ok(System::new_with_specifics(kind)?)
}

/// Looks at what each program uses since the last look.
fn programs(system: &mut System) {
    let kind = ProcessRefreshKind::nothing().with_cpu().without_tasks();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
}

/// The use of all cores since the last look, in percent. `None` if the system does not tell, for
/// which the library says 0. In a container with a smaller limit, nothing tells when it is reached.
fn used(system: &System) -> Option<f32> {
    Some(system.global_cpu_usage()).filter(|used| *used > 0.0)
}

#[allow(clippy::cast_precision_loss)]
fn gib(bytes: u64) -> f64 {
    bytes as f64 / GIB
}

/// The answer to `undercar computer`.
pub fn look(place: &Path) -> Result<String> {
    let mut system = system()?;
    programs(&mut system);
    thread::sleep(Duration::from_secs(1));
    // The other way round, a slow look at the programs would count as their use.
    programs(&mut system);
    system.refresh_cpu_usage();
    let mut out = String::new();
    match load(false) {
        Some((load, cores)) => {
            let much = match overloaded((load, cores)) {
                true => ", overloaded",
                false => "",
            };
            writeln!(
                out,
                "load: {load:.1} on {cores} cores in the last minute{much}"
            )?;
        }
        None => writeln!(out, "load: this system does not tell")?,
    }
    let cores = system.cpus().len();
    match (used(&system), allowed().filter(|n| *n < cores)) {
        (None, _) => writeln!(out, "processor: this system does not tell")?,
        (Some(used), None) => writeln!(out, "processor: {used:.0}% of {cores} cores in use")?,
        (Some(used), Some(mine)) => writeln!(
            out,
            "processor: {used:.0}% of {cores} cores in use. Programs here may use {mine}"
        )?,
    }
    if let Some((free, all)) = memory(&system) {
        let (free, all) = (gib(free), gib(all));
        writeln!(out, "memory: {free:.1} of {all:.1} GiB free")?;
    }
    if let Some(free) = disk(place) {
        writeln!(out, "disk: {:.0} GiB free here", gib(free))?;
    }
    let mut busy: BTreeMap<String, (f32, usize)> = BTreeMap::new();
    for process in system.processes().values() {
        let name = process.name().to_string_lossy();
        // Any program can choose its name.
        let name = name.replace(char::is_control, " ");
        let one = busy.entry(name).or_default();
        one.0 += process.cpu_usage() / 100.0;
        one.1 += 1;
    }
    let mut busy: Vec<_> = busy.into_iter().filter(|(_, b)| b.0 >= USES).collect();
    busy.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
    let busy: Vec<_> = busy
        .iter()
        .take(BUSIEST)
        .map(|(name, (cores, n))| match n {
            1 => format!("{name} {cores:.1} cores"),
            n => format!("{name} {cores:.1} cores in {n} processes"),
        })
        .collect();
    if !busy.is_empty() {
        writeln!(out, "busiest: {}", busy.join(", "))?;
    }
    Ok(out)
}

/// The free space where this folder is. `None` for a disk that the library does not list, such as
/// one in the network.
fn disk(place: &Path) -> Option<u64> {
    let kind = DiskRefreshKind::nothing().with_storage();
    let disks = Disks::new_with_refreshed_list_specifics(kind).ok()?;
    #[cfg(unix)]
    let here = {
        use std::os::unix::fs::MetadataExt;
        let device = |path: &Path| Some(fs::metadata(path).ok()?.dev());
        let device_here = device(place)?;
        disks
            .iter()
            .find(|d| device(d.mount_point()) == Some(device_here))
    };
    #[cfg(not(unix))]
    let here = {
        let place = std::path::absolute(place).ok()?;
        let here = disks.iter().filter(|d| place.starts_with(d.mount_point()));
        here.max_by_key(|d| d.mount_point().components().count())
    };
    Some(here?.available_space())
}

/// Whether one more large run would find room. `None` if the system does not tell.
fn room(system: &mut System) -> Option<bool> {
    system.refresh_cpu_usage();
    thread::sleep(SAMPLE);
    system.refresh_cpu_usage();
    system.refresh_memory();
    #[allow(clippy::cast_precision_loss)]
    let tight = memory(system).is_some_and(|(free, all)| (free as f64) < TIGHT * all as f64);
    Some(used(system)? < ROOM && !tight)
}

/// Waits until the computer has room for one more large run, but never longer than about `limit`.
/// Returns whether it has, or `None` if the system does not tell. Of several that wait, one at a
/// time may look, or all of them would begin at once. The system frees the lock of a program that
/// ended in any way.
pub fn wait(limit: Duration) -> Result<Option<bool>> {
    let folder = home().map(|home| home.join("computer"));
    wait_in(&folder?, limit)
}

/// The file whose lock says whose turn it is. It is empty until a first run has begun.
fn turn(folder: &Path) -> Option<File> {
    fs::create_dir_all(folder).ok()?;
    let mut file = File::options();
    let file = file.create(true).truncate(false).write(true);
    file.open(folder.join("turn")).ok()
}

fn wait_in(folder: &Path, limit: Duration) -> Result<Option<bool>> {
    let end = Instant::now() + limit;
    let mut system = system()?;
    // A sandbox can forbid to write there. Then looking is still better than nothing.
    let turn = turn(folder);
    if let Some(turn) = &turn {
        while let Err(fs::TryLockError::WouldBlock) = turn.try_lock() {
            if Instant::now() >= end {
                return Ok(Some(false));
            }
            thread::sleep(Duration::from_millis(500));
        }
        // The run before may have just begun.
        let last = turn.metadata().ok().filter(|m| m.len() > 0);
        let last = last.and_then(|m| m.modified().ok());
        let age = last.and_then(|last| last.elapsed().ok());
        let left = age.and_then(|age| BEGIN.checked_sub(age));
        if let Some(left) = left {
            thread::sleep(left.min(end.saturating_duration_since(Instant::now())));
        }
    }
    let free = loop {
        let free = room(&mut system);
        if free != Some(false) || Instant::now() >= end {
            break free;
        }
    };
    if let Some(turn) = &turn {
        let _ = turn.set_len(1);
        let _ = turn.set_modified(SystemTime::now());
    }
    Ok(free)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_full_run_is_no_overload() {
        assert!(!overloaded((11.0, 10)));
        assert!(overloaded((28.0, 10)));
    }

    #[test]
    fn a_turn_never_holds_anyone_up_for_good() {
        let folder = tempfile::tempdir().unwrap();
        let short = Duration::from_millis(100);
        // Busy or not, it ends, and leaves the turn to the next one.
        wait_in(folder.path(), short).unwrap();
        let turn = File::open(folder.path().join("turn")).unwrap();
        turn.lock().unwrap();
        assert_eq!(wait_in(folder.path(), short).unwrap(), Some(false));
        drop(turn);
        let turn = File::open(folder.path().join("turn")).unwrap();
        turn.try_lock().unwrap();
        // A place where nothing can be written does not end the wait early.
        let file = folder.path().join("turn");
        wait_in(&file.join("x"), short).unwrap();
    }

    #[test]
    fn memory_is_read_here() {
        let (free, all) = memory(&system().unwrap()).unwrap();
        assert!(free <= all);
    }
}
