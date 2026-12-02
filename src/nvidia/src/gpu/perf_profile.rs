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
//!   request bytes (the RPC as it sits at element +0x14).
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

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec::Vec;

    fn push(v: &mut Vec<u8>, w: u32) {
        v.extend_from_slice(&w.to_le_bytes());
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
        // A register outside the perf ranges is refused.
        let at = 16 + 12 + 8 + 4;
        v[at..at + 4].copy_from_slice(&0x40_0500u32.to_le_bytes());
        assert_eq!(Profile::parse(&v).unwrap_err(), Error::Bounds);
    }
}
