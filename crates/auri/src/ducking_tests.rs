//! Audio ducking against a sound server held in memory: no sound is ever
//! made quieter on the computer the tests run on.

use super::*;
use auri_core::Ducking;
use std::sync::Mutex;

#[derive(Default)]
struct Server {
    streams: Vec<Stream>,
    absent: bool,
    /// Volumes cannot be set.
    failing: bool,
    /// Every volume set, in order.
    set: Vec<(u32, Vec<u32>)>,
    news: Vec<mpsc::Sender<()>>,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<Server>>);

impl Fake {
    fn with(streams: &[(u32, u32, bool)]) -> Fake {
        let fake = Fake::default();
        fake.0.lock().unwrap().streams =
            streams.iter().map(|(index, v, spared)| Stream { index: *index, volume: vec![*v, *v], spared: *spared, key: program(*index) }).collect();
        fake
    }
    fn volume(&self, index: u32) -> Vec<u32> {
        self.0.lock().unwrap().streams.iter().find(|s| s.index == index).unwrap().volume.clone()
    }
    fn calls(&self) -> usize {
        self.0.lock().unwrap().set.len()
    }
    /// A program starts playing.
    fn comes(&self, index: u32, volume: u32) {
        self.comes_of(index, volume, index);
    }
    /// The program of stream `of` starts another.
    fn comes_of(&self, index: u32, volume: u32, of: u32) {
        let mut server = self.0.lock().unwrap();
        server.streams.push(Stream { index, volume: vec![volume, volume], spared: false, key: program(of) });
        server.news.retain(|n| n.try_send(()).is_ok() || !n.is_closed());
    }
    /// A stream ends.
    fn goes(&self, index: u32) {
        self.0.lock().unwrap().streams.retain(|s| s.index != index);
    }
    /// The user changes a volume.
    fn user_sets(&self, index: u32, volume: u32) {
        let mut server = self.0.lock().unwrap();
        server.streams.iter_mut().find(|s| s.index == index).unwrap().volume = vec![volume, volume];
    }
}

impl Mixer for Fake {
    fn available(&self) -> BoxFuture<'static, bool> {
        let absent = self.0.lock().unwrap().absent;
        Box::pin(async move { !absent })
    }
    fn streams(&self) -> BoxFuture<'static, Result<Vec<Stream>, String>> {
        let streams = self.0.lock().unwrap().streams.clone();
        Box::pin(async move { Ok(streams) })
    }
    fn set_volume(&self, index: u32, volume: Vec<u32>) -> BoxFuture<'static, Result<(), String>> {
        let mut server = self.0.lock().unwrap();
        if server.failing {
            return Box::pin(async { Err("refused".to_string()) });
        }
        server.set.push((index, volume.clone()));
        if let Some(s) = server.streams.iter_mut().find(|s| s.index == index) {
            s.volume = volume;
        }
        Box::pin(async { Ok(()) })
    }
    fn new_streams(&self) -> mpsc::Receiver<()> {
        let (tell, told) = mpsc::channel(1);
        self.0.lock().unwrap().news.push(tell);
        told
    }
}

/// The program of the stream `index` started with.
fn program(index: u32) -> String {
    format!("application.name=program {index}")
}

const FULL: u32 = 65536;
/// A fifth of the loudness, in the server's units.
const LOW: u32 = 38326;

async fn settle() {
    tokio::time::sleep(Duration::from_millis(50)).await;
}

#[tokio::test(start_paused = true)]
async fn while_auri_speaks_other_programs_are_quieter_and_a_second_after_they_are_given_back() {
    let fake = Fake::with(&[(1, FULL, false), (2, FULL, true), (3, 40000, false)]);
    let (speaking, speaks) = watch::channel(false);
    let ducker = Ducker::start(Arc::new(fake.clone()), speaks, None);
    ducker.set_mode(AudioDucking::Outputting);
    settle().await;
    assert_eq!(fake.calls(), 0, "nothing while Auri is quiet");
    speaking.send_replace(true);
    settle().await;
    assert_eq!((fake.volume(1), fake.volume(2), fake.volume(3)), (vec![LOW, LOW], vec![FULL, FULL], vec![23392, 23392]));
    // Speech ends and goes on within the second: they stay quieter.
    speaking.send_replace(false);
    tokio::time::sleep(Duration::from_millis(600)).await;
    speaking.send_replace(true);
    settle().await;
    speaking.send_replace(false);
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert_eq!(fake.volume(1), vec![LOW, LOW]);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!((fake.volume(1), fake.volume(3)), (vec![FULL, FULL], vec![40000, 40000]));
    assert_eq!(fake.calls(), 4, "each made quieter once and given back once");
    assert!(ducker.supported());
}

