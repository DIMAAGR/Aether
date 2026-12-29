//! Reader of lzip: LZMA with a fixed set of properties, a six byte header and
//! a trailer with CRC-32 and sizes. Decodes as it is read, from input nobody
//! trusts, and holds no more than the dictionary the header asks for.
//!
//! Follows the format of the lzip manual: version 1, one or more members, each
//! closed by its End Of Stream marker. Data after the last member is refused.

use crate::shared::algorithms::checksum::Crc32;
use std::io::{self, ErrorKind, Read};

/// What a file may cost. The header and the trailer are claims of the file.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    /// Largest dictionary, which is the memory of the reader.
    pub(crate) dictionary: u32,
    /// Bytes that all members together may produce.
    pub(crate) output: u64,
    /// Bytes produced per byte read, counted once past [`RATIO_FLOOR`].
    pub(crate) ratio: u64,
}

/// Small files of zeros compress far better than any real one does.
const RATIO_FLOOR: u64 = 64 << 20;

const MAGIC: &[u8; 4] = b"LZIP";
const HEADER: usize = 6;
const TRAILER: usize = 20;
const MIN_DICTIONARY: u32 = 1 << 12;
const MAX_DICTIONARY: u32 = 1 << 29;

const INPUT: usize = 64 * 1024;
/// First size of the window, unless the dictionary is smaller.
const WINDOW: usize = 64 * 1024;
const STATES: usize = 12;
const POSITIONS: usize = 4;
const MIN_MATCH: usize = 2;
const LITERAL_CODERS: usize = 8;
const LITERAL_SIZE: usize = 0x300;
const HALF: u16 = 1 << 10;

fn corrupt(message: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, format!("lzip: {message}"))
}

fn truncated() -> io::Error {
    io::Error::new(ErrorKind::UnexpectedEof, "lzip: arquivo truncado")
}

fn over(message: String) -> io::Error {
    io::Error::new(ErrorKind::FileTooLarge, format!("lzip: {message}"))
}

/// Buffered input. Past its end it gives zeros and remembers why, so that the
/// range decoder needs one check per symbol and not one per bit.
struct Input<R> {
    source: R,
    buffer: Box<[u8]>,
    at: usize,
    filled: usize,
    consumed: u64,
    failure: Option<io::Error>,
}

impl<R: Read> Input<R> {
    fn new(source: R) -> Self {
        Self {
            source,
            buffer: vec![0; INPUT].into_boxed_slice(),
            at: 0,
            filled: 0,
            consumed: 0,
            failure: None,
        }
    }

    /// Whether another byte exists.
    fn fill(&mut self) -> io::Result<bool> {
        while self.at == self.filled {
            match self.source.read(&mut self.buffer) {
                Ok(0) => return Ok(false),
                Ok(n) => (self.at, self.filled) = (0, n),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(true)
    }

    #[inline(always)]
    fn byte(&mut self) -> u8 {
        if self.at == self.filled {
            return self.slow_byte();
        }
        let byte = self.buffer[self.at];
        self.at += 1;
        self.consumed += 1;
        byte
    }

    #[cold]
    fn slow_byte(&mut self) -> u8 {
        if self.failure.is_some() {
            return 0;
        }
        match self.fill() {
            Ok(true) => self.byte(),
            Ok(false) => {
                self.failure = Some(truncated());
                0
            }
            Err(e) => {
                self.failure = Some(e);
                0
            }
        }
    }

    fn check(&mut self) -> io::Result<()> {
        self.failure.take().map_or(Ok(()), Err)
    }

    fn array<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let bytes = std::array::from_fn(|_| self.byte());
        self.check()?;
        Ok(bytes)
    }
}

struct RangeDecoder {
    range: u32,
    code: u32,
}

impl RangeDecoder {
    fn new<R: Read>(input: &mut Input<R>) -> io::Result<Self> {
        let [zero, code @ ..] = input.array::<5>()?;
        if zero != 0 {
            return Err(corrupt("início do fluxo LZMA inválido"));
        }
        Ok(Self {
            range: u32::MAX,
            code: u32::from_be_bytes(code),
        })
    }

