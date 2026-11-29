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
