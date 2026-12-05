use core::fmt;

pub type Word = u64;
const REGISTERS: usize = 4;
const STACK_WORDS: usize = 16;
const MEMORY_WORDS: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Program {
    Counter = 1,
    Fibonacci = 2,
    Events = 3,
    Fault = 4,
}

pub const PROGRAMS: [Program; 4] = [
    Program::Counter,
    Program::Fibonacci,
    Program::Events,
    Program::Fault,
];

impl Program {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Counter => "counter",
            Self::Fibonacci => "fibonacci",
            Self::Events => "events",
            Self::Fault => "fault",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        PROGRAMS.into_iter().find(|program| program.name() == name)
    }

    fn code(self) -> &'static [Instruction] {
        use Instruction::*;
        match self {
            Self::Counter => &[Set(1, 1), Add(0, 1), Store(0, 0), Jump(1)],
            // r0/r1 hold successive Fibonacci numbers. The stack preserves the
            // old r1 while r1 becomes r0+r1 and r0 advances to that old value.
            Self::Fibonacci => &[
                Set(1, 1),
                Store(0, 0),
                Push(1),
                Add(1, 0),
                Pop(0),
                Store(0, 0),
                Jump(2),
            ],
            Self::Events => &[Read(0), Add(1, 0), Store(0, 1), Jump(0)],
            Self::Fault => &[Set(0, 42), Push(0), Store(16, 0), Halt],
        }
    }
}

