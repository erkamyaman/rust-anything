use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use serde::Serialize;

use super::{
    CaseMeta, Config, Expect, FRESH_DIR, NoiseKind, Normalizers, Problem, Run, Spec, Status,
    cases_dir, check_timeout, compare_with, load_specs, redact_repo_bytes, repo_forms, run_in,
    settle, shell_split, temp_dir, wait_between_passes, walk_files, wild_in,
};
use crate::analyze::par_map;
use crate::effects::EffectsConfig;
use crate::obligations::stack_for;
use crate::report::count;

const MAX_WRITERS: usize = 100;
const MAX_LOOKS: usize = 3000;
const MAX_PAIRS: usize = 500;
const MAX_STATE_BYTES: u64 = 1 << 30;

pub struct Options<'a> {
    pub repo: &'a Path,
    pub build: Option<&'a str>,
    pub timeout_secs: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct Difference {
    pub writer: String,
    pub reader: String,
    pub problems: Vec<Problem>,
}

#[derive(Debug, Serialize)]
pub struct Outcome {
    pub build: Vec<String>,
    pub states: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub writers_left_out: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub writers_failed: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub build_failed_to_write: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_read_back: Vec<String>,
    pub readers: usize,
    pub pairs_found: usize,
    pub pairs: usize,
    pub reads_tried: usize,
    pub reads_possible: usize,
    pub unstable: usize,
    pub rollback_pairs: usize,
    pub build_reads_original: Vec<Difference>,
    pub original_reads_build: Vec<Difference>,
}

impl Outcome {
    pub fn passed(&self) -> bool {
        self.build_reads_original.is_empty()
            && self.original_reads_build.is_empty()
            && self.build_failed_to_write.is_empty()
    }

    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![format!(
            "{} of written files, read back by {}: {} where the original's answer shows the write{}.",
            count(self.states, "different set"),
            count(self.readers, "recorded case"),
            count(self.pairs, "pair"),
            if self.pairs + self.unstable < self.pairs_found {
                format!(
                    " ({} of {} tried)",
                    self.pairs + self.unstable,
                    self.pairs_found
                )
            } else {
                String::new()
            }
        )];
        for (what, differences, pairs) in [
            (
                "The build reads what the original wrote",
                &self.build_reads_original,
                self.pairs,
            ),
            (
                "The original reads what the build wrote (a rollback)",
                &self.original_reads_build,
                self.rollback_pairs,
            ),
        ] {
            lines.push(format!(
                "{what}: {} of {pairs} answers the same",
                pairs - differences.len()
            ));
            for d in differences.iter().take(10) {
                let first = d.problems.first();
                lines.push(format!(
                    "- {} writes, {} reads: {}",
                    d.writer,
                    d.reader,
                    first
                        .and_then(|p| p.detail.lines().next())
                        .filter(|_| first.is_some_and(|p| p.field == "status"))
                        .map_or_else(
                            || first.map_or("", |p| p.field.as_str()).to_string() + " differs",
                            str::to_string
                        )
                ));
            }
            if differences.len() > 10 {
                lines.push(format!("- ... and {} more", differences.len() - 10));
            }
        }
        for (names, what) in [
            (
                &self.build_failed_to_write,
                "The build did not exit as the original did on these writes, so nothing read them back (run `app replay` first)",
            ),
            (
                &self.writers_failed,
                "Not tried, the original itself fails there",
            ),
            (
                &self.writers_left_out,
                "Not tried, over the limit of writes",
            ),
            (
                &self.not_read_back,
                "Not checked, no recorded case's answer shows the write (record one that reads it back with `app record --inputs`)",
            ),
        ] {
            if !names.is_empty() {
                let more = names.len().saturating_sub(10);
                lines.push(format!(
                    "{what}: {}{}",
                    names[..names.len() - more].join(", "),
                    if more > 0 {
                        format!(" and {more} more")
                    } else {
                        String::new()
                    }
                ));
            }
        }
        if self.reads_tried < self.reads_possible {
            lines.push(format!(
                "Over the limit: {} of {} reads were tried",
                self.reads_tried, self.reads_possible
            ));
        }
        if self.unstable > 0 {
            lines.push(format!(
                "Left out, the answers changed from one run to the next: {}",
                count(self.unstable, "pair")
            ));
        }
        lines.push(
            "This is a test, not a proof: only what the recorded cases write was tried, each read once after one write."
                .to_string(),
        );
        lines
    }
}

