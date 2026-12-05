use crate::{Program, State, VmError, Word};
use core::fmt;

pub const MAX_STEPS: u32 = 8192;
pub const MAX_INPUTS: usize = 256;
pub const MAX_CHECKPOINTS: usize = 8;
const MAX_RECORDS: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Name {
    bytes: [u8; 16],
    len: u8,
}

impl Name {
    fn parse(name: &str) -> Result<Self, EngineError> {
        let mut bytes = [0; 16];
        if name.is_empty()
            || name.len() > bytes.len()
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(EngineError::BadName);
        }
        bytes[..name.len()].copy_from_slice(name.as_bytes());
        Ok(Self {
            bytes,
            len: name.len() as u8,
        })
    }
}

impl fmt::Display for Name {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name =
            core::str::from_utf8(&self.bytes[..usize::from(self.len)]).map_err(|_| fmt::Error)?;
        out.write_str(name)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EngineError {
    NoProgram,
    BadName,
    DuplicateName,
    UnknownCheckpoint,
    CheckpointsFull,
    InputsFull,
    NotAtHead,
    InvalidRange,
    StepLimit,
    InputPending,
    NotWaiting,
    CorruptTimeline(u32),
    CorruptSnapshot(Name),
    Vm(VmError),
}

impl fmt::Display for EngineError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoProgram => out.write_str("load a program first"),
            Self::BadName => {
                out.write_str("checkpoint name must be 1-16 ASCII letters, digits, '-' or '_'")
            }
            Self::DuplicateName => out.write_str("checkpoint already exists"),
            Self::UnknownCheckpoint => out.write_str("checkpoint not found"),
            Self::CheckpointsFull => write!(out, "checkpoint storage full ({MAX_CHECKPOINTS})"),
            Self::InputsFull => write!(out, "input log full ({MAX_INPUTS})"),
            Self::NotAtHead => out.write_str("input requires the head of recorded execution"),
            Self::InvalidRange => out.write_str("invalid execution range"),
            Self::StepLimit => write!(out, "instruction history full ({MAX_STEPS})"),
            Self::InputPending => out.write_str("input already pending at this step"),
            Self::NotWaiting => out.write_str("next instruction does not read input"),
            Self::CorruptTimeline(tick) => {
                write!(out, "state or event log mismatch at tick {tick}")
            }
            Self::CorruptSnapshot(name) => write!(out, "checkpoint {name} failed integrity checks"),
            Self::Vm(error) => fmt::Display::fmt(error, out),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event {
    Loaded(Program),
    Input(Word),
    Checkpoint(Name),
    Rewind { from: u32, name: Name },
    Replay { from: u32 },
    Step { from: u32 },
    ExecutionError { pc: u16, error: EngineError },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Record {
    pub tick: u32,
    pub event: Event,
}

impl fmt::Display for Record {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "tick={} ", self.tick)?;
        match self.event {
            Event::Loaded(program) => write!(out, "load {}", program.name()),
            Event::Input(value) => write!(out, "input value={value}"),
            Event::Checkpoint(name) => write!(out, "checkpoint {name}"),
            Event::Rewind { from, name } => write!(out, "rewind {name} from={from}"),
            Event::Replay { from } => write!(out, "replay from={from}"),
            Event::Step { from } => write!(out, "step from={from}"),
            Event::ExecutionError { pc, error } => write!(out, "execution-error pc={pc}: {error}"),
        }
    }
}

#[derive(Clone, Copy)]
struct Snapshot {
    name: Name,
    state: State,
    hash: u64,
}

#[derive(Clone, Copy)]
struct Input {
    tick: u32,
    value: Word,
}

pub struct Engine {
    state: Option<State>,
    hashes: [u64; MAX_STEPS as usize + 1],
    head: u32,
    inputs: [Input; MAX_INPUTS],
    input_len: usize,
    snapshots: [Option<Snapshot>; MAX_CHECKPOINTS],
    records: [Option<Record>; MAX_RECORDS],
    audit_next: usize,
    audit_len: usize,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub const fn new() -> Self {
        Self {
            state: None,
            hashes: [0; MAX_STEPS as usize + 1],
            head: 0,
            inputs: [Input { tick: 0, value: 0 }; MAX_INPUTS],
            input_len: 0,
            snapshots: [None; MAX_CHECKPOINTS],
            records: [None; MAX_RECORDS],
            audit_next: 0,
            audit_len: 0,
        }
    }