#[tokio::test(start_paused = true)]
async fn always_a_program_that_starts_is_quieter_too_and_a_volume_changed_meanwhile_is_kept() {
    let fake = Fake::with(&[(1, FULL, false), (2, FULL, false)]);
    let (_speaking, speaks) = watch::channel(false);
    let ducker = Ducker::start(Arc::new(fake.clone()), speaks, None);
    ducker.set_mode(AudioDucking::Always);
    settle().await;
    assert_eq!(fake.volume(1), vec![LOW, LOW]);
    fake.comes(9, FULL);
    settle().await;
    assert_eq!(fake.volume(9), vec![LOW, LOW]);
    fake.user_sets(2, 20000);
    ducker.set_mode(AudioDucking::None);
    settle().await;
    assert_eq!((fake.volume(1), fake.volume(2), fake.volume(9)), (vec![FULL, FULL], vec![20000, 20000], vec![FULL, FULL]));
}

#[tokio::test(start_paused = true)]
async fn a_volume_the_server_rounded_is_given_back_all_the_same() {
    let fake = Fake::with(&[(1, FULL, false)]);
    let (_speaking, speaks) = watch::channel(false);
    let ducker = Ducker::start(Arc::new(fake.clone()), speaks, None);
    ducker.set_mode(AudioDucking::Always);
    settle().await;
    fake.user_sets(1, LOW - 1);
    ducker.set_mode(AudioDucking::None);
    settle().await;
    assert_eq!(fake.volume(1), vec![FULL, FULL]);
}

#[tokio::test(start_paused = true)]
async fn when_speech_is_gone_while_they_wait_to_be_given_back_they_are_given_back() {
    let fake = Fake::with(&[(1, FULL, false)]);
    let (speaking, speaks) = watch::channel(true);
    let ducker = Ducker::start(Arc::new(fake.clone()), speaks, None);
    ducker.set_mode(AudioDucking::Outputting);
    settle().await;
    assert_eq!(fake.volume(1), vec![LOW, LOW]);
    speaking.send_replace(false);
    settle().await;
    drop(speaking);
    settle().await;
    assert_eq!(fake.volume(1), vec![FULL, FULL]);
}

#[tokio::test(start_paused = true)]
async fn as_auri_ends_the_volumes_are_given_back() {
    let fake = Fake::with(&[(1, FULL, false)]);
    let (_speaking, speaks) = watch::channel(false);
    let ducker = Ducker::start(Arc::new(fake.clone()), speaks, None);
    ducker.set_mode(AudioDucking::Always);
    settle().await;
    assert_eq!(fake.volume(1), vec![LOW, LOW]);
    ducker.close().await;
    assert_eq!(fake.volume(1), vec![FULL, FULL]);
}