struct Kept(PathBuf);

impl Kept {
    fn cwd(&self) -> PathBuf {
        self.0.join("cwd")
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct State<'a> {
    writer: &'a Spec,
    original: [Kept; 2],
    build: Option<Kept>,
}

struct Programs<'a> {
    repo: PathBuf,
    original: &'a [String],
    build: &'a [String],
    timeout: Duration,
    effects: Option<EffectsConfig>,
    fresh: Option<PathBuf>,
    norm: Normalizers,
    meta: Option<CaseMeta>,
}

type Answers = Vec<Result<(Kept, Run)>>;

struct Pair<'s, 'a> {
    state: &'s State<'a>,
    reader: &'a Spec,
}

struct Compared {
    writer: String,
    reader: String,
    stable: bool,
    build_reads: Vec<Problem>,
    original_reads: Option<Vec<Problem>>,
}

impl Programs<'_> {
    fn run(&self, command: &[String], spec: &Spec, base: Option<&Path>) -> Result<(Kept, Run)> {
        let kept = Kept(temp_dir("handoff")?);
        let run = run_in(
            command,
            &self.repo,
            &spec.case,
            self.timeout,
            &kept.0,
            self.effects.as_ref(),
            base,
            false,
        )?;
        Ok((kept, run))
    }

    fn read(&self, command: &[String], reader: &Spec, state: &Kept) -> Result<Run> {
        self.run(command, reader, Some(&state.cwd()))
            .map(|(_, run)| run)
    }
    fn write<'a>(&self, writers: &[&'a Spec], failed: &mut Failed) -> Result<Vec<State<'a>>> {
        let pass = |command: &[String]| -> Answers {
            par_map(writers, stack_for(0), |spec| {
                self.run(command, spec, self.fresh.as_deref())
            })
        };
        let first = pass(self.original);
        let build = pass(self.build);
        wait_between_passes()?;
        let second = pass(self.original);
        let mut states = Vec::new();
        for (((spec, one), port), two) in writers.iter().zip(first).zip(build).zip(second) {
            let ((one, first), (port, ported), (two, again)) = (one?, port?, two?);
            if first.status != Status::Code(0) || again.status != Status::Code(0) {
                failed.original.push(spec.name.clone());
                continue;
            }
            let wrote = ported.status == first.status;
            if !wrote {
                failed.build.push(spec.name.clone());
            }
            states.push(State {
                writer: spec,
                original: [one, two],
                build: wrote.then_some(port),
            });
        }
        Ok(states)
    }
    fn shows_the_write(&self, reader: &Spec, run: &Run) -> bool {
        let status = match (&reader.status, &run.status) {
            (Expect::Code(e), Status::Code(a)) => e == a,
            (Expect::Failed, Status::Code(a)) => *a != 0,
            _ => false,
        };
        let entry = self.meta.as_ref().and_then(|m| m.cases.get(&reader.name));
        let forms = repo_forms(&self.repo);
        !status
            || [("stdout", &run.stdout), ("stderr", &run.stderr)]
                .iter()
                .any(|(field, actual)| {
                    reader.texts.get(field).is_none_or(|expected| {
                        compare_with(
                            &self.norm,
                            &redact_repo_bytes(expected, &forms),
                            actual,
                            reader.binary,
                            self.norm.unordered(&reader.name, field),
                            wild_in(entry, field),
                        )
                        .is_some()
                    })
                })
    }

    fn compare(&self, pair: &Pair) -> Result<Compared> {
        let Pair { state, reader } = pair;
        let one = self.read(self.original, reader, &state.original[0])?;
        let two = self.read(self.original, reader, &state.original[1])?;
        let settled = settle(&self.norm, &reader.case, &one, &two);
        let noise = |field: &str| {
            settled
                .noise
                .iter()
                .find(|(f, _)| f == field)
                .map(|(_, kind)| *kind)
        };
        let stable = one.status == two.status
            && one.status != Status::Timeout
            && !["stdout", "stderr"].iter().any(|field| {
                noise(field).is_some_and(|kind| settled.binary || matches!(kind, NoiseKind::Lines))
            });
        let problems = |run: &Run| -> Vec<Problem> {
            let mut problems = Vec::new();
            if run.status != one.status {
                problems.push(Problem::new(
                    "status",
                    format!("expected {}, got {}\n", one.status, run.status),
                ));
            }
            for (field, expected, actual) in [
                ("stdout", &settled.stdout, &run.stdout),
                ("stderr", &settled.stderr, &run.stderr),
            ] {
                if field == "stderr"
                    && run.status == one.status
                    && one.status != Status::Code(0)
                    && self.norm.stderr.passes(expected, actual)
                {
                    continue;
                }
                let kind = noise(field);
                if let Some(detail) = compare_with(
                    &self.norm,
                    expected,
                    actual,
                    settled.binary,
                    kind == Some(NoiseKind::Order),
                    kind == Some(NoiseKind::Values),
                ) {
                    problems.push(Problem::new(field, detail));
                }
            }
            problems
        };
        let (build_reads, original_reads) = if stable {
            (
                problems(&self.read(self.build, reader, &state.original[0])?),
                state
                    .build
                    .as_ref()
                    .map(|build| {
                        self.read(self.original, reader, build)
                            .map(|r| problems(&r))
                    })
                    .transpose()?,
            )
        } else {
            (Vec::new(), None)
        };
        Ok(Compared {
            writer: state.writer.name.clone(),
            reader: reader.name.clone(),
            stable,
            build_reads,
            original_reads,
        })
    }

    fn compare_all(&self, pairs: &[Pair]) -> Result<Vec<Compared>> {
        par_map(pairs, stack_for(0), |pair| self.compare(pair))
            .into_iter()
            .collect()
    }
}

