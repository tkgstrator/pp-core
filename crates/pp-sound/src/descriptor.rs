//! Map each cartridge's sequence descriptor to the sequencer's track slots.
use crate::profile::{Format, Profile};
use crate::rom::Rom;

#[derive(Clone, Copy)]
pub(crate) enum Slot {
    Psg(usize, i64),
    Pcm(usize),
}

const PACKED_PSG: [(u32, Slot); 5] = [
    (1, Slot::Psg(0, 0x1100)),
    (2, Slot::Psg(1, 0x2200)),
    (4, Slot::Psg(2, 0x4400)),
    (0x10, Slot::Psg(3, 0x8800)),
    (8, Slot::Psg(5, 0x8800)),
];

pub(crate) struct Descriptor {
    pub priority: i64,
    pub tracks: Vec<(Slot, i64)>,
}

impl Descriptor {
    pub fn read(rom: &Rom, profile: Profile, se: bool, id: u32) -> Option<Self> {
        let (table, first, count) = if se {
            (profile.se, 0x200, profile.se_count)
        } else {
            (profile.bgm, 0x40, profile.bgm_count)
        };
        let index = id.checked_sub(first)?;
        if index >= count && (se || !rom.appended_bgm) {
            return None;
        }
        if profile.format == Format::FixedBgm && !se {
            let start = table + index * 32;
            let slots = PACKED_PSG[..4]
                .iter()
                .map(|&(_, slot)| slot)
                .chain((0..4).map(Slot::Pcm));
            return Self::new(rom, 0, slots.zip((0..8).map(|i| rom.r32(start + 4 * i))));
        }
        let width = if profile.format == Format::Packed12 {
            12
        } else {
            8
        };
        let at = table.checked_add(index.checked_mul(width)?)?;
        if !(0x0800_0000..0x0a00_0000).contains(&at) || rom.bytes(at).len() < width as usize {
            return None;
        }
        let flags = rom.r16(at);
        let priority = rom.r8(at + if width == 12 { 4 } else { 2 });
        let ptr = rom.r32(at + width - 4);
        let mut slots = Vec::new();
        if profile.format == Format::FixedBgm {
            for (bit, slot) in [
                (0x80, Slot::Psg(4, 0x1100)),
                (0x40, Slot::Psg(5, 0x8800)),
                (0x20, Slot::Pcm(4)),
                (0x10, Slot::Pcm(5)),
            ] {
                if flags & bit != 0 {
                    slots.push(slot);
                }
            }
        } else {
            for (bit, slot) in PACKED_PSG {
                if flags & bit != 0 {
                    slots.push(if se && bit == 1 {
                        Slot::Psg(4, 0x1100)
                    } else {
                        slot
                    });
                }
            }
            slots.extend((0..7).filter(|&i| flags & (0x100 << i) != 0).map(Slot::Pcm));
        }
        let n = slots.len();
        if n > 1 && (!(0x0800_0000..0x0a00_0000).contains(&ptr) || rom.bytes(ptr).len() < n * 4) {
            return None;
        }
        Self::new(
            rom,
            priority,
            slots.into_iter().zip((0..n).map(|i| {
                if n == 1 {
                    ptr
                } else {
                    rom.r32(ptr + 4 * i as u32)
                }
            })),
        )
    }

    fn new(rom: &Rom, priority: u32, tracks: impl Iterator<Item = (Slot, u32)>) -> Option<Self> {
        let tracks: Vec<_> = tracks
            .map(|(slot, ptr)| {
                ((0x0800_0000..0x0a00_0000).contains(&ptr) && !rom.bytes(ptr).is_empty())
                    .then_some((slot, i64::from(ptr)))
            })
            .collect::<Option<_>>()?;
        (!tracks.is_empty()).then_some(Self {
            priority: i64::from(priority),
            tracks,
        })
    }
}
