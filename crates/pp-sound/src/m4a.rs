//! Nintendo m4a SoundMain: step each SoundChannel once per VBlank and mix
//! its PCM samples into 8-bit wrapping buffers using 23-bit interpolation.
use crate::mem::Mem;
use crate::profile::PcmClock;
use crate::rom::Rom;

const MAX_FRAME_SAMPLES: usize = 448;
const MASTER_VOLUME: u32 = 14;

#[derive(Default, Clone)]
struct Voice {
    wav: u32,
    pos: i64,
    fw: u64,
    count: i64,
}

impl Voice {
    fn advance(&mut self, samples: i64, loop_len: i64) -> bool {
        if samples == 0 {
            return true;
        }
        self.pos += samples;
        self.count -= samples;
        if self.count > 0 {
            return true;
        }
        if loop_len <= 0 {
            return false;
        }
        let wraps = 1 + (-self.count) / loop_len;
        self.count += wraps * loop_len;
        self.pos -= wraps * loop_len;
        true
    }
}

#[derive(Default)]
pub struct M4a {
    voices: [Voice; 7],
}

/// One VBlank's mix: (right = FIFO A, left = FIFO B).
pub type Segment = ([i8; MAX_FRAME_SAMPLES], [i8; MAX_FRAME_SAMPLES]);

impl M4a {
    pub fn sound_main(&mut self, rom: &Rom, channels: &mut [Mem], clock: PcmClock) -> Segment {
        let mut right = [0i8; MAX_FRAME_SAMPLES];
        let mut left = [0i8; MAX_FRAME_SAMPLES];
        for (c, v) in channels.iter_mut().zip(&mut self.voices) {
            let mut st = c.u8(0) as u32;
            if st & 0xc7 == 0 {
                continue;
            }
            let mut env = c.u8(9) as u32;
            let wav = c.u32(0x24) as u32;
            if st & 0x80 != 0 {
                if st & 0x40 != 0 {
                    c.w8(0, 0);
                    continue;
                }
                st = 3 | if rom.r8(wav + 3) & 0xc0 != 0 { 0x10 } else { 0 };
                *v = Voice {
                    wav,
                    pos: 0,
                    fw: 0,
                    count: rom.r32(wav + 12) as i64,
                };
                env = 0;
                env += c.u8(4) as u32;
                if env >= 0xff {
                    env = 0xff;
                    st -= 1;
                }
            } else if st & 4 != 0 {
                let len = c.u8(0xd) - 1;
                c.w8(0xd, len);
                if len <= 0 {
                    c.w8(0, 0);
                    continue;
                }
            } else if st & 0x40 != 0 {
                env = (env * c.u8(7) as u32) >> 8;
                let echo = c.u8(0xc) as u32;
                if env <= echo {
                    if echo == 0 {
                        c.w8(0, 0);
                        continue;
                    }
                    st |= 4;
                    env = echo;
                }
            } else if st & 3 == 2 {
                env = (env * c.u8(5) as u32) >> 8;
                let sustain = c.u8(6) as u32;
                if env <= sustain {
                    env = sustain;
                    if sustain == 0 {
                        c.w8(0, 0);
                        continue;
                    }
                    st -= 1;
                }
            } else if st & 3 == 3 {
                env += c.u8(4) as u32;
                if env >= 0xff {
                    env = 0xff;
                    st -= 1;
                }
            }
            c.w8(0, st as i64);
            c.w8(9, env as i64);
            let vol = ((MASTER_VOLUME + 1) * env) >> 4;
            let env_r = ((c.u8(2) as u32 * vol) >> 8) as i32;
            let env_l = ((c.u8(3) as u32 * vol) >> 8) as i32;
            c.w8(0xa, env_r as i64);
            c.w8(0xb, env_l as i64);
            if !mix(
                rom,
                v,
                c.u32(0x20) as u64,
                st & 0x10 != 0,
                env_r,
                env_l,
                &mut right[..clock.samples],
                &mut left[..clock.samples],
                clock,
            ) {
                c.w8(0, 0);
            }
        }
        (right, left)
    }
}

/// Mix one voice; false once a one-shot sample has ended.
#[allow(clippy::too_many_arguments)]
fn mix(
    rom: &Rom,
    v: &mut Voice,
    freq: u64,
    looped: bool,
    env_r: i32,
    env_l: i32,
    right: &mut [i8],
    left: &mut [i8],
    clock: PcmClock,
) -> bool {
    let data = rom.bytes(v.wav + 0x10);
    let size = rom.r32(v.wav + 12) as i64;
    let loop_len = if looped {
        size - rom.r32(v.wav + 8) as i64
    } else {
        0
    };
    let at = |i: i64| data.get(i as usize).map_or(0, |&b| b as i8 as i64);
    let step = (clock.div_freq * freq) & 0xffff_ffff;
    for n in 0..right.len() {
        let fraction = if let Some(rate) = clock.phase_hz {
            // PP3 divides the accumulated source frequency by the PCM rate
            // before mixing. The reciprocal is only used for interpolation.
            let adv = (v.fw / rate) as i64;
            v.fw %= rate;
            if !v.advance(adv, loop_len) {
                return false;
            }
            v.fw * clock.div_freq
        } else {
            v.fw
        };
        let (s0, s1) = (at(v.pos), at(v.pos + 1));
        let s = (s0 + ((fraction as i64 * (s1 - s0)) >> 23)) as i32;
        right[n] = right[n].wrapping_add(((env_r * s) >> 8) as i8);
        left[n] = left[n].wrapping_add(((env_l * s) >> 8) as i8);
        if clock.phase_hz.is_some() {
            v.fw += freq;
        } else {
            v.fw += step;
            let adv = (v.fw >> 23) as i64;
            v.fw &= 0x7f_ffff;
            if !v.advance(adv, loop_len) {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use crate::profile::Profile;

    #[test]
    fn cartridge_pcm_buffer_and_timer_agree_for_each_vblank() {
        for (code, revision, samples, cycles, div_freq) in [
            (b"B8PJ", 0, 352, 798, 399),
            (b"AP3J", 0, 448, 627, 313),
            (b"AP4J", 1, 448, 627, 313),
            (b"A5PJ", 0, 448, 627, 313),
            (b"BP6J", 0, 352, 798, 399),
            (b"BP7J", 0, 352, 798, 399),
        ] {
            let clock = Profile::select(code, revision).unwrap().pcm_clock;
            assert_eq!(
                (clock.samples, clock.fifo_cycles, clock.div_freq),
                (samples, cycles, div_freq)
            );
            assert_eq!(clock.samples as u64 * clock.fifo_cycles, 280_896);
        }
    }

    #[test]
    fn pp3_hits_each_source_sample_at_its_native_pcm_rate() {
        use super::{Rom, Voice, mix};
        let clock = Profile::select(b"AP3J", 0).unwrap().pcm_clock;
        let mut image = vec![0; 0x120];
        image[0x10c..0x110].copy_from_slice(&8u32.to_le_bytes());
        image[0x110..0x118].copy_from_slice(&[0, 16, 32, 48, 64, 80, 96, 112]);
        let rom = Rom::from_image(&image);
        let mut voice = Voice {
            wav: 0x0800_0100,
            count: 8,
            ..Voice::default()
        };
        let (mut right, mut left) = ([0; 4], [0; 4]);
        assert!(mix(
            &rom, &mut voice, 26_758, false, 128, 128, &mut right, &mut left, clock
        ));
        assert_eq!(right, [0, 8, 16, 24]);
        assert_eq!(left, right);
    }
}