#[derive(Default)]
struct Failed {
    original: Vec<String>,
    build: Vec<String>,
}

fn size(dir: Option<&Path>) -> u64 {
    dir.into_iter()
        .flat_map(walk_files)
        .filter_map(|path| Some(std::fs::metadata(path).ok()?.len()))
        .sum()
}

fn digest(dir: &Path) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    for path in walk_files(dir) {
        path.strip_prefix(dir).unwrap_or(&path).hash(&mut hasher);
        std::fs::read(&path).unwrap_or_default().hash(&mut hasher);
    }
    hasher.finish()
}

fn distinct(states: Vec<State<'_>>) -> Vec<State<'_>> {
    let mut seen = BTreeSet::new();
    states
        .into_iter()
        .filter(|s| {
            seen.insert((
                digest(&s.original[0].cwd()),
                s.build.as_ref().map(|b| digest(&b.cwd())),
            ))
        })
        .collect()
}

fn spread<T: Copy>(by_state: &[Vec<T>], limit: usize) -> Vec<(usize, T)> {
    let longest = by_state.iter().map(Vec::len).max().unwrap_or(0);
    (0..longest)
        .flat_map(|round| {
            by_state
                .iter()
                .enumerate()
                .filter(move |(_, readers)| round < readers.len())
                .map(move |(i, readers)| (i, readers[(round + i) % readers.len()]))
        })
        .take(limit)
        .collect()
}

pub fn handoff(opts: &Options) -> Result<Outcome> {
    check_timeout(opts.timeout_secs)?;
    let repo = crate::walk::resolve_root(opts.repo)?;
    let dir = cases_dir(&repo);
    let config = Config::load(&repo)?.with_context(|| {
        format!(
            "no recording in {}: run `rust-anything app record {} -- <command>` first",
            dir.display(),
            super::cli_path(opts.repo)
        )
    })?;
    ensure!(
        config.http.is_none(),
        "`app handoff` is for a CLI, and the recording in {} is a server's. Try both directions by hand: stop one version, start the other on the same files",
        dir.display()
    );
    ensure!(
        !config.run.is_empty(),
        "the recording in {} does not say how to run the original: record again",
        dir.display()
    );
    ensure!(
        config.effects.as_ref().is_none_or(|e| e.db_reset.is_none()),
        "this recording resets its data with --db-reset, so one case cannot read what another wrote. `app handoff` needs the data in files given with --fresh"
    );
    let build = match opts.build {
        Some(build) => shell_split(build)?,
        None => config.run.clone(),
    };
    ensure!(!build.is_empty(), "the build command is empty");
    let specs = load_specs(&dir)?;
    let fresh = (!config.fresh.is_empty()).then(|| dir.join(FRESH_DIR));
    if let Some(fresh) = &fresh {
        ensure!(
            fresh.is_dir(),
            "no {}: record again to snapshot the fresh files",
            fresh.display()
        );
    }
    let programs = Programs {
        original: &config.run,
        build: &build,
        timeout: Duration::from_secs(opts.timeout_secs.unwrap_or(config.timeout_secs).max(1)),
        effects: config.effects.clone().and_then(|mut effects| {
            effects.db_dump = None;
            effects.dumped.clear();
            (!effects.is_empty()).then_some(effects)
        }),
        norm: Normalizers::new(&config)?,
        meta: CaseMeta::load(&dir)?,
        repo,
        fresh,
    };
    let places: BTreeMap<&String, usize> = config.recorded.iter().zip(0..).collect();
    let mut cases: Vec<&Spec> = specs
        .iter()
        .filter(|s| !matches!(s.status, Expect::Skip | Expect::Killed))
        .collect();
    cases.sort_by_key(|s| (places.get(&s.name).copied().unwrap_or(usize::MAX), &s.name));
    let mut writers: Vec<&Spec> = cases
        .iter()
        .filter(|s| s.out_dir.is_some() || s.removed.is_some())
        .copied()
        .collect();
    ensure!(
        !writers.is_empty(),
        "no recorded case writes or removes a file, so there is nothing one version could leave for the other. Record a command that writes with --inputs, and give the files it uses with --fresh"
    );
    let room = MAX_STATE_BYTES / (3 * size(programs.fresh.as_deref())).max(1);
    let room = usize::try_from(room)
        .unwrap_or(usize::MAX)
        .clamp(1, MAX_WRITERS);
    let left_out: Vec<String> = writers
        .split_off(room.min(writers.len()))
        .iter()
        .map(|s| s.name.clone())
        .collect();

    let mut failed = Failed::default();
    let states = distinct(programs.write(&writers, &mut failed)?);
    let looks: Vec<(usize, &Spec)> = cases
        .iter()
        .flat_map(|reader| (0..states.len()).map(move |state| (state, *reader)))
        .take(MAX_LOOKS)
        .collect();
    let shown: Vec<Result<bool>> = par_map(&looks, stack_for(0), |(state, reader)| {
        let run = programs.read(&config.run, reader, &states[*state].original[0])?;
        Ok(programs.shows_the_write(reader, &run))
    });
    let mut by_state: Vec<Vec<&Spec>> = vec![Vec::new(); states.len()];
    for ((state, reader), shown) in looks.iter().zip(shown) {
        if shown? {
            by_state[*state].push(reader);
        }
    }
    let pairs_found: usize = by_state.iter().map(Vec::len).sum();
    ensure!(
        pairs_found > 0,
        "no recorded case's answer depends on what another case wrote, so nothing was handed over ({}). Record a command that reads the written files back with --inputs{}",
        count(states.len(), "write"),
        if failed.original.is_empty() {
            String::new()
        } else {
            format!(
                "; {} failed in the original itself",
                count(failed.original.len(), "other write")
            )
        }
    );
    let pairs: Vec<Pair> = spread(&by_state, MAX_PAIRS)
        .into_iter()
        .map(|(state, reader)| Pair {
            state: &states[state],
            reader,
        })
        .collect();
    let compared = programs.compare_all(&pairs)?;
    let differs = |c: &Compared| {
        !c.build_reads.is_empty() || c.original_reads.as_ref().is_some_and(|p| !p.is_empty())
    };
    let suspects: Vec<&Pair> = pairs
        .iter()
        .zip(&compared)
        .filter(|(_, c)| differs(c))
        .map(|(pair, _)| pair)
        .collect();
    let confirmed = programs.confirm(&suspects)?;

    let mut outcome = Outcome {
        build: build.clone(),
        states: states.len(),
        writers_left_out: left_out,
        not_read_back: states
            .iter()
            .zip(&by_state)
            .filter(|(_, readers)| readers.is_empty())
            .map(|(s, _)| s.writer.name.clone())
            .collect(),
        writers_failed: failed.original,
        build_failed_to_write: failed.build,
        readers: by_state
            .iter()
            .flatten()
            .map(|s| &s.name)
            .collect::<BTreeSet<_>>()
            .len(),
        pairs_found,
        pairs: 0,
        reads_tried: looks.len(),
        reads_possible: cases.len() * states.len(),
        unstable: 0,
        rollback_pairs: 0,
        build_reads_original: Vec::new(),
        original_reads_build: Vec::new(),
    };
    for c in compared {
        let again = confirmed.get(&(c.writer.clone(), c.reader.clone()));
        if !c.stable || (differs(&c) && !again.is_some_and(|a| a.0 || a.1)) {
            outcome.unstable += 1;
            continue;
        }
        outcome.pairs += 1;
        outcome.rollback_pairs += usize::from(c.original_reads.is_some());
        for (problems, twice, list) in [
            (
                c.build_reads,
                again.is_some_and(|a| a.0),
                &mut outcome.build_reads_original,
            ),
            (
                c.original_reads.unwrap_or_default(),
                again.is_some_and(|a| a.1),
                &mut outcome.original_reads_build,
            ),
        ] {
            if !problems.is_empty() && twice {
                list.push(Difference {
                    writer: c.writer.clone(),
                    reader: c.reader.clone(),
                    problems,
                });
            }
        }
    }
    ensure!(
        outcome.pairs > 0,
        "the original's answers changed from one run to the next in all {}, so nothing was compared: record with --normalize for the part that changes",
        count(outcome.unstable, "pair")
    );
    Ok(outcome)
}

impl Programs<'_> {
    fn confirm(&self, suspects: &[&Pair]) -> Result<BTreeMap<(String, String), (bool, bool)>> {
        let mut writers: Vec<&Spec> = Vec::new();
        for pair in suspects {
            if !writers.iter().any(|w| w.name == pair.state.writer.name) {
                writers.push(pair.state.writer);
            }
        }
        if writers.is_empty() {
            return Ok(BTreeMap::new());
        }
        let states = self.write(&writers, &mut Failed::default())?;
        let pairs: Vec<Pair> = suspects
            .iter()
            .filter_map(|pair| {
                let state = states
                    .iter()
                    .find(|s| s.writer.name == pair.state.writer.name)?;
                Some(Pair {
                    state,
                    reader: pair.reader,
                })
            })
            .collect();
        Ok(self
            .compare_all(&pairs)?
            .into_iter()
            .map(|c| {
                let twice = (
                    !c.build_reads.is_empty(),
                    c.original_reads.is_some_and(|p| !p.is_empty()),
                );
                ((c.writer, c.reader), twice)
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::spread;

    #[test]
    fn every_state_is_read_before_one_is_read_twice() {
        let by_state = vec![vec!['a', 'b', 'c'], vec![], vec!['a', 'b', 'c'], vec!['a']];
        let picked = spread(&by_state, 100);
        assert_eq!(picked.len(), 7);
        assert_eq!(
            picked[..3].iter().map(|(s, _)| *s).collect::<Vec<_>>(),
            [0, 2, 3]
        );
        assert_ne!(picked[0].1, picked[1].1);
        let all: std::collections::BTreeSet<_> = picked.iter().collect();
        assert_eq!(all.len(), 7);
        assert_eq!(spread(&by_state, 2).len(), 2);
    }
}