    #[inline(always)]
    fn normalize<R: Read>(&mut self, input: &mut Input<R>) {
        if self.range < 1 << 24 {
            self.range <<= 8;
            self.code = (self.code << 8) | u32::from(input.byte());
        }
    }

    #[inline(always)]
    fn bit<R: Read>(&mut self, input: &mut Input<R>, model: &mut u16) -> u32 {
        self.normalize(input);
        // A model stays within 31..=2017, so the bound is below the range.
        let bound = (self.range >> 11) * u32::from(*model);
        if self.code < bound {
            self.range = bound;
            *model += (2048 - *model) >> 5;
            0
        } else {
            self.range -= bound;
            self.code -= bound;
            *model -= *model >> 5;
            1
        }
    }

    fn direct<R: Read>(&mut self, input: &mut Input<R>, bits: u32) -> u32 {
        let mut value = 0;
        for _ in 0..bits {
            self.normalize(input);
            self.range >>= 1;
            let bit = u32::from(self.code >= self.range);
            if bit == 1 {
                self.code -= self.range;
            }
            value = (value << 1) | bit;
        }
        value
    }

    /// A symbol of `N.ilog2()` bits, most significant first.
    #[inline(always)]
    fn tree<R: Read, const N: usize>(
        &mut self,
        input: &mut Input<R>,
        models: &mut [u16; N],
    ) -> usize {
        let mut symbol = 1;
        while symbol < N {
            symbol = (symbol << 1) | self.bit(input, &mut models[symbol]) as usize;
        }
        symbol - N
    }

    /// A symbol of `bits` bits, least significant first.
    fn reverse<R: Read>(&mut self, input: &mut Input<R>, models: &mut [u16], bits: u32) -> u32 {
        let (mut index, mut value) = (1, 0);
        for i in 0..bits {
            let bit = self.bit(input, &mut models[index]);
            index = (index << 1) | bit as usize;
            value |= bit << i;
        }
        value
    }
}

struct LengthModel {
    choice: [u16; 2],
    low: [[u16; 8]; POSITIONS],
    middle: [[u16; 8]; POSITIONS],
    high: [u16; 256],
}

impl LengthModel {
    const NEW: Self = Self {
        choice: [HALF; 2],
        low: [[HALF; 8]; POSITIONS],
        middle: [[HALF; 8]; POSITIONS],
        high: [HALF; 256],
    };

