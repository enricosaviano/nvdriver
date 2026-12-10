//! Recorded performance-state load of a Pascal board (`[O]` replay profile).
//!
//! The stock driver brings a GP10x board out of its VBIOS boot clocks through the PMU:
//! BOARDOBJGRP loads of the PERF/CLK/VOLT/PMGR/THERM units (payloads in the PMU super
//! surface), then a perf change whose memory-clock switch is run by RM through PMU
//! sequencer scripts with CPU register writes between the commands (FBPA timings,
//! GDDR5X training patterns, PLL dividers). `tools/vm/gp104/make_perf_profile.py`
//! records that exact sequence from a stock mmiotrace of the same board; this module
//! parses it, and the kernel replays it with the PMU running (`pmu_bringup`).
//!
//! Profile layout (little endian): `b"NVRSPERF"`, `u32` version 1, `u32` op count, then
//! ops, each `u32` kind followed by its fields, padded to 4 bytes:
//! - `1` surface: `u32` offset, `u32` length, bytes;
//! - `2` register write: `u32` offset, `u32` value;
//! - `3` PMU command: `u32` queue (0 HPQ, 1 LPQ), `u32` scratch bytes, `u32` length,
//!   request bytes (the RPC as it sits at element +0x14);
//! - `4` section marker: `u32` id. The ops before the first marker are the state load; a
//!   marker starts a perf step that can be applied on its own afterwards
//!   ([`SECTION_BOOST`], [`SECTION_COOL`]).
//!
//! This is a board profile, not the algorithm: the record-builder functions of the
//! original (VBIOS table → BOARDOBJ) are the follow-up that replaces it.

pub const MAGIC: [u8; 8] = *b"NVRSPERF";
pub const VERSION: u32 = 1;
/// Pack descriptor of the profile record inside its NVRSFW01 container ('PERF').
pub const PACK_DESCRIPTOR: u32 = 0x4652_4550;
pub const MAX_REQUEST: usize = 0x7f0;
/// Super-surface bytes the profile may write: everything above the command and message
/// queues, which belong to the live transport.
pub const SURFACE_FLOOR: u32 = 0x1_0650;
pub const SURFACE_LIMIT: u32 = 0x20_7a00;
/// The top GPU-Boost step stock reaches under sustained load (applied after the load).
pub const SECTION_BOOST: u32 = 1;
/// A lower boost step for the thermal governor.
pub const SECTION_COOL: u32 = 2;
/// P0 -> P8 (memory clock 405 MHz, GPC2CLK 1215 MHz), as stock drops to when nothing runs.
pub const SECTION_DOWN: u32 = 3;
/// P8 -> P0 base; a boost section follows it.
pub const SECTION_UP: u32 = 4;
/// Overclock settings ([O] stock under NVML: power limit 217 W, GPC +250 MHz, memory +1100;
/// recording `pmu-stream-oc3.json`, the first one was +100 / +500):
/// the PMGR / CLK / PERF BOARDOBJGRP sets and perf changes RM sends for them, replayed once
/// after the load. Sections 6..9 are the overclocked boost / cool / P8 / P0 steps.
pub const SECTION_TUNE: u32 = 5;
const OC_BASE: u32 = SECTION_TUNE;