    pub fn load(&mut self, program: Program) {
        let state = State::new(program);
        self.state = Some(state);
        self.hashes[0] = state.hash();
        self.head = 0;
        self.input_len = 0;
        self.snapshots.fill(None);
        self.audit_next = 0;
        self.audit_len = 0;
        self.record(0, Event::Loaded(program));
    }

    pub fn state(&self) -> Result<&State, EngineError> {
        self.state.as_ref().ok_or(EngineError::NoProgram)
    }

    pub const fn head(&self) -> u32 {
        self.head
    }

    pub fn history(&self) -> impl Iterator<Item = &Record> {
        let start = (self.audit_next + MAX_RECORDS - self.audit_len) % MAX_RECORDS;
        (0..self.audit_len)
            .filter_map(move |index| self.records[(start + index) % MAX_RECORDS].as_ref())
    }

    pub fn record_input(&mut self, value: Word) -> Result<(), EngineError> {
        let state = *self.state()?;
        self.check_state(&state)?;
        if state.tick != self.head {
            return Err(EngineError::NotAtHead);
        }
        if !state.expects_input() {
            return Err(EngineError::NotWaiting);
        }
        if usize::from(state.input_cursor) != self.input_len {
            return Err(EngineError::InputPending);
        }
        if self.head == MAX_STEPS {
            return Err(EngineError::StepLimit);
        }
        let event = self
            .inputs
            .get_mut(self.input_len)
            .ok_or(EngineError::InputsFull)?;
        *event = Input {
            tick: state.tick,
            value,
        };
        self.input_len += 1;
        self.record(state.tick, Event::Input(value));
        Ok(())
    }

    pub fn checkpoint(&mut self, raw_name: &str) -> Result<(), EngineError> {
        let state = *self.state()?;
        let hash = self.check_state(&state)?;
        let name = Name::parse(raw_name)?;
        if self
            .snapshots
            .iter()
            .flatten()
            .any(|snapshot| snapshot.name == name)
        {
            return Err(EngineError::DuplicateName);
        }
        let slot = self
            .snapshots
            .iter_mut()
            .find(|slot| slot.is_none())
            .ok_or(EngineError::CheckpointsFull)?;
        *slot = Some(Snapshot { name, state, hash });
        self.record(state.tick, Event::Checkpoint(name));
        Ok(())
    }

    pub fn rewind(&mut self, raw_name: &str) -> Result<(), EngineError> {
        let from = self.state()?.tick;
        let name = Name::parse(raw_name)?;
        let snapshot = self
            .snapshots
            .iter()
            .flatten()
            .find(|snapshot| snapshot.name == name)
            .ok_or(EngineError::UnknownCheckpoint)?;
        if self.check_state(&snapshot.state) != Ok(snapshot.hash) {
            return Err(EngineError::CorruptSnapshot(name));
        }
        let state = snapshot.state;
        self.state = Some(state);
        self.record(state.tick, Event::Rewind { from, name });
        Ok(())
    }

    /// Follow the recorded timeline if rewound, then append new execution at its head.
    /// A fault or missing input preserves every instruction completed in this call.
    pub fn step(&mut self, count: u32) -> Result<(), EngineError> {
        let mut state = *self.state()?;
        self.check_state(&state)?;
        if !(1..=MAX_STEPS).contains(&count) {
            return Err(EngineError::InvalidRange);
        }
        let from = state.tick;
        let mut result = Ok(());
        for _ in 0..count {
            match self.next_state(&state) {
                Ok(next) => {
                    if next.tick > self.head {
                        self.head = next.tick;
                        self.hashes[next.tick as usize] = next.hash();
                    }
                    state = next;
                }
                Err(error) => {
                    result = Err(error);
                    break;
                }
            }
        }
        self.state = Some(state);
        if state.tick != from {
            self.record(state.tick, Event::Step { from });
        }
        if let Err(error) = result {
            self.record(
                state.tick,
                Event::ExecutionError {
                    pc: state.pc,
                    error,
                },
            );
        }
        result
    }

    pub fn replay(&mut self, count: u32) -> Result<(), EngineError> {
        let tick = self.state()?.tick;
        let target = tick.checked_add(count).ok_or(EngineError::InvalidRange)?;
        self.replay_to(target)
    }

    /// Re-execute through the target tick and commit only after every hash matches.
    pub fn replay_to(&mut self, target: u32) -> Result<(), EngineError> {
        let mut state = *self.state()?;
        self.check_state(&state)?;
        let from = state.tick;
        if target <= from || target > self.head {
            return Err(EngineError::InvalidRange);
        }
        while state.tick < target {
            match self.next_state(&state) {
                Ok(next) => state = next,
                Err(error) => {
                    self.record(
                        state.tick,
                        Event::ExecutionError {
                            pc: state.pc,
                            error,
                        },
                    );
                    return Err(error);
                }
            }
        }
        self.state = Some(state);
        self.record(state.tick, Event::Replay { from });
        Ok(())
    }