    fn decode<R: Read>(
        &mut self,
        coder: &mut RangeDecoder,
        input: &mut Input<R>,
        position: usize,
    ) -> usize {
        MIN_MATCH
            + if coder.bit(input, &mut self.choice[0]) == 0 {
                coder.tree(input, &mut self.low[position])
            } else if coder.bit(input, &mut self.choice[1]) == 0 {
                8 + coder.tree(input, &mut self.middle[position])
            } else {
                16 + coder.tree(input, &mut self.high)
            }
    }
}

struct Models {
    literal: [[u16; LITERAL_SIZE]; LITERAL_CODERS],
    is_match: [[u16; POSITIONS]; STATES],
    is_repeat: [u16; STATES],
    is_repeat_other: [u16; STATES],
    is_repeat_2_or_3: [u16; STATES],
    is_repeat_3: [u16; STATES],
    is_long_repeat: [[u16; POSITIONS]; STATES],
    slot: [[u16; 64]; 4],
    /// Reverse trees of slots 4 to 13, each at `base - slot`.
    distance: [u16; 115],
    align: [u16; 16],
    matches: LengthModel,
    repeats: LengthModel,
}

impl Models {
    const NEW: Self = Self {
        literal: [[HALF; LITERAL_SIZE]; LITERAL_CODERS],
        is_match: [[HALF; POSITIONS]; STATES],
        is_repeat: [HALF; STATES],
        is_repeat_other: [HALF; STATES],
        is_repeat_2_or_3: [HALF; STATES],
        is_repeat_3: [HALF; STATES],
        is_long_repeat: [[HALF; POSITIONS]; STATES],
        slot: [[HALF; 64]; 4],
        distance: [HALF; 115],
        align: [HALF; 16],
        matches: LengthModel::NEW,
        repeats: LengthModel::NEW,
    };
}

/// The state of one member.
struct Member {
    coder: RangeDecoder,
    models: Box<Models>,
    state: usize,
    repeats: [u32; 4],
    dictionary: u32,
    /// Bytes the member has produced.
    produced: u64,
    crc: Crc32,
    /// Where its header began in the input.
    start: u64,
}

enum Symbol {
    Literal(u8),
    /// Copy this many bytes from `repeats[0]` back.
    Copy(usize),
    End,
}

impl Member {
    /// Uses `previous`, the last byte, and `matched`, the byte that the last
    /// distance points to.
    #[inline(always)]
    fn symbol<R: Read>(
        &mut self,
        input: &mut Input<R>,
        previous: u8,
        matched: impl FnOnce(u32) -> u8,
    ) -> Symbol {
        let Self {
            coder,
            models,
            state,
            repeats,
            ..
        } = self;
        let position = self.produced as usize % POSITIONS;
        if coder.bit(input, &mut models.is_match[*state][position]) == 0 {
            let literal = &mut models.literal[usize::from(previous >> 5)];
            let mut symbol = 1usize;
            if *state >= 7 {
                let mut matched = usize::from(matched(repeats[0]));
                while symbol < 0x100 {
                    matched <<= 1;
                    let expected = matched & 0x100;
                    let bit = coder.bit(input, &mut literal[0x100 + expected + symbol]) as usize;
                    symbol = (symbol << 1) | bit;
                    if expected != bit << 8 {
                        break;
                    }
                }
            }
            while symbol < 0x100 {
                symbol = (symbol << 1) | coder.bit(input, &mut literal[symbol]) as usize;
            }
            *state = match *state {
                0..=3 => 0,
                4..=9 => *state - 3,
                _ => *state - 6,
            };
            return Symbol::Literal(symbol as u8);
        }
        let after_literal = *state < 7;
        if coder.bit(input, &mut models.is_repeat[*state]) != 0 {
            if coder.bit(input, &mut models.is_repeat_other[*state]) == 0 {
                if coder.bit(input, &mut models.is_long_repeat[*state][position]) == 0 {
                    *state = if after_literal { 9 } else { 11 };
                    return Symbol::Copy(1);
                }
            } else {
                let chosen = if coder.bit(input, &mut models.is_repeat_2_or_3[*state]) == 0 {
                    1
                } else {
                    2 + coder.bit(input, &mut models.is_repeat_3[*state]) as usize
                };
                repeats[..=chosen].rotate_right(1);
            }
            let length = models.repeats.decode(coder, input, position);
            *state = if after_literal { 8 } else { 11 };
            return Symbol::Copy(length);
        }
        let length = models.matches.decode(coder, input, position);
        let slot = coder.tree(input, &mut models.slot[(length - MIN_MATCH).min(3)]) as u32;
        let distance = if slot < 4 {
            slot
        } else {
            let bits = (slot >> 1) - 1;
            let base = (2 | (slot & 1)) << bits;
            if slot < 14 {
                let models = &mut models.distance[(base - slot) as usize..];
                base + coder.reverse(input, models, bits)
            } else {
                // The sum reaches at most `u32::MAX`, the marker.
                base + (coder.direct(input, bits - 4) << 4)
                    + coder.reverse(input, &mut models.align, 4)
            }
        };
        if distance == u32::MAX {
            return if length == MIN_MATCH {
                Symbol::End
            } else {
                // A sync flush marker: legal LZMA, not part of the format.
                Symbol::Copy(0)
            };
        }
        repeats.rotate_right(1);
        repeats[0] = distance;
        *state = if after_literal { 7 } else { 10 };
        Symbol::Copy(length)
    }
}

/// The content of a lzip file. After an error, every read fails.
pub(crate) struct LzipReader<R> {
    input: Input<R>,
    limits: Limits,
    member: Option<Member>,
    /// Between validated members of one component, reuse the allocation only.
    /// Each LZMA stream starts with independent probabilities.
    spare_models: Option<Box<Models>>,
    /// Last bytes produced. Grows with the content up to the dictionary, and
    /// only then starts over.
    window: Vec<u8>,
    at: usize,
    copy: usize,
    output: u64,
    failed: bool,
}

impl<R: Read> LzipReader<R> {
    pub(crate) fn new(source: R, limits: Limits) -> Self {
        Self {
            input: Input::new(source),
            limits,
            member: None,
            spare_models: None,
            window: Vec::new(),
            at: 0,
            copy: 0,
            output: 0,
            failed: false,
        }
    }

