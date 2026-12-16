use super::*;

#[test]
fn scores_produce_finite_audio_and_seek_to_the_same_samples() {
    for track in scores() {
        let mut source = track.open().unwrap();
        let duration = source.total_duration().unwrap();
        assert!(duration > Duration::from_secs(30));
        let rate = source.sample_rate().get() as usize;
        let head: Vec<_> = source.by_ref().take(rate * 2).collect();
        assert!(head.iter().all(|x| x.is_finite() && x.abs() <= 1.));
        assert!(head.iter().any(|x| x.abs() > 0.01), "{}", track.title);
        source.try_seek(Duration::from_secs(1)).unwrap();
        assert!(source.by_ref().take(rate).eq(head[rate..].iter().copied()));
        source.try_seek(duration).unwrap();
        assert_eq!(source.next(), None);
    }
}

#[test]
fn shuffle_has_reversible_history_and_repeat_obeys_manual_next() {
    let mut m = Music::new();
    m.reshuffle();
    let mut visited = Vec::new();
    for _ in 0..m.tracks.len() {
        let old = m.current;
        assert!(!visited.contains(&old));
        visited.push(old);
        m.current = m.next(false, false).unwrap();
        assert_eq!(m.next(true, false), Some(old));
    }
    assert_eq!(m.current, 0);
    m.reshuffle();
    m.current = m.tracks.len() - 1;
    m.repeat = Repeat::Off;
    assert_eq!(m.next(false, true), None);
    m.repeat.cycle();
    assert_eq!(m.next(false, true), Some(0));
    m.repeat.cycle();
    assert_eq!(m.next(false, true), Some(m.current));
    assert_eq!(m.next(false, false), Some(0));
    m.repeat.cycle();
    assert_eq!(m.repeat, Repeat::Off);
}

#[test]
fn favorite_queue_skips_unliked_tracks_in_both_directions() {
    let mut m = Music::new();
    m.likes_only = true;
    m.tracks[1].liked = true;
    m.tracks[4].liked = true;
    assert_eq!(m.next(false, true), Some(1));
    assert_eq!(m.next(true, false), Some(4));
    m.current = 1;
    assert_eq!(m.next(false, true), Some(4));
    m.tracks[4].liked = false;
    assert_eq!(m.next(false, true), Some(1));
}

#[test]
fn import_uses_stream_decoder_skips_duplicates_and_rejects_bad_data() {
    let folder = std::env::temp_dir().join(format!("luma-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("Artist - Song.wav");
    let invalid = folder.join("bad.wav");
    // One second of silent, mono, 8 kHz, 16-bit PCM.
    let mut wav=b"RIFF\xa4\x3e\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x80\x3e\0\0".to_vec();
    wav.resize(16044, 0);
    std::fs::write(&path, wav).unwrap();
    std::fs::write(&invalid, b"not audio").unwrap();
    let mut m = Music::new();
    assert_eq!(m.import(&[path.clone(), path.clone(), invalid.clone()]), 1);
    assert_eq!(m.tracks.len(), 7);
    assert_eq!(m.track().title, "Song");
    assert_eq!(m.track().artist, "Artist");
    assert!(!m.playing());
    assert_eq!(m.track().duration, Some(1.));
    m.seek(0.5);
    assert_eq!(m.position, 0.5);
    m.seek(100.);
    assert_eq!(m.position, 1.);
    assert!(m.track().open().unwrap().next().is_some());
    std::fs::remove_file(path).unwrap();
    std::fs::remove_file(invalid).unwrap();
    std::fs::remove_dir(folder).unwrap();
    assert!(m.track().open().is_none());
}