/// The section to run for perf step `section` (1..=4): its overclocked variant (6..=9) when
/// `oc` is set.
pub const fn step_section(section: u32, oc: bool) -> u32 {
    if oc && section >= SECTION_BOOST && section <= SECTION_UP {
        section + OC_BASE
    } else {
        section
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Truncated,
    Magic,
    Version,
    Kind(u32),
    Bounds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op<'a> {
    Surface {
        offset: u32,
        bytes: &'a [u8],
    },
    Write {
        offset: u32,
        value: u32,
    },
    Command {
        queue: u32,
        scratch: u32,
        request: &'a [u8],
    },
    Section(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct Profile<'a> {
    body: &'a [u8],
    count: u32,
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    let b = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

const fn pad4(n: usize) -> usize {
    (n + 3) & !3
}

/// Register ranges a profile may write: clocks/PLLs, FBPA, XVE, PMU configuration,
/// thermal, FB/LTC power. Anything else in a recording is not part of the perf load.
pub fn register_allowed(offset: u32) -> bool {
    matches!(offset,
        0x0002_0000..=0x0002_0fff
        | 0x0008_8000..=0x0008_bfff
        | 0x0010_a500..=0x0010_a5ff
        | 0x0010_aa00..=0x0010_aaff
        | 0x0010_e000..=0x0010_efff
        | 0x0012_0000..=0x0012_0fff
        | 0x0013_0000..=0x0013_ffff
        | 0x0090_0000..=0x009f_ffff)
}

impl<'a> Profile<'a> {
    /// Validate every op once, so iteration cannot fail.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        if bytes.len() < 16 {
            return Err(Error::Truncated);
        }
        if bytes[..8] != MAGIC {
            return Err(Error::Magic);
        }
        if word(bytes, 8) != Some(VERSION) {
            return Err(Error::Version);
        }
        let count = word(bytes, 12).ok_or(Error::Truncated)?;
        let profile = Self {
            body: &bytes[16..],
            count,
        };
        let mut at = 0usize;
        for _ in 0..count {
            let (op, next) = profile.op_at(at)?;
            match op {
                Op::Surface { offset, bytes } => {
                    let end = (offset as usize)
                        .checked_add(bytes.len())
                        .ok_or(Error::Bounds)?;
                    if offset < SURFACE_FLOOR || end > SURFACE_LIMIT as usize {
                        return Err(Error::Bounds);
                    }
                }
                Op::Write { offset, .. } => {
                    if !register_allowed(offset) || offset & 3 != 0 {
                        return Err(Error::Bounds);
                    }
                }
                Op::Command { queue, request, .. } => {
                    if queue > 1 || request.len() < 0x10 || request.len() > MAX_REQUEST {
                        return Err(Error::Bounds);
                    }
                }
                Op::Section(_) => {}
            }
            at = next;
        }
        Ok(profile)
    }

    fn op_at(&self, at: usize) -> Result<(Op<'a>, usize), Error> {
        let body = self.body;
        let kind = word(body, at).ok_or(Error::Truncated)?;
        match kind {
            1 => {
                let offset = word(body, at + 4).ok_or(Error::Truncated)?;
                let len = word(body, at + 8).ok_or(Error::Truncated)? as usize;
                let start = at + 12;
                let bytes = body.get(start..start.checked_add(len).ok_or(Error::Bounds)?);
                let bytes = bytes.ok_or(Error::Truncated)?;
                Ok((Op::Surface { offset, bytes }, start + pad4(len)))
            }
            2 => {
                let offset = word(body, at + 4).ok_or(Error::Truncated)?;
                let value = word(body, at + 8).ok_or(Error::Truncated)?;
                Ok((Op::Write { offset, value }, at + 12))
            }
            3 => {
                let queue = word(body, at + 4).ok_or(Error::Truncated)?;
                let scratch = word(body, at + 8).ok_or(Error::Truncated)?;
                let len = word(body, at + 12).ok_or(Error::Truncated)? as usize;
                let start = at + 16;
                let request = body.get(start..start.checked_add(len).ok_or(Error::Bounds)?);
                let request = request.ok_or(Error::Truncated)?;
                Ok((
                    Op::Command {
                        queue,
                        scratch,
                        request,
                    },
                    start + pad4(len),
                ))
            }
            4 => {
                let id = word(body, at + 4).ok_or(Error::Truncated)?;
                Ok((Op::Section(id), at + 8))
            }
            other => Err(Error::Kind(other)),
        }
    }

    pub fn len(&self) -> u32 {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn ops(&self) -> Ops<'a> {
        Ops {
            profile: *self,
            at: 0,
            left: self.count,
        }
    }

    /// The state-load ops: everything before the first section marker.
    pub fn load(&self) -> impl Iterator<Item = Op<'a>> {
        self.ops().take_while(|op| !matches!(op, Op::Section(_)))
    }

    /// The ops of section `id` (empty when the profile has none).
    pub fn section(&self, id: u32) -> impl Iterator<Item = Op<'a>> {
        self.ops()
            .skip_while(move |op| *op != Op::Section(id))
            .skip(1)
            .take_while(|op| !matches!(op, Op::Section(_)))
    }

    pub fn has_section(&self, id: u32) -> bool {
        self.ops().any(|op| op == Op::Section(id))
    }
}

/// Highest GPC offset a variant may carry. `[O]` 2026-12-10, `reports/gp104-perf-rea/README.md`:
/// +300 passed the short stock sweep but raised Xid 13 (SM warp exception) under load with a
/// memory offset; +325 failed outright.
pub const OC_CORE_MAX: u32 = 250;
/// Highest memory offset: stock NVML refuses more than +2000 (status 999), MCLK 6003 MHz.
pub const OC_MEM_MAX: u32 = 2000;
/// Recorded memory offsets start here and go up in steps of [`OC_MEM_STEP`] (odd steps of
/// 100 measured 5-8 % less bandwidth than their even neighbours).
pub const OC_MEM_MIN: u32 = 1000;
pub const OC_MEM_STEP: u32 = 200;