    /// Reads the next header. False at a clean end of the input.
    fn open_member(&mut self) -> io::Result<bool> {
        let start = self.input.consumed;
        if start > 0 && !self.input.fill()? {
            return Ok(false);
        }
        let header = self.input.array::<HEADER>()?;
        let [magic @ .., version, size] = &header;
        if magic != MAGIC {
            return Err(corrupt(if start == 0 {
                "cabeçalho ausente"
            } else {
                "dados depois do último membro"
            }));
        }
        if *version != 1 {
            return Err(io::Error::new(
                ErrorKind::Unsupported,
                format!("lzip: versão {version}"),
            ));
        }
        let base = 1u32
            .checked_shl(u32::from(size & 0x1f))
            .filter(|base| (MIN_DICTIONARY..=MAX_DICTIONARY).contains(base))
            .ok_or_else(|| corrupt("dicionário inválido"))?;
        let dictionary = base - base / 16 * u32::from(size >> 5);
        if dictionary < MIN_DICTIONARY {
            return Err(corrupt("dicionário inválido"));
        }
        if dictionary > self.limits.dictionary {
            return Err(over(format!(
                "dicionário de {dictionary} bytes; máximo {}",
                self.limits.dictionary
            )));
        }
        self.at = 0;
        self.member = Some(Member {
            coder: RangeDecoder::new(&mut self.input)?,
            models: match self.spare_models.take() {
                Some(mut models) => {
                    *models = Models::NEW;
                    models
                }
                None => Box::new(Models::NEW),
            },
            state: 0,
            repeats: [0; 4],
            dictionary,
            produced: 0,
            crc: Crc32::new(),
            start,
        });
        Ok(true)
    }

    fn close_member(&mut self) -> io::Result<()> {
        let Some(mut member) = self.member.take() else {
            return Ok(());
        };
        member.coder.normalize(&mut self.input);
        self.input.check()?;
        if member.coder.code != 0 {
            return Err(corrupt("fim do fluxo LZMA inválido"));
        }
        let trailer = self.input.array::<TRAILER>()?;
        let long = |at: usize| u64::from_le_bytes(std::array::from_fn(|i| trailer[at + i]));
        let crc = u32::from_le_bytes(std::array::from_fn(|i| trailer[i]));
        if crc != member.crc.finish() {
            return Err(corrupt("CRC-32 não confere"));
        }
        if long(4) != member.produced || long(12) != self.input.consumed - member.start {
            return Err(corrupt("tamanho declarado não confere"));
        }
        // The tar reader may stop here. Don't probe the outer ZIP stream
        // or keep the box for a member whose bytes aren't buffered yet.
        if self.input.at < self.input.filled {
            self.spare_models = Some(member.models);
        }
        Ok(())
    }

    /// Produces at least one byte into the window, or closes the member.
    /// Stops before `room` bytes. Returns where the new bytes begin and how
    /// many they are.
    fn produce(&mut self, room: usize) -> io::Result<(usize, usize)> {
        let Some(member) = self.member.as_mut() else {
            return Ok((self.at, 0));
        };
        if self.at == self.window.len() {
            let size = self.window.len();
            if size < member.dictionary as usize {
                // Not a turn yet: everything the member produced is still here.
                let larger = (2 * size).max(WINDOW).min(member.dictionary as usize);
                self.window.reserve_exact(larger - size);
                self.window.resize(larger, 0);
            } else {
                self.at = 0;
            }
        }
        let begin = self.at;
        // Contiguous, so that the caller copies and sums one slice.
        let end = begin + room.min(self.window.len() - begin);
        let size = self.window.len();
        let back = |at: usize, distance: usize| {
            if at > distance {
                at - distance - 1
            } else {
                at + size - distance - 1
            }
        };
        let mut ended = false;
        while self.at < end {
            if self.copy == 0 {
                let window = &self.window;
                let previous = if member.produced == 0 {
                    0
                } else {
                    window[back(self.at, 0)]
                };
                let at = self.at;
                let symbol = member.symbol(&mut self.input, previous, |distance| {
                    window[back(at, distance as usize)]
                });
                if self.input.failure.is_some() {
                    break;
                }
                match symbol {
                    Symbol::Literal(byte) => {
                        self.window[self.at] = byte;
                        self.at += 1;
                        member.produced += 1;
                        continue;
                    }
                    Symbol::End => {
                        ended = true;
                        break;
                    }
                    Symbol::Copy(0) => return Err(corrupt("marcador fora do formato")),
                    Symbol::Copy(length) => {
                        let distance = member.repeats[0];
                        if u64::from(distance) >= member.produced || distance >= member.dictionary {
                            return Err(corrupt("distância fora do dicionário"));
                        }
                        self.copy = length;
                    }
                }
            }
            let distance = member.repeats[0] as usize;
            let count = self.copy.min(end - self.at);
            let from = back(self.at, distance);
            if distance + 1 >= count && from + count <= size {
                self.window.copy_within(from..from + count, self.at);
            } else {
                for i in 0..count {
                    self.window[self.at + i] = self.window[back(self.at + i, distance)];
                }
            }
            self.at += count;
            self.copy -= count;
            member.produced += count as u64;
        }
        let made = self.at - begin;
        member.crc.update(&self.window[begin..self.at]);
        self.input.check()?;
        if ended {
            self.close_member()?;
        }
        Ok((begin, made))
    }

