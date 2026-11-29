//! Cartridge-specific addresses in the original Konami sound engines.
//! Unlisted revisions are not assumed to share any of these addresses.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Packed8,
    Packed12,
    FixedBgm,
}

/// Cartridge timer-0 period, DMA segment length and m4a frequency divisor.
#[derive(Clone, Copy)]
pub(crate) struct PcmClock {
    pub samples: usize,
    pub fifo_cycles: u64,
    pub div_freq: u64,
    pub mix_delay: u64,
    /// Older m4a mixers advance in source-rate units instead of Q23.
    pub phase_hz: Option<u64>,
}

impl PcmClock {
    const SAMPLES_352: Self = Self {
        samples: 352,
        fifo_cycles: 798,
        div_freq: 399,
        phase_hz: None,
        mix_delay: 0,
    };
    const SAMPLES_448: Self = Self {
        samples: 448,
        fifo_cycles: 627,
        div_freq: 313,
        phase_hz: None,
        mix_delay: 0,
    };
}

#[derive(Clone, Copy)]
pub(crate) struct Profile {
    pub name: &'static str,
    pub pcm_clock: PcmClock,
    pub format: Format,
    pub bgm: u32,
    pub bgm_count: u32,
    pub se: u32,
    pub se_count: u32,
    pub periods: u32,
    pub volume: u32,
    pub drums: u32,
    /// PCM percussion sample and transposition table (four bytes per pitch).
    pub pcm_drums: u32,
    pub sample_banks: u32,
    pub transpose: u32,
    pub sample_base: u32,
    pub scale: u32,
}

impl Profile {
    pub(crate) const PP6: Self = Self {
        name: "pp6",
        pcm_clock: PcmClock::SAMPLES_352,
        format: Format::Packed12,
        bgm: 0x0813_5f0c,
        bgm_count: 153,
        se: 0x0813_bd68,
        se_count: 435,
        periods: 0x080f_bab4,
        volume: 0x0813_d36c,
        drums: 0x0855_e574,
        pcm_drums: 0x0855_e318,
        sample_banks: 0x0855_e2a0,
        transpose: 0x0855_e2a8,
        sample_base: 0x0872_2da8,
        scale: 0x0855_4408,
    };

    pub(crate) fn select(code: &[u8], revision: u8) -> Option<Self> {
        let (
            name,
            format,
            bgm,
            se,
            counts,
            periods,
            volume,
            drums,
            pcm_drums,
            banks,
            transpose,
            samples,
            scale,
        ) = match (code, revision) {
            (b"B8PJ", 0) => (
                "pp1_2",
                Format::Packed8,
                0x13efbc,
                0x143f98,
                [175, 410],
                0x107cd0,
                0x144e48,
                0x55c56c,
                0x55c310,
                0x55c298,
                0x55c2a0,
                0x728e34,
                0x551e8c,
            ),
            (b"AP3J", 0) => (
                "pp3",
                Format::FixedBgm,
                0x3bc304,
                0xb479c,
                [112, 249],
                0x8d300,
                0xb50a4,
                0x3bd750,
                0x3bd4f8,
                0x3bd464,
                0x3bd46c,
                0x5d316c,
                0x3b7cb8,
            ),
            (b"AP4J", 1) => (
                "pp4",
                Format::FixedBgm,
                0x512010,
                0x116f2c,
                [164, 190],
                0xceb1c,
                0x117694,
                0x513c60,
                0x513a02,
                0x51399c,
                0x5139a8,
                0x6f101c,
                0x50cbd8,
            ),
            (b"A5PJ", 0) => (
                "pp5",
                Format::FixedBgm,
                0x4e6394,
                0x13a354,
                [117, 274],
                0xf22dc,
                0x13ad5c,
                0x4e7a94,
                0x4e7836,
                0x4e77c8,
                0x4e77d0,
                0x6f8f64,
                0x4e0394,
            ),
            (b"BP6J", 0) => return Some(Self::PP6),
            (b"BP7J", 0) => (
                "pp7",
                Format::Packed8,
                0x160ac4,
                0x16a39c,
                [184, 727],
                0x11ad6c,
                0x16bc34,
                0x555a64,
                0x5557fc,
                0x555784,
                0x55578c,
                0x743744,
                0x549d6c,
            ),
            _ => return None,
        };
        let gba = |offset: u32| 0x0800_0000 + offset;
        let pcm_clock = match code {
            b"AP3J" => PcmClock {
                phase_hz: Some(26_758),
                // The PP3 main loop calls SoundMain around VCOUNT 169.
                mix_delay: 9 * 1232,
                ..PcmClock::SAMPLES_448
            },
            b"AP4J" | b"A5PJ" => PcmClock::SAMPLES_448,
            _ => PcmClock::SAMPLES_352,
        };
        Some(Self {
            name,
            pcm_clock,
            format,
            bgm: gba(bgm),
            bgm_count: counts[0],
            se: gba(se),
            se_count: counts[1],
            periods: gba(periods),
            volume: gba(volume),
            drums: gba(drums),
            pcm_drums: gba(pcm_drums),
            sample_banks: gba(banks),
            transpose: gba(transpose),
            sample_base: gba(samples),
            scale: gba(scale),
        })
    }
}
