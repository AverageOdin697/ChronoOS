use crate::serial;
use chrono_runtime::{Engine, EngineError, PROGRAMS, Program, Word};
use core::fmt;

const LINE_BYTES: usize = 96;

macro_rules! line {
    ($($arg:tt)*) => { serial::print(format_args!("{}\n", format_args!($($arg)*))) };
}

pub fn run(engine: &mut Engine) -> ! {
    let mut buffer = [0; LINE_BYTES];
    let mut length = 0;
    let mut overflow = false;
    let mut after_cr = false;
    line!("Type help for commands.");
    prompt();
    loop {
        let Some(byte) = serial::read_byte() else {
            core::hint::spin_loop();
            continue;
        };
        let skip_lf = after_cr && byte == b'\n';
        after_cr = byte == b'\r';
        if skip_lf {
            continue;
        }
        match byte {
            b'\r' | b'\n' => {
                serial::print(format_args!("\n"));
                if overflow {
                    line!("error: command exceeds {LINE_BYTES} bytes");
                } else if let Ok(command) = core::str::from_utf8(&buffer[..length]) {
                    if let Err(error) = dispatch(engine, command) {
                        line!("error: {error}");
                    }
                }
                length = 0;
                overflow = false;
                prompt();
            }
            8 | 127 if length > 0 && !overflow => {
                length -= 1;
                serial::print(format_args!("\x08 \x08"));
            }
            b' '..=b'~' if !overflow => {
                if let Some(slot) = buffer.get_mut(length) {
                    *slot = byte;
                    length += 1;
                    serial::write_byte(byte);
                } else {
                    overflow = true;
                }
            }
            _ => {}
        }
    }
}

fn prompt() {
    serial::print(format_args!("chrono> "));
}

#[derive(Debug)]
enum Error {
    Usage(&'static str),
    UnknownCommand,
    UnknownProgram,
    Engine(EngineError),
    Execution {
        tick: u32,
        pc: u16,
        error: EngineError,
    },
}

impl From<EngineError> for Error {
    fn from(error: EngineError) -> Self {
        Self::Engine(error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(command) => write!(out, "usage: {command}"),
            Self::UnknownCommand => out.write_str("unknown command (see help)"),
            Self::UnknownProgram => out.write_str("unknown program (see programs)"),
            Self::Engine(error) => fmt::Display::fmt(error, out),
            Self::Execution { tick, pc, error } => write!(out, "{error} (tick={tick} pc={pc})"),
        }
    }
}

fn argument<T: core::str::FromStr>(operand: Option<&str>, usage: &'static str) -> Result<T, Error> {
    operand
        .and_then(|value| value.parse().ok())
        .ok_or(Error::Usage(usage))
}

fn dispatch(engine: &mut Engine, command: &str) -> Result<(), Error> {
    let mut tokens = command.split_ascii_whitespace();
    let Some(verb) = tokens.next() else {
        return Ok(());
    };
    let operand = tokens.next();
    if tokens.next().is_some() {
        return Err(Error::Usage(
            "one command with at most one argument (see help)",
        ));
    }
    match (verb, operand) {
        ("help", None) => {
            line!("help | programs | load PROGRAM | state");
            line!("step COUNT | input VALUE | checkpoint NAME | rewind NAME");
            line!("replay COUNT | replay-to TICK | history | verify");
        }
        ("programs", None) => {
            for program in PROGRAMS {
                line!("{}", program.name());
            }
        }
        ("load", name) => {
            let name = name.ok_or(Error::Usage("load PROGRAM"))?;
            let program = if name == "demo" {
                Some(Program::Counter)
            } else {
                Program::named(name)
            };
            let program = program.ok_or(Error::UnknownProgram)?;
            engine.load(program);
            line!("loaded {}", program.name());
        }
        ("state", None) => {
            let state = engine.state()?;
            line!(
                "state program={} tick={} head={} pc={} cursor={} halted={} hash={:016x}",
                state.program.name(),
                state.tick,
                engine.head(),
                state.pc,
                state.input_cursor,
                state.halted,
                state.hash()
            );
            line!("registers={:?}", state.registers);
            line!("stack={:?}", state.stack());
            line!("memory={:?}", state.memory);
        }
        ("step", count) => {
            let count = argument(count, "step COUNT")?;
            if let Err(error) = engine.step(count) {
                let state = engine.state()?;
                return Err(Error::Execution {
                    tick: state.tick,
                    pc: state.pc,
                    error,
                });
            }
            print_state_hash(engine, "stepped")?;
        }
        ("input", value) => {
            let value: Word = argument(value, "input VALUE")?;
            engine.record_input(value)?;
            line!("recorded input value={value} tick={}", engine.state()?.tick);
        }
        ("checkpoint", name) => {
            let name = name.ok_or(Error::Usage("checkpoint NAME"))?;
            engine.checkpoint(name)?;
            line!(
                "checkpoint {name} tick={} hash={:016x}",
                engine.state()?.tick,
                engine.verify()?
            );
        }
        ("rewind", name) => {
            let name = name.ok_or(Error::Usage("rewind NAME"))?;
            engine.rewind(name)?;
            print_state_hash(engine, "rewound")?;
        }
        ("replay", count) => {
            engine.replay(argument(count, "replay COUNT")?)?;
            print_state_hash(engine, "replayed")?;
        }
        ("replay-to", target) => {
            engine.replay_to(argument(target, "replay-to TICK")?)?;
            print_state_hash(engine, "replayed")?;
        }
        ("history", None) => {
            line!("audit history (oldest retained first)");
            for record in engine.history() {
                line!("{record}");
            }
        }
        ("verify", None) => print_state_hash(engine, "verified")?,
        ("help" | "programs" | "state" | "history" | "verify", Some(_)) => {
            return Err(Error::Usage("this command takes no arguments"));
        }
        _ => return Err(Error::UnknownCommand),
    }
    Ok(())
}

fn print_state_hash(engine: &Engine, label: &str) -> Result<(), EngineError> {
    line!(
        "{label} tick={} hash={:016x}",
        engine.state()?.tick,
        engine.verify()?
    );
    Ok(())
}