    fn advance(&mut self, out: &mut [u8]) -> io::Result<usize> {
        loop {
            if self.member.is_none() && !self.open_member()? {
                return Ok(0);
            }
            // One byte past the limit tells a full file from a longer one.
            let left = (self.limits.output - self.output).saturating_add(1);
            let room = out.len().min(usize::try_from(left).unwrap_or(usize::MAX));
            let (begin, made) = self.produce(room)?;
            if made == 0 {
                continue;
            }
            self.output += made as u64;
            if self.output > self.limits.output {
                return Err(over(format!("mais de {} bytes", self.limits.output)));
            }
            if self.output > RATIO_FLOOR
                && self.output / self.limits.ratio.max(1) > self.input.consumed
            {
                return Err(over(format!(
                    "expansão acima de {} vezes",
                    self.limits.ratio
                )));
            }
            out[..made].copy_from_slice(&self.window[begin..begin + made]);
            return Ok(made);
        }
    }
}

impl<R: Read> Read for LzipReader<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.failed {
            return Err(corrupt("leitura interrompida por erro anterior"));
        }
        if out.is_empty() {
            return Ok(0);
        }
        let result = self.advance(out);
        self.failed = result.is_err();
        if self.failed {
            // The next header or the global output budget can still fail.
            self.spare_models = None;
        }
        result
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const LIMITS: Limits = Limits {
        dictionary: 1 << 23,
        output: 1 << 30,
        ratio: 100,
    };

    /// Enough of an encoder for fixtures: literals, then one run of the last
    /// byte.
    struct Encoder {
        out: Vec<u8>,
        low: u64,
        range: u32,
        cache: u8,
        pending: u64,
        models: Box<Models>,
    }

    impl Encoder {
        fn shift(&mut self) {
            if self.low < 0xff00_0000 || self.low > 0xffff_ffff {
                let carry = (self.low >> 32) as u8;
                self.out.push(self.cache.wrapping_add(carry));
                for _ in 0..self.pending {
                    self.out.push(0xff_u8.wrapping_add(carry));
                }
                self.pending = 0;
                self.cache = (self.low >> 24) as u8;
            } else {
                self.pending += 1;
            }
            self.low = (self.low & 0x00ff_ffff) << 8;
        }

        fn bit(&mut self, model: impl FnOnce(&mut Models) -> &mut u16, bit: usize) {
            let model = model(&mut self.models);
            let bound = (self.range >> 11) * u32::from(*model);
            if bit == 0 {
                self.range = bound;
                *model += (2048 - *model) >> 5;
            } else {
                self.low += u64::from(bound);
                self.range -= bound;
                *model -= *model >> 5;
            }
            while self.range < 1 << 24 {
                self.range <<= 8;
                self.shift();
            }
        }