    pub fn verify(&self) -> Result<u64, EngineError> {
        self.check_state(self.state()?)
    }

    fn next_state(&self, state: &State) -> Result<State, EngineError> {
        if state.tick == MAX_STEPS {
            return Err(EngineError::StepLimit);
        }
        let event = self.inputs[..self.input_len].get(usize::from(state.input_cursor));
        if event.is_some_and(|event| event.tick < state.tick) {
            return Err(EngineError::CorruptTimeline(state.tick));
        }
        let input = event
            .filter(|event| event.tick == state.tick)
            .map(|event| event.value);
        let next = state.advance(input).map_err(|error| {
            if state.tick < self.head {
                EngineError::CorruptTimeline(state.tick + 1)
            } else {
                EngineError::Vm(error)
            }
        })?;
        if next.tick <= self.head {
            self.check_state(&next)?;
        }
        Ok(next)
    }

    fn check_state(&self, state: &State) -> Result<u64, EngineError> {
        let hash = state.hash();
        if state.tick > self.head
            || usize::from(state.input_cursor) > self.input_len
            || !state.is_valid()
            || self.hashes.get(state.tick as usize) != Some(&hash)
        {
            return Err(EngineError::CorruptTimeline(state.tick));
        }
        Ok(hash)
    }

    fn record(&mut self, tick: u32, event: Event) {
        self.records[self.audit_next] = Some(Record { tick, event });
        self.audit_next = (self.audit_next + 1) % MAX_RECORDS;
        self.audit_len = (self.audit_len + 1).min(MAX_RECORDS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_copies_the_full_state_and_replays_intermediate_work() {
        let mut engine = Engine::new();
        engine.load(Program::Fibonacci);
        engine.step(3).unwrap();
        engine.checkpoint("stacked").unwrap();
        let saved = *engine.state().unwrap();
        assert_eq!(saved.stack(), &[1]);

        engine.step(23).unwrap();
        let advanced = *engine.state().unwrap();
        assert_eq!((advanced.tick, advanced.pc, advanced.memory[0]), (26, 6, 5));
        assert_eq!(advanced.registers, [5, 8, 0, 0]);
        assert_ne!(advanced.hash(), saved.hash());
        engine.checkpoint("later").unwrap();

        engine.rewind("stacked").unwrap();
        assert_eq!(engine.state(), Ok(&saved));
        engine.replay(23).unwrap();
        assert_eq!(engine.state(), Ok(&advanced));
        assert_eq!(engine.verify(), Ok(advanced.hash()));
        engine.rewind("later").unwrap();
        assert_eq!(engine.state(), Ok(&advanced));
    }

    #[test]
    fn inputs_keep_their_ticks_and_are_consumed_once_per_execution() {
        let mut engine = Engine::new();
        engine.load(Program::Events);
        assert_eq!(engine.step(1), Err(EngineError::Vm(VmError::InputRequired)));
        engine.record_input(7).unwrap();
        assert_eq!(engine.record_input(8), Err(EngineError::InputPending));
        engine.checkpoint("pending").unwrap();
        engine.step(4).unwrap();
        engine.record_input(11).unwrap();
        engine.step(4).unwrap();
        let forward = *engine.state().unwrap();
        assert_eq!(
            (forward.tick, forward.input_cursor, forward.memory[0]),
            (8, 2, 18)
        );

        engine.rewind("pending").unwrap();
        assert_eq!(engine.record_input(99), Err(EngineError::NotAtHead));
        engine.replay_to(4).unwrap();
        assert_eq!(engine.state().unwrap().input_cursor, 1);
        engine.step(4).unwrap();
        assert_eq!(engine.state(), Ok(&forward));
        let mut events = engine.history().filter_map(|record| match record.event {
            Event::Input(value) => Some((record.tick, value)),
            _ => None,
        });
        assert_eq!(events.next(), Some((0, 7)));
        assert_eq!(events.next(), Some((4, 11)));
        assert_eq!(events.next(), None);
    }

    #[test]
    fn corrupted_checkpoint_cannot_replace_the_live_state() {
        let mut engine = Engine::new();
        engine.load(Program::Counter);
        engine.checkpoint("saved").unwrap();
        engine.step(4).unwrap();
        let intact = *engine.state().unwrap();
        let snapshot = engine.snapshots[0].as_mut().unwrap();
        snapshot.state.memory[15] = 123;
        assert_eq!(
            engine.rewind("saved"),
            Err(EngineError::CorruptSnapshot(Name::parse("saved").unwrap()))
        );
        assert_eq!(engine.state(), Ok(&intact));
    }

    #[test]
    fn replay_validates_intermediate_hashes_and_is_transactional() {
        let mut engine = Engine::new();
        engine.load(Program::Events);
        engine.checkpoint("start").unwrap();
        engine.record_input(7).unwrap();
        engine.step(4).unwrap();
        engine.rewind("start").unwrap();
        let before = *engine.state().unwrap();
        engine.hashes[2] ^= 1;
        assert_eq!(engine.replay_to(4), Err(EngineError::CorruptTimeline(2)));
        assert_eq!(engine.state(), Ok(&before));
        assert_eq!(engine.history().last().unwrap().tick, 1);

        engine.hashes[2] ^= 1;
        engine.inputs[0].value = 8;
        assert_eq!(engine.replay_to(4), Err(EngineError::CorruptTimeline(1)));
        assert_eq!(engine.state(), Ok(&before));
    }

    #[test]
    fn validates_names_ranges_and_checkpoint_capacity() {
        let mut engine = Engine::new();
        assert_eq!(engine.verify(), Err(EngineError::NoProgram));
        engine.load(Program::Counter);
        assert_eq!(
            engine.rewind("missing"),
            Err(EngineError::UnknownCheckpoint)
        );
        for invalid in ["", "a?", "12345678901234567", "é"] {
            assert_eq!(engine.checkpoint(invalid), Err(EngineError::BadName));
        }
        assert_eq!(engine.replay(0), Err(EngineError::InvalidRange));
        assert_eq!(engine.replay(1), Err(EngineError::InvalidRange));
        assert_eq!(engine.step(u32::MAX), Err(EngineError::InvalidRange));
        assert_eq!(engine.record_input(1), Err(EngineError::NotWaiting));
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
        assert_eq!(names.len(), MAX_CHECKPOINTS);
        for name in names {
            engine.checkpoint(name).unwrap();
            engine.step(1).unwrap();
        }
        assert_eq!(engine.checkpoint("a"), Err(EngineError::DuplicateName));
        assert_eq!(
            engine.checkpoint("overflow"),
            Err(EngineError::CheckpointsFull)
        );
        engine.rewind("h").unwrap();
        assert_eq!(engine.state().unwrap().tick, 7);
        engine.load(Program::Fibonacci);
        assert_eq!(engine.rewind("a"), Err(EngineError::UnknownCheckpoint));
        assert_eq!(engine.head(), 0);
        assert_eq!(engine.history().count(), 1);
    }

    #[test]
    fn instruction_capacity_and_faults_keep_last_completed_step() {
        let mut engine = Engine::new();
        engine.load(Program::Counter);
        engine.step(MAX_STEPS).unwrap();
        assert_eq!(engine.step(1), Err(EngineError::StepLimit));
        assert_eq!(engine.head(), MAX_STEPS);
        assert!(engine.verify().is_ok());
        engine.load(Program::Fault);
        assert_eq!(
            engine.step(3),
            Err(EngineError::Vm(VmError::InvalidAddress(16)))
        );
        assert_eq!(engine.state().unwrap().tick, 2);
        assert_eq!(engine.state().unwrap().stack(), &[42]);
        assert!(matches!(
            engine.history().last(),
            Some(Record {
                tick: 2,
                event: Event::ExecutionError { pc: 2, .. },
            })
        ));
    }

    #[test]
    fn audit_wrap_does_not_evict_replay_inputs() {
        let mut engine = Engine::new();
        engine.load(Program::Events);
        engine.checkpoint("start").unwrap();
        for value in 1..=MAX_INPUTS as u64 {
            engine.record_input(value).unwrap();
            engine.step(4).unwrap();
        }
        assert_eq!(engine.record_input(1), Err(EngineError::InputsFull));
        assert_eq!(engine.history().count(), MAX_RECORDS);
        assert!(matches!(
            engine.history().last().unwrap().event,
            Event::Step { from: 1020 }
        ));
        let expected = *engine.state().unwrap();
        engine.rewind("start").unwrap();
        engine.replay_to(engine.head()).unwrap();
        assert_eq!(engine.state(), Ok(&expected));
        assert_eq!(expected.memory[0], (1..=MAX_INPUTS as u64).sum::<u64>());
    }
}