#[tokio::test(start_paused = true)]
async fn what_a_run_left_quieter_the_next_gives_back() {
    let dir = std::env::temp_dir().join(format!("auri-ducking-{}", std::process::id()));
    let record = dir.join("auri").join("ducked.json");
    let fake = Fake::with(&[(1, FULL, false), (2, FULL, false)]);
    let (_speaking, speaks) = watch::channel(false);
    let first = Ducker::start(Arc::new(fake.clone()), speaks.clone(), Some(record.clone()));
    first.set_mode(AudioDucking::Always);
    settle().await;
    let written = std::fs::read_to_string(&record).expect("written down while they are quieter");
    first.set_mode(AudioDucking::None);
    settle().await;
    assert!(!record.exists(), "nothing written down once they are given back");
    // A run that ended before it gave them back left this; the user turned one up since.
    std::fs::write(&record, written).unwrap();
    fake.0.lock().unwrap().streams.iter_mut().for_each(|s| s.volume = vec![LOW, LOW]);
    fake.user_sets(2, 30000);
    let _second = Ducker::start(Arc::new(fake.clone()), speaks, Some(record.clone()));
    settle().await;
    assert_eq!((fake.volume(1), fake.volume(2)), (vec![FULL, FULL], vec![30000, 30000]));
    assert!(!record.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(start_paused = true)]
async fn a_volume_that_could_not_be_given_back_stays_written_down_and_is_given_back_later() {
    let dir = std::env::temp_dir().join(format!("auri-ducking-failing-{}", std::process::id()));
    let record = dir.join("ducked.json");
    let fake = Fake::with(&[(1, FULL, false)]);
    let (_speaking, speaks) = watch::channel(false);
    let ducker = Ducker::start(Arc::new(fake.clone()), speaks, Some(record.clone()));
    ducker.set_mode(AudioDucking::Always);
    settle().await;
    fake.0.lock().unwrap().failing = true;
    ducker.set_mode(AudioDucking::None);
    settle().await;
    assert_eq!(fake.volume(1), vec![LOW, LOW]);
    assert!(record.is_file(), "still written down");
    assert!(!dir.join("ducked.json.new").exists(), "written in its place");
    fake.0.lock().unwrap().failing = false;
    ducker.close().await;
    assert_eq!(fake.volume(1), vec![FULL, FULL]);
    assert!(!record.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(start_paused = true)]
async fn without_a_sound_server_it_is_not_supported() {
    let fake = Fake::default();
    fake.0.lock().unwrap().absent = true;
    let (_speaking, speaks) = watch::channel(true);
    let ducker = Ducker::start(Arc::new(fake.clone()), speaks, None);
    ducker.set_mode(AudioDucking::Always);
    settle().await;
    assert!(!ducker.supported());
    ducker.close().await;
}

#[tokio::test(start_paused = true)]
async fn a_stream_that_comes_where_the_server_kept_its_program_s_lower_volume_gets_back_the_one_before() {
    let fake = Fake::with(&[(1, FULL, false)]);
    let (_speaking, speaks) = watch::channel(false);
    let ducker = Ducker::start(Arc::new(fake.clone()), speaks, None);
    ducker.set_mode(AudioDucking::Always);
    settle().await;
    // The server starts the program's next stream where it kept the last one.
    fake.comes_of(5, LOW, 1);
    settle().await;
    assert_eq!((fake.volume(5), fake.calls()), (vec![LOW, LOW], 1), "lower already: not made lower again");
    ducker.set_mode(AudioDucking::None);
    settle().await;
    assert_eq!((fake.volume(1), fake.volume(5)), (vec![FULL, FULL], vec![FULL, FULL]));
}

#[tokio::test(start_paused = true)]
async fn a_program_whose_stream_ended_while_lower_has_its_next_stream_given_the_volume_before() {
    let dir = std::env::temp_dir().join(format!("auri-ducking-gone-{}", std::process::id()));
    let record = dir.join("ducked.json");
    let fake = Fake::with(&[(1, FULL, false), (2, 30000, false)]);
    let (_speaking, speaks) = watch::channel(false);
    let ducker = Ducker::start(Arc::new(fake.clone()), speaks.clone(), Some(record.clone()));
    ducker.set_mode(AudioDucking::Always);
    settle().await;
    fake.goes(1);
    fake.goes(2);
    ducker.set_mode(AudioDucking::None);
    settle().await;
    assert!(record.is_file(), "the programs whose streams ended are written down");
    // The first comes back where the server kept it, lower; and is given its volume.
    fake.comes_of(7, LOW, 1);
    settle().await;
    assert_eq!(fake.volume(7), vec![FULL, FULL]);
    ducker.close().await;
    // The next run puts the other right, as its program comes back.
    let _second = Ducker::start(Arc::new(fake.clone()), speaks, Some(record.clone()));
    settle().await;
    fake.comes_of(8, lowered(&[30000])[0], 2);
    settle().await;
    assert_eq!(fake.volume(8), vec![30000, 30000]);
    assert!(!record.exists(), "nothing left to put right");
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(start_paused = true)]
async fn when_the_sound_server_stops_telling_of_new_streams_it_is_asked_again() {
    let fake = Fake::with(&[(1, FULL, false)]);
    let (_speaking, speaks) = watch::channel(false);
    let ducker = Ducker::start(Arc::new(fake.clone()), speaks, None);
    ducker.set_mode(AudioDucking::Always);
    settle().await;
    // The sound server is started anew: what told of new streams ends.
    fake.0.lock().unwrap().news.clear();
    tokio::time::sleep(Duration::from_secs(3)).await;
    fake.comes(9, FULL);
    settle().await;
    assert_eq!(fake.volume(9), vec![LOW, LOW]);
}