        fn tree(&mut self, model: impl Fn(&mut Models) -> &mut [u16], bits: u32, value: usize) {
            let mut index = 1;
            for i in (0..bits).rev() {
                let bit = value >> i & 1;
                self.bit(|m| &mut model(m)[index], bit);
                index = index << 1 | bit;
            }
        }

        fn length(
            &mut self,
            model: impl Fn(&mut Models) -> &mut LengthModel + Copy,
            at: usize,
            length: usize,
        ) {
            let value = length - MIN_MATCH;
            self.bit(|m| &mut model(m).choice[0], usize::from(value >= 8));
            if value < 8 {
                return self.tree(|m| &mut model(m).low[at], 3, value);
            }
            self.bit(|m| &mut model(m).choice[1], usize::from(value >= 16));
            if value < 16 {
                self.tree(|m| &mut model(m).middle[at], 3, value - 8);
            } else {
                self.tree(|m| &mut model(m).high, 8, value - 16);
            }
        }
    }

    /// One member: `literals`, then their last byte `run` more times.
    pub(crate) fn compress_run(literals: &[u8], mut run: usize) -> Vec<u8> {
        let mut literals = literals.to_vec();
        if run % 273 == 1 {
            run -= 1;
            literals.push(*literals.last().unwrap());
        }
        let mut e = Encoder {
            out: Vec::new(),
            low: 0,
            range: u32::MAX,
            cache: 0,
            pending: 0,
            models: Box::new(Models::NEW),
        };
        let mut crc = Crc32::new();
        crc.update(&literals);
        let (mut produced, mut previous) = (0usize, 0u8);
        for &byte in &literals {
            e.bit(|m| &mut m.is_match[0][produced % 4], 0);
            e.tree(
                |m| &mut m.literal[usize::from(previous >> 5)],
                8,
                byte.into(),
            );
            (produced, previous) = (produced + 1, byte);
        }
        let mut state = 0;
        while run > 0 {
            let at = produced % 4;
            let length = run.min(273);
            e.bit(|m| &mut m.is_match[state][at], 1);
            if state == 0 {
                e.bit(|m| &mut m.is_repeat[state], 0);
                e.length(|m| &mut m.matches, at, length);
                e.tree(|m| &mut m.slot[(length - 2).min(3)], 6, 0);
                state = 7;
            } else {
                e.bit(|m| &mut m.is_repeat[state], 1);
                e.bit(|m| &mut m.is_repeat_other[state], 0);
                e.bit(|m| &mut m.is_long_repeat[state][at], 1);
                e.length(|m| &mut m.repeats, at, length);
                state = 11;
            }
            crc.update(&[previous; 273][..length]);
            produced += length;
            run -= length;
        }
        let at = produced % 4;
        e.bit(|m| &mut m.is_match[state][at], 1);
        e.bit(|m| &mut m.is_repeat[state], 0);
        e.length(|m| &mut m.matches, at, 2);
        e.tree(|m| &mut m.slot[0], 6, 63);
        for _ in 0..26 {
            e.range >>= 1;
            e.low += u64::from(e.range);
            while e.range < 1 << 24 {
                e.range <<= 8;
                e.shift();
            }
        }
        let mut index = 1;
        for _ in 0..4 {
            e.bit(|m| &mut m.align[index], 1);
            index = index << 1 | 1;
        }
        for _ in 0..5 {
            e.shift();
        }
        member(&e.out, 0x17, crc.finish(), produced as u64)
    }

    pub(crate) fn compress(bytes: &[u8]) -> Vec<u8> {
        let Some(last) = bytes.last() else {
            return compress_run(&[], 0);
        };
        let run = bytes.iter().rev().take_while(|&b| b == last).count() - 1;
        compress_run(&bytes[..bytes.len() - run], run)
    }

