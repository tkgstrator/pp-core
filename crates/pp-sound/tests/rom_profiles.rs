use pp_sound::{Player, Rom};
use std::rc::Rc;

#[test]
fn each_cartridge_starts_its_first_bgm_from_its_own_table() {
    for (code, revision, name, table, width) in [
        (b"B8PJ", 0, "pp1_2", 0x13efbc, 8),
        (b"AP3J", 0, "pp3", 0x3bc304, 32),
        (b"AP4J", 1, "pp4", 0x512010, 32),
        (b"A5PJ", 0, "pp5", 0x4e6394, 32),
        (b"BP6J", 0, "pp6", 0x135f0c, 12),
        (b"BP7J", 0, "pp7", 0x160ac4, 8),
    ] {
        let mut image = vec![0u8; table + 32];
        image[0xac..0xb0].copy_from_slice(code);
        image[0xbc] = revision;
        let track = 0x0800_0200u32.to_le_bytes();
        if width == 32 {
            for slot in 0..8 {
                let at = table + 4 * slot;
                image[at..at + 4].copy_from_slice(&track);
            }
        } else {
            image[table] = 1;
            let at = table + width - 4;
            image[at..at + 4].copy_from_slice(&track);
        }
        let rom = Rc::new(Rom::from_image(&image));
        assert_eq!(rom.profile_name(), Some(name));
        let mut player = Player::new(rom);
        player.play_bgm(0x40);
        for _ in 0..135 {
            player.next_dac();
        }
        assert!(player.active(), "{name}");
        if width == 32 {
            // Phase 0 has decremented PCM slot zero once; PSG runs in phase 2.
            assert_eq!(player.driver.pcm[0].u8(4), 2, "{name}");
            assert_eq!(player.driver.psg[0].u8(0x16), 3, "{name}");
        }
    }
}

#[test]
fn unknown_revision_is_not_interpreted_as_pp6() {
    let mut image = [0u8; 0xc0];
    image[0xac..0xb0].copy_from_slice(b"AP4J");
    image[0xbc] = 0xff;
    assert_eq!(Rom::from_image(&image).profile_name(), None);
}

#[test]
fn malformed_packed_track_list_does_not_start_playback() {
    let table = 0x13efbc;
    let mut image = vec![0u8; table + 8];
    image[0xac..0xb0].copy_from_slice(b"B8PJ");
    image[table] = 3;
    image[table + 4..table + 8].copy_from_slice(&u32::MAX.to_le_bytes());
    let mut player = Player::new(Rc::new(Rom::from_image(&image)));
    player.play_bgm(0x40);
    for _ in 0..135 {
        player.next_dac();
    }
    assert!(!player.active());
}

#[test]
fn pp6_blob_and_whole_rom_use_the_same_sequence_table() {
    let table = 0x135f0c;
    let track = 0x0800_0200u32;
    let mut image = vec![0u8; table + 12];
    image[0xac..0xb0].copy_from_slice(b"BP6J");
    image[table] = 1;
    image[table + 8..table + 12].copy_from_slice(&track.to_le_bytes());
    let mut blob = b"PP6S".to_vec();
    blob.extend(2u32.to_le_bytes());
    for (offset, len) in [(0x200, 4), (table, 12)] {
        blob.extend((0x0800_0000u32 + offset as u32).to_le_bytes());
        blob.extend((len as u32).to_le_bytes());
        blob.extend(&image[offset..offset + len]);
    }
    let mut full = Player::new(Rc::new(Rom::from_image(&image)));
    let mut packed = Player::new(Rc::new(Rom::from_blob(&blob).unwrap()));
    full.play_bgm(0x40);
    packed.play_bgm(0x40);
    for _ in 0..135 {
        assert_eq!(full.next_dac(), packed.next_dac());
    }
    assert!(full.active() && packed.active());
}

#[test]
fn pp6_blob_allows_game_authored_songs_beyond_native_ids() {
    let id = 1_292_373;
    let descriptor = 0x0813_5c0cu32 + id * 12;
    let track = descriptor + 12;
    let mut blob = b"PP6S".to_vec();
    blob.extend(1u32.to_le_bytes());
    blob.extend(descriptor.to_le_bytes());
    blob.extend(16u32.to_le_bytes());
    blob.extend(1u32.to_le_bytes());
    blob.extend(0u32.to_le_bytes());
    blob.extend(track.to_le_bytes());
    blob.extend(0u32.to_le_bytes());
    let mut player = Player::new(Rc::new(Rom::from_blob(&blob).unwrap()));
    player.play_bgm(id);
    for _ in 0..135 {
        player.next_dac();
    }
    assert!(player.active());
}

#[test]
fn pp7_pcm_percussion_selects_sample_and_pitch_from_rom_table() {
    let mut image = vec![0u8; 0x55_5800];
    image[0xac..0xb0].copy_from_slice(b"BP7J");
    // BGM 0x40, one PCM track. Note pitch 0x50 selects the first drum.
    image[0x160ac4..0x160acc].copy_from_slice(&[0, 1, 0, 0, 0, 2, 0, 8]);
    image[0x200..0x207].copy_from_slice(&[0xd1, 0, 0x0f, 4, 2, 0x50, 0xc0]);
    image[0x555784..0x555788].copy_from_slice(&0x0800_0300u32.to_le_bytes());
    image[0x5557fc..0x555800].copy_from_slice(&[1, 0, 0x23, 1]);
    image[0x304..0x308].copy_from_slice(&0x20u32.to_le_bytes());
    let mut player = Player::new(Rc::new(Rom::from_image(&image)));
    player.play_bgm(0x40);
    for _ in 0..135 {
        player.next_dac();
    }
    assert_eq!(player.driver.ch[0].u32(0x24), 0x0874_3764);
    assert_eq!(player.driver.pcm[0].u16(0x2a), 0x0123);
    assert_eq!(player.driver.pcm[0].u8(0x26), 0x18);
}
