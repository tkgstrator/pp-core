# GBA cartridge sound drivers

`pp-sound` can run the native BGM sequences of the following cartridge layouts. It reads the original cartridge's tracks, PCM samples, pitch tables and PSG waveforms directly. Playback does not use MIDI synthesis or a SoundFont.

| Title | Header code | Revision | BGM descriptor |
| --- | --- | --- | --- |
| Pawapoke 1 + 2 | B8PJ | 0 | 8-byte packed |
| Pawapoke 3 | AP3J | 0 | Eight direct track pointers |
| Pawapoke 4 | AP4J | 1 | Eight direct track pointers |
| Pawapoke 5 | A5PJ | 0 | Eight direct track pointers |
| Pawapoke 6 | BP6J | 0 | 12-byte packed |
| Pawapoke 7 | BP7J | 0 | 8-byte packed |

Each profile supplies its own ROM addresses. The drivers share the hardware mixer and the sequencer operations that are common across titles. PP6S browser blobs retain the existing PP6 profile and layout.

Run from the pp-core checkout, using your own cartridge dump:

```sh
cargo run --release -p pp-sound --example render -- INPUT.gba OUTPUT.wav bgm 068 30
```

The ID is hexadecimal and follows the BGM numbering in `pp-extract`'s audio manifest. For Pawapoke 3, this is the **descriptor ID**, not the game runtime request. When queuing a comparison recording in that game's driver, subtract `0x30` from the manifest ID. For example, manifest ID `0x41` is runtime request `0x11`. The difference was observed by comparing initialized IWRAM track pointers with the cartridge descriptor.

Coverage is for the listed BGM layouts, not for other revisions or complete sound-effect parity. Title-specific request redirects, timed sound calls, and residual differences in mixing and release timing can affect individual recordings. A similarity score against emulator audio is not a guarantee of physical hardware output.

## PCM clocks and percussion

The GBA timer 0 drives PCM FIFO playback. The segment length and m4a
frequency divisor come from the matching cartridge, not from the playback
WAV sample rate.

| Titles | PCM bytes per FIFO per VBlank | Timer 0 cycles per byte | m4a frequency divisor |
| --- | ---: | ---: | ---: |
| 1 + 2, 6, 7 | 352 | 798 | 399 |
| 3, 4, 5 | 448 | 627 | 313 |

These fields were checked in mGBA against the ROM-initialized m4a SoundInfo
at offsets `+0x10` (segment length) and `+0x18` (divisor), and the timer 0
reload at `0x04000100` (respectively `0xfce2` and `0xfd8d`).
In both cases a segment spans 280,896 CPU cycles.

On PCM note-on, source pitches at or above `0x50` select a sample index and
transpose word from the title's four-byte percussion records. The original
note-on helpers were traced to these GBA ROM addresses:

| Title | PCM percussion helper | Table |
| --- | ---: | ---: |
| 1 + 2 | `0x080136dc` | `0x0855c310` |
| 3 | `0x0800f6b0` | `0x083bd4f8` |
| 4 | `0x08012954` | `0x08513a02` |
| 5 | `0x080142b4` | `0x084e7836` |
| 6 | `0x08012314` | `0x0855e318` |
| 7 | `0x08017a98` | `0x085557fc` |

The PSG noise channel emits the latest LFSR feedback bit, not the outgoing
bit at the low end of the shift register. This is also how the [mGBA
recording build](https://github.com/libretro/mgba/blob/7a12d6d/src/gb/audio.c#L627-L643)
selects the channel sample.

The fixed-table drivers in titles 3–5 initialize each requested BGM slot
with a three-update delay. This is visible in the request passed to the
slot initializers (for example, PP3 at `0x0800dd86`) and in a frame trace
of both the PCM and PSG slot countdowns. The portable driver preserves the
delay in the original timer phases rather than padding the output WAV.

PP3's earlier m4a mixer also uses a different resampling accumulator
(`0x08089408`–`0x080894d8`). Its step is the source frequency, and the
carry threshold is the output frequency, 26,758. The divisor 313 converts
the remainder for interpolation only. Later cartridges accumulate in Q23
with a step already multiplied by the frequency divisor.

The PP3 main loop waits for VBlank, performs a frame update, and only then
calls SoundMain through `0x08004cde` and `0x08089dfc`. A ROM probe around
the SoundMain entry observed VCOUNT 169 in the normal case (occasionally
later when the frame update or an interrupt ran longer). The standalone
player approximates this with a fixed nine-scanline delay before mixing, not
before FIFO playback. This lets timer-2 pitch updates that arrive shortly
after VBlank affect the same PCM segment as on the cartridge, while keeping
the existing frame-aligned DMA playback schedule.