    fn member(stream: &[u8], dictionary: u8, crc: u32, size: u64) -> Vec<u8> {
        let mut out = b"LZIP\x01".to_vec();
        out.push(dictionary);
        out.extend_from_slice(stream);
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(out.len() as u64 + 8).to_le_bytes());
        out
    }

    fn open(bytes: &[u8], limits: Limits, piece: usize) -> io::Result<Vec<u8>> {
        let mut reader = LzipReader::new(bytes, limits);
        let (mut out, mut buffer) = (Vec::new(), vec![0; piece]);
        loop {
            match reader.read(&mut buffer)? {
                0 => return Ok(out),
                n => out.extend_from_slice(&buffer[..n]),
            }
        }
    }

    /// The text of `REFERENCE`: every kind of match, and distances from one
    /// byte to more than 64 KiB.
    fn reference() -> Vec<u8> {
        let mut out = Vec::new();
        let mut seed = 1u32;
        for i in 0..6000u32 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let word = (seed >> 16) % 7;
            out.extend_from_slice(format!("{}:{};", i % 50, word).as_bytes());
            if word == 0 {
                out.extend_from_slice(&[b'a' + (i % 3) as u8; 40]);
            }
        }
        out.extend_from_slice(&[0; 5000]);
        let start = out[..3000].to_vec();
        out.extend_from_slice(&start);
        out
    }

    /// Made by liblzma, an encoder that is not ours: `reference()` as raw LZMA1
    /// with lc=3, lp=0, pb=2 and a dictionary of 1 MiB.
    const REFERENCE: &[u8] = include_bytes!("lzip_reference.lzma1");

    #[test]
    fn a_stream_of_another_encoder_is_read_whole_in_any_piece() {
        let expected = reference();
        let mut crc = Crc32::new();
        crc.update(&expected);
        let file = member(REFERENCE, 20, crc.finish(), expected.len() as u64);
        for piece in [1, 7, 4096, 1 << 20] {
            assert!(open(&file, LIMITS, piece).unwrap() == expected, "{piece}");
        }
        let twice = [&file[..], &compress(b"tail"), &compress(b"")].concat();
        assert!(open(&twice, LIMITS, 999).unwrap() == [&expected[..], b"tail"].concat());
    }

    #[test]
    fn a_small_dictionary_wraps() {
        let expected = [&b"abc"[..], &[b'c'; 20_000]].concat();
        let mut file = compress(&expected);
        file[5] = 12;
        for piece in [100, 1 << 16] {
            assert!(open(&file, LIMITS, piece).unwrap() == expected);
        }
    }

    #[test]
    fn every_cut_and_every_changed_byte_fails() {
        let content = b"some content that is not the same all over";
        let file = compress(content);
        for len in 0..file.len() {
            let error = open(&file[..len], LIMITS, 64).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::UnexpectedEof, "{len}");
        }
        for at in 0..file.len() {
            for flip in [1, 0x80, 0xff] {
                let mut bad = file.clone();
                bad[at] ^= flip;
                match open(&bad, LIMITS, 64) {
                    Err(_) => {}
                    // Only the size of the dictionary may vary unnoticed.
                    Ok(out) => assert!(at == 5 && out == content, "{at}"),
                }
            }
        }
        for tail in [&b"\0"[..], b"LZIP", b"anything else"] {
            assert!(open(&[&file[..], tail].concat(), LIMITS, 64).is_err());
        }
    }

    #[test]
    fn noise_never_panics() {
        let mut seed = 7u32;
        for _ in 0..3000 {
            let mut file = b"LZIP\x01\x0c\0".to_vec();
            for _ in 0..200 {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                file.push((seed >> 16) as u8);
            }
            assert!(open(&file, LIMITS, 512).is_err());
        }
    }

    #[test]
    fn what_a_file_may_cost_is_bounded() {
        let kind = |file: &[u8], limits| open(file, limits, 1 << 16).unwrap_err().kind();
        let file = compress(&[9; 5000]);
        let output = |output| Limits { output, ..LIMITS };
        assert_eq!(open(&file, output(5000), 99).unwrap().len(), 5000);
        assert_eq!(kind(&file, output(4999)), ErrorKind::FileTooLarge);
        let dictionary = Limits {
            dictionary: 1 << 22,
            ..LIMITS
        };
        assert_eq!(kind(&file, dictionary), ErrorKind::FileTooLarge);
        let bomb = compress_run(&[0], RATIO_FLOOR as usize + (1 << 20));
        assert!(bomb.len() < 100_000);
        assert_eq!(kind(&bomb, LIMITS), ErrorKind::FileTooLarge);
        for size in [11, 30, 0xec] {
            let mut file = file.clone();
            file[5] = size;
            assert_eq!(kind(&file, LIMITS), ErrorKind::InvalidData, "{size}");
        }
    }
}