/// Overclock selection from the `gp104_oc` / `gp104_oc_mem` module parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OcMode {
    Off,
    /// `gp104_oc=1` alone: the tune section of `gp104.fw` itself.
    Legacy,
    /// A recorded variant pack `gp104-oc-c<core>-m<mem>.fw` (offsets in MHz).
    Variant {
        core: u32,
        mem: u32,
    },
    /// Outside the recorded range or grid: no overclock.
    Refused,
}

impl OcMode {
    /// `oc` is 0 (core +0), 1 (legacy alone, core +250 with a memory offset) or the GPC
    /// offset in MHz (200 or 250); `mem` the memory offset in MHz (0 or 1000..=2000 in steps
    /// of 200).
    pub const fn select(oc: u32, mem: u32) -> Self {
        let core = match oc {
            0 if mem == 0 => return Self::Off,
            1 if mem == 0 => return Self::Legacy,
            1 => 250,
            core => core,
        };
        let core_ok = matches!(core, 0 | 200 | 250);
        let mem_ok = mem == 0
            || (mem >= OC_MEM_MIN
                && mem <= OC_MEM_MAX
                && (mem - OC_MEM_MIN).is_multiple_of(OC_MEM_STEP));
        if !core_ok || !mem_ok {
            Self::Refused
        } else {
            Self::Variant { core, mem }
        }
    }
}

/// Length of the longest variant name, NUL included.
pub const OC_NAME_MAX: usize = 48;

/// `nvidia-rs/580.178.04/gp104-oc-c<core>-m<mem>.fw` NUL terminated into `out`; returns the
/// length including the NUL.
pub fn oc_firmware_name(core: u32, mem: u32, out: &mut [u8; OC_NAME_MAX]) -> usize {
    fn put(out: &mut [u8; OC_NAME_MAX], at: &mut usize, bytes: &[u8]) {
        for &b in bytes {
            if let Some(slot) = out.get_mut(*at) {
                *slot = b;
                *at += 1;
            }
        }
    }
    fn number(out: &mut [u8; OC_NAME_MAX], at: &mut usize, value: u32) {
        let mut digits = [0u8; 10];
        let mut n = value;
        let mut len = 0;
        loop {
            digits[len] = b'0' + (n % 10) as u8;
            len += 1;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        while len > 0 {
            len -= 1;
            put(out, at, &[digits[len]]);
        }
    }
    let mut at = 0;
    put(out, &mut at, b"nvidia-rs/580.178.04/gp104-oc-c");
    number(out, &mut at, core);
    put(out, &mut at, b"-m");
    number(out, &mut at, mem);
    put(out, &mut at, b".fw\0");
    at
}

/// GP10x temperature sensor `NV_THERM_I2CS_SENSOR_00` (0x20460): bit 29 valid, degrees C in
/// bits 16:8 (nouveau `gp100_temp_get`).
pub const TEMP_SENSOR: u32 = 0x0002_0460;

pub fn temperature_c(sensor: u32) -> Option<u32> {
    (sensor & 0x2000_0000 != 0 && sensor != 0xffff_ffff).then_some((sensor & 0x1_fff8) >> 8)
}

/// Two-step thermal governor over the recorded boost steps: the top step while the board is
/// cool, the lower one from `hot` degrees until it is back at `cool`. Stock RM lowers boost
/// with temperature the same way, in more steps; the PMU's THERM policies and the hardware
/// slowdown stay armed underneath.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThermalGovernor {
    pub hot: u32,
    pub cool: u32,
    section: u32,
}

impl ThermalGovernor {
    pub const fn new(hot: u32, cool: u32) -> Self {
        Self {
            hot,
            cool,
            section: SECTION_BOOST,
        }
    }

    pub fn section(&self) -> u32 {
        self.section
    }

    /// The section to apply now, when it changes.
    pub fn tick(&mut self, temperature: Option<u32>) -> Option<u32> {
        let next = match (self.section, temperature) {
            // An unreadable sensor is treated as hot.
            (_, None) => SECTION_COOL,
            (SECTION_BOOST, Some(t)) if t >= self.hot => SECTION_COOL,
            (SECTION_COOL, Some(t)) if t <= self.cool => SECTION_BOOST,
            (current, _) => current,
        };
        (next != self.section).then(|| {
            self.section = next;
            next
        })
    }
}

pub struct Ops<'a> {
    profile: Profile<'a>,
    at: usize,
    left: u32,
}

impl<'a> Iterator for Ops<'a> {
    type Item = Op<'a>;
    fn next(&mut self) -> Option<Op<'a>> {
        if self.left == 0 {
            return None;
        }
        let (op, next) = self.profile.op_at(self.at).ok()?;
        self.at = next;
        self.left -= 1;
        Some(op)
    }
}