#[derive(Clone, Copy)]
enum Instruction {
    Set(usize, Word),
    Add(usize, usize),
    Store(usize, usize),
    Push(usize),
    Pop(usize),
    Read(usize),
    Jump(u16),
    Halt,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VmError {
    Halted,
    InputRequired,
    UnexpectedInput,
    InvalidPc(u16),
    InvalidRegister(usize),
    InvalidAddress(usize),
    StackOverflow,
    StackUnderflow,
    ClockOverflow,
    InputCursorOverflow,
}

impl fmt::Display for VmError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Halted => out.write_str("program halted"),
            Self::InputRequired => out.write_str("waiting for input"),
            Self::UnexpectedInput => out.write_str("input supplied to a non-read instruction"),
            Self::InvalidPc(pc) => write!(out, "invalid program counter {pc}"),
            Self::InvalidRegister(reg) => write!(out, "invalid register r{reg}"),
            Self::InvalidAddress(address) => write!(out, "invalid memory address {address}"),
            Self::StackOverflow => out.write_str("stack overflow"),
            Self::StackUnderflow => out.write_str("stack underflow"),
            Self::ClockOverflow => out.write_str("virtual clock overflow"),
            Self::InputCursorOverflow => out.write_str("input cursor overflow"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct State {
    pub program: Program,
    pub pc: u16,
    pub registers: [Word; REGISTERS],
    pub memory: [Word; MEMORY_WORDS],
    stack: [Word; STACK_WORDS],
    sp: u8,
    pub tick: u32,
    pub halted: bool,
    pub input_cursor: u16,
}

impl State {
    pub const fn new(program: Program) -> Self {
        Self {
            program,
            pc: 0,
            registers: [0; REGISTERS],
            memory: [0; MEMORY_WORDS],
            stack: [0; STACK_WORDS],
            sp: 0,
            tick: 0,
            halted: false,
            input_cursor: 0,
        }
    }

    pub fn stack(&self) -> &[Word] {
        &self.stack[..usize::from(self.sp)]
    }

    fn instruction(&self) -> Result<Instruction, VmError> {
        if self.halted {
            return Err(VmError::Halted);
        }
        self.program
            .code()
            .get(usize::from(self.pc))
            .copied()
            .ok_or(VmError::InvalidPc(self.pc))
    }

    pub fn expects_input(&self) -> bool {
        matches!(self.instruction(), Ok(Instruction::Read(_)))
    }

    pub(crate) fn is_valid(&self) -> bool {
        let pc = usize::from(self.pc);
        usize::from(self.sp) <= self.stack.len()
            && if self.halted {
                pc != 0 && matches!(self.program.code().get(pc - 1), Some(Instruction::Halt))
            } else {
                pc < self.program.code().len()
            }
    }

    /// FNV-1a over the canonical, versioned state encoding (see docs/TIME_TRAVEL.md).
    pub fn hash(&self) -> u64 {
        let mut hash = 0xcbf29ce484222325_u64;
        let mut bytes = |data: &[u8]| {
            for byte in data {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(0x100000001b3);
            }
        };
        bytes(&[1, self.program as u8]);
        bytes(&self.pc.to_le_bytes());
        bytes(&self.tick.to_le_bytes());
        bytes(&[u8::from(self.halted), self.sp]);
        bytes(&self.input_cursor.to_le_bytes());
        for word in self.registers.iter().chain(&self.stack).chain(&self.memory) {
            bytes(&word.to_le_bytes());
        }
        hash
    }

    /// Return the next state only on success. A fault leaves the caller's state untouched.
    pub fn advance(&self, input: Option<Word>) -> Result<Self, VmError> {
        let instruction = self.instruction()?;
        if input.is_some() && !matches!(instruction, Instruction::Read(_)) {
            return Err(VmError::UnexpectedInput);
        }
        let mut next = *self;
        next.tick = self.tick.checked_add(1).ok_or(VmError::ClockOverflow)?;
        next.pc += 1;
        match instruction {
            Instruction::Set(reg, value) => next.set_register(reg, value)?,
            Instruction::Add(dst, src) => {
                next.set_register(dst, self.register(dst)?.wrapping_add(self.register(src)?))?;
            }
            Instruction::Store(address, reg) => {
                let word = next
                    .memory
                    .get_mut(address)
                    .ok_or(VmError::InvalidAddress(address))?;
                *word = self.register(reg)?;
            }
            Instruction::Push(reg) => {
                let word = next
                    .stack
                    .get_mut(usize::from(self.sp))
                    .ok_or(VmError::StackOverflow)?;
                *word = self.register(reg)?;
                next.sp += 1;
            }
            Instruction::Pop(reg) => {
                next.sp = self.sp.checked_sub(1).ok_or(VmError::StackUnderflow)?;
                let word = &mut next.stack[usize::from(next.sp)];
                let value = *word;
                *word = 0;
                next.set_register(reg, value)?;
            }
            Instruction::Read(reg) => {
                next.set_register(reg, input.ok_or(VmError::InputRequired)?)?;
                next.input_cursor = self
                    .input_cursor
                    .checked_add(1)
                    .ok_or(VmError::InputCursorOverflow)?;
            }
            Instruction::Jump(target) => next.pc = target,
            Instruction::Halt => next.halted = true,
        }
        Ok(next)
    }

    fn register(&self, index: usize) -> Result<Word, VmError> {
        self.registers
            .get(index)
            .copied()
            .ok_or(VmError::InvalidRegister(index))
    }

    fn set_register(&mut self, index: usize, value: Word) -> Result<(), VmError> {
        *self
            .registers
            .get_mut(index)
            .ok_or(VmError::InvalidRegister(index))? = value;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_executes_and_stores() {
        let mut state = State::new(Program::named("counter").unwrap());
        for _ in 0..7 {
            state = state.advance(None).unwrap();
        }
        assert_eq!(
            (state.tick, state.pc, state.registers[0], state.memory[0]),
            (7, 1, 2, 2)
        );
        assert_eq!(Program::named("invalid"), None);
    }

    #[test]
    fn fibonacci_uses_stack_and_restores_depth_on_pop() {
        let mut state = State::new(Program::Fibonacci);
        for _ in 0..3 {
            state = state.advance(None).unwrap();
        }
        assert_eq!(state.stack(), &[1]);
        for _ in 0..23 {
            state = state.advance(None).unwrap();
        }
        assert_eq!(
            (state.registers[0], state.registers[1], state.memory[0]),
            (5, 8, 5)
        );
        assert!(state.stack().is_empty());
    }

    #[test]
    fn input_and_fault_are_explicit() {
        let input = State::new(Program::Events);
        assert_eq!(input.advance(None), Err(VmError::InputRequired));
        assert_eq!(input.advance(Some(42)).unwrap().registers[0], 42);
        let fault = State::new(Program::Fault)
            .advance(None)
            .unwrap()
            .advance(None)
            .unwrap();
        assert_eq!(fault.advance(None), Err(VmError::InvalidAddress(16)));
        assert_eq!((fault.tick, fault.pc, fault.stack()), (2, 2, &[42][..]));
    }
}