/// Up to two sections to apply in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Steps {
    list: [u32; 2],
    len: usize,
}

impl Steps {
    fn one(a: u32) -> Self {
        Self {
            list: [a, 0],
            len: 1,
        }
    }
    fn two(a: u32, b: u32) -> Self {
        Self {
            list: [a, b],
            len: 2,
        }
    }
    pub fn as_slice(&self) -> &[u32] {
        &self.list[..self.len]
    }
}

/// The GP104 runtime perf governor, one tick per second: the thermal choice between the boost
/// steps, plus P8 after `idle_ticks` consecutive idle samples (GR + copy engines at 0 %) and
/// back to P0 on the first busy sample. A missing utilization sample counts as busy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PerfGovernor {
    thermal: ThermalGovernor,
    idle_ticks: u32,
    parked: bool,
}

impl PerfGovernor {
    pub const fn new(hot: u32, cool: u32) -> Self {
        Self {
            thermal: ThermalGovernor::new(hot, cool),
            idle_ticks: 0,
            parked: false,
        }
    }

    pub fn parked(&self) -> bool {
        self.parked
    }

    /// `idle_delay` 0 disables P8.
    pub fn tick(&mut self, temperature: Option<u32>, busy: Option<bool>, idle_delay: u32) -> Steps {
        let busy = busy.unwrap_or(true);
        let thermal_change = self.thermal.tick(temperature);
        if self.parked {
            if busy || idle_delay == 0 {
                self.parked = false;
                self.idle_ticks = 0;
                return Steps::two(SECTION_UP, self.thermal.section());
            }
            return Steps::default();
        }
        if busy || idle_delay == 0 {
            self.idle_ticks = 0;
        } else {
            self.idle_ticks = self.idle_ticks.saturating_add(1);
            if self.idle_ticks >= idle_delay {
                self.parked = true;
                return Steps::one(SECTION_DOWN);
            }
        }
        thermal_change.map(Steps::one).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn oc_mode_selects_recorded_variants_only() {
        assert_eq!(OcMode::select(0, 0), OcMode::Off);
        assert_eq!(OcMode::select(1, 0), OcMode::Legacy);
        assert_eq!(
            OcMode::select(1, 2000),
            OcMode::Variant {
                core: 250,
                mem: 2000
            }
        );
        assert_eq!(
            OcMode::select(0, 1400),
            OcMode::Variant { core: 0, mem: 1400 }
        );
        assert_eq!(
            OcMode::select(250, 2000),
            OcMode::Variant {
                core: 250,
                mem: 2000
            }
        );
        assert_eq!(
            OcMode::select(200, 1200),
            OcMode::Variant {
                core: 200,
                mem: 1200
            }
        );
        assert_eq!(
            OcMode::select(200, 0),
            OcMode::Variant { core: 200, mem: 0 }
        );
        for (oc, mem) in [
            (300, 0),
            (350, 0),
            (100, 0),
            (250, 2200),
            (250, 1100),
            (250, 800),
            (250, 1050),
            (2, 0),
        ] {
            assert_eq!(OcMode::select(oc, mem), OcMode::Refused, "{oc} {mem}");
        }
    }

    #[test]
    fn oc_firmware_names() {
        let mut name = [0u8; OC_NAME_MAX];
        let len = oc_firmware_name(250, 2000, &mut name);
        assert_eq!(
            &name[..len],
            b"nvidia-rs/580.178.04/gp104-oc-c250-m2000.fw\0"
        );
        let len = oc_firmware_name(0, 0, &mut name);
        assert_eq!(&name[..len], b"nvidia-rs/580.178.04/gp104-oc-c0-m0.fw\0");
        let len = oc_firmware_name(OC_CORE_MAX, OC_MEM_MAX, &mut name);
        assert!(len < OC_NAME_MAX);
    }
    extern crate std;
    use super::*;
    use std::vec::Vec;

    fn push(v: &mut Vec<u8>, w: u32) {
        v.extend_from_slice(&w.to_le_bytes());
    }

    #[test]
    fn sections_split_the_profile() {
        let mut v = Vec::new();
        v.extend_from_slice(&MAGIC);
        push(&mut v, 1);
        push(&mut v, 5);
        for (kind, a, b) in [
            (2, 0x9a_0400, 1),
            (4, 1, 0),
            (2, 0x13_2000, 2),
            (4, 2, 0),
            (2, 0x13_2000, 3),
        ] {
            push(&mut v, kind);
            push(&mut v, a);
            if kind == 2 {
                push(&mut v, b);
            }
        }
        let p = Profile::parse(&v).unwrap();
        let w = |ops: &mut dyn Iterator<Item = Op>| -> Vec<u32> {
            ops.map(|op| match op {
                Op::Write { value, .. } => value,
                _ => 0,
            })
            .collect()
        };
        assert_eq!(w(&mut p.load()), [1]);
        assert_eq!(w(&mut p.section(SECTION_BOOST)), [2]);
        assert_eq!(w(&mut p.section(SECTION_COOL)), [3]);
        assert_eq!(w(&mut p.section(7)), Vec::<u32>::new());
        assert!(p.has_section(SECTION_COOL) && !p.has_section(7));
        assert_eq!(step_section(SECTION_BOOST, true), 6);
        assert_eq!(step_section(SECTION_UP, true), 9);
        assert_eq!(step_section(SECTION_DOWN, false), SECTION_DOWN);
        assert_eq!(step_section(SECTION_TUNE, true), SECTION_TUNE);
    }

    #[test]
    fn perf_governor_parks_when_idle_and_wakes_on_load() {
        let mut g = PerfGovernor::new(83, 75);
        assert_eq!(g.tick(Some(50), Some(false), 3).as_slice(), []);
        assert_eq!(g.tick(Some(50), Some(false), 3).as_slice(), []);
        assert_eq!(g.tick(Some(50), Some(false), 3).as_slice(), [SECTION_DOWN]);
        assert!(g.parked());
        assert_eq!(g.tick(Some(50), Some(false), 3).as_slice(), []);
        // Heating while parked is remembered and applied on wake.
        assert_eq!(g.tick(Some(90), Some(false), 3).as_slice(), []);
        assert_eq!(
            g.tick(Some(90), Some(true), 3).as_slice(),
            [SECTION_UP, SECTION_COOL]
        );
        assert_eq!(g.tick(Some(70), Some(true), 3).as_slice(), [SECTION_BOOST]);
        // A missing sample is busy; P8 disabled with delay 0.
        assert_eq!(g.tick(Some(70), None, 3).as_slice(), []);
        for _ in 0..5 {
            assert_eq!(g.tick(Some(70), Some(false), 0).as_slice(), []);
        }
    }

    #[test]
    fn thermal_governor_has_hysteresis() {
        assert_eq!(temperature_c(0x2000_2d48), Some(45));
        assert_eq!(temperature_c(0x0000_2d48), None);
        let mut g = ThermalGovernor::new(83, 75);
        assert_eq!(g.tick(Some(60)), None);
        assert_eq!(g.tick(Some(83)), Some(SECTION_COOL));
        assert_eq!(g.tick(Some(80)), None);
        assert_eq!(g.tick(Some(75)), Some(SECTION_BOOST));
        assert_eq!(g.tick(None), Some(SECTION_COOL));
    }

    #[test]
    fn parses_the_three_op_kinds_and_refuses_out_of_range() {
        let mut v = Vec::new();
        v.extend_from_slice(&MAGIC);
        push(&mut v, 1);
        push(&mut v, 3);
        push(&mut v, 1);
        push(&mut v, 0x1e_4b50);
        push(&mut v, 5);
        v.extend_from_slice(&[1, 2, 3, 4, 5, 0, 0, 0]);
        push(&mut v, 2);
        push(&mut v, 0x9a_0400);
        push(&mut v, 0x171f);
        push(&mut v, 3);
        push(&mut v, 1);
        push(&mut v, 0);
        push(&mut v, 0x10);
        v.extend_from_slice(&[0, 0x0e, 3, 0, 0x1b, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let p = Profile::parse(&v).unwrap();
        let ops: Vec<Op> = p.ops().collect();
        assert_eq!(ops.len(), 3);
        assert_eq!(
            ops[0],
            Op::Surface {
                offset: 0x1e_4b50,
                bytes: &[1, 2, 3, 4, 5]
            }
        );
        assert_eq!(
            ops[1],
            Op::Write {
                offset: 0x9a_0400,
                value: 0x171f
            }
        );
        assert!(
            matches!(ops[2], Op::Command { queue: 1, scratch: 0, request } if request[1] == 0x0e)
        );
        assert_eq!(p.load().count(), 3);
        assert_eq!(p.section(SECTION_BOOST).count(), 0);
        // A register outside the perf ranges is refused.
        let at = 16 + 12 + 8 + 4;
        v[at..at + 4].copy_from_slice(&0x40_0500u32.to_le_bytes());
        assert_eq!(Profile::parse(&v).unwrap_err(), Error::Bounds);
    }
}
