//! Plays the pet's sounds. One thread makes them, and another mixes them for Windows, but that one is only there while there
//! is something to hear (see synth.js).

use super::brain::Sound;
use super::skins::{Skin, Species};
use super::voices::{self, Dice};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioClient, IAudioRenderClient, IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
    WAVEFORMATEX,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentThread, SetThreadPriority, WaitForSingleObject, THREAD_PRIORITY_HIGHEST,
};

const RATE: f64 = 48000.0;
const LOW_RATE: f64 = 16000.0; // for purring and snoring. There is nothing high in them, and fewer are made faster
const TAKES: usize = 5; // how many versions of a sound are kept, made the first times it plays
const PURR_FADE: f64 = 0.16; // seconds
const LINGER: Duration = Duration::from_millis(1500); // how long it stays ready for the next sound
const FULL_VOLUME: f64 = 0.75; // the volume that plays everything as it is

enum Order {
    Play(Sound, &'static Skin),
    Purr(f64, Species),
}

pub struct Speaker {
    orders: Sender<Order>,
    mix: Arc<Mix>,
    on: bool,
    purr: f64, // as last told
}

impl Speaker {
    pub fn new(on: bool, volume: f64) -> Self {
        let mix = Arc::new(Mix::default());
        let (orders, inbox) = channel();
        let maker = mix.clone();
        std::thread::spawn(move || Maker::new(maker).run(inbox));
        let speaker = Self { orders, mix, on, purr: 0.0 };
        speaker.mix.volume.store(((volume / FULL_VOLUME) as f32).to_bits(), Ordering::Relaxed);
        speaker
    }

    pub fn turn(&mut self, on: bool, skin: &'static Skin) {
        self.play(Sound::Hush, skin);
        self.on = on;
    }

    pub fn play(&mut self, sound: Sound, skin: &'static Skin) {
        let quiet = f32::from_bits(self.mix.volume.load(Ordering::Relaxed)) < 0.014;
        if self.on && !quiet {
            let _ = self.orders.send(Order::Play(sound, skin));
        }
        if sound == Sound::Hush {
            self.purr = 0.0;
        }
    }

    /// Keeps purring as loud as `level` (0 to 1) says, until that is 0.
    pub fn purr(&mut self, level: f64, species: Species) {
        let level = if level < 0.12 { 0.0 } else { level };
        if self.on && ((level - self.purr).abs() >= 0.03 || (level == 0.0) != (self.purr == 0.0)) {
            self.purr = level;
            let _ = self.orders.send(Order::Purr(level, species));
        }
    }
}

/// What a voice is, so that it can be found again.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Once,
    Purr(Species),
    Doze,
}

/// A sound that plays.
struct Voice {
    kind: Kind,
    samples: Arc<Vec<f32>>,
    at: f64,
    step: f64, // samples it moves on for each one that is heard
    wait: f64, // samples until it starts
    gain: f64,
    goal: f64, // what the gain moves to,
    ease: f64, // and how quickly
    ends: Option<f64>, // samples until it stops, whatever is left of it
}

impl Voice {
    /// Moves the gain to `goal`, most of the way within `seconds`.
    fn fade(&mut self, goal: f64, seconds: f64) {
        self.goal = goal;
        self.ease = 1.0 - (-1.0 / (seconds * RATE)).exp();
    }

    fn end(&mut self, seconds: f64, after: f64) {
        self.fade(0.0, seconds);
        self.ends = Some(after * RATE);
        self.kind = Kind::Once; // nobody looks for it any more
    }

    /// Adds it to what is heard. False once it is over.
    fn play(&mut self, out: &mut [f32]) -> bool {
        let loops = matches!(self.kind, Kind::Purr(_)) || self.ends.is_some();
        let count = self.samples.len();
        for x in out {
            if self.wait > 0.0 {
                self.wait -= 1.0;
                continue;
            }
            if let Some(left) = &mut self.ends {
                *left -= 1.0;
                if *left <= 0.0 {
                    return false;
                }
            }
            let i = self.at as usize;
            if i + 1 >= count && !loops {
                return false;
            }
            let (a, b) = (self.samples[i % count], self.samples[(i + 1) % count]);
            *x += ((a as f64 + (b - a) as f64 * (self.at - i as f64)) * self.gain) as f32;
            self.gain += (self.goal - self.gain) * self.ease;
            self.at += self.step;
            if loops && self.at >= count as f64 {
                self.at -= count as f64;
            }
        }
        true
    }
}

#[derive(Default)]
struct Mix {
    playing: Mutex<Playing>,
    volume: AtomicU32, // the bits of an f32
}

#[derive(Default)]
struct Playing {
    voices: Vec<Voice>,
    open: bool, // someone is mixing them
}

/// Makes the sounds and hands them over.
struct Maker {
    mix: Arc<Mix>,
    dice: Dice,
    takes: HashMap<String, (Vec<Arc<Vec<f32>>>, usize)>, // and which one was heard last
    skin: &'static str,
}

impl Maker {
    fn new(mix: Arc<Mix>) -> Self {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.subsec_nanos());
        Self { mix, dice: Dice(seed), takes: HashMap::new(), skin: "" }
    }

    fn run(mut self, inbox: Receiver<Order>) {
        for order in inbox {
            match order {
                Order::Play(sound, skin) => self.play(sound, skin),
                Order::Purr(level, species) => self.purr(level, species),
            }
        }
    }

    /// The next version of a sound: a new one until there are enough, then any but the last one.
    fn take(&mut self, name: String, most: usize, make: impl FnOnce(&mut Dice, usize) -> Vec<f32>) -> Arc<Vec<f32>> {
        let (list, last) = self.takes.entry(name).or_default();
        if list.len() < most {
            list.push(Arc::new(make(&mut self.dice, list.len())));
            *last = list.len() - 1;
        } else if most > 1 {
            *last = (*last + 1 + (self.dice.roll() * (most - 1) as f64) as usize) % most;
        }
        list[*last].clone()
    }

    fn play(&mut self, sound: Sound, skin: &'static Skin) {
        if self.skin != skin.id {
            self.takes.clear(); // most were in the voice of the last one
            self.skin = skin.id;
        }
        let r = RATE;
        let mut wait = 0.0;
        let samples = match sound {
            Sound::Hush => return self.change(|voices| {
                stop_purr(voices);
                stop_doze(voices);
            }),
            Sound::StopDoze => return self.change(stop_doze),
            Sound::Doze(asleep) => {
                let samples = self.take("doze".into(), TAKES, |dice, _| voices::doze(LOW_RATE, dice, skin.species, asleep));
                self.change(stop_doze);
                return self.start(Voice { step: LOW_RATE / RATE, kind: Kind::Doze, ..voice(samples) });
            }
            Sound::Greeting => self.take("greeting".into(), TAKES, |dice, n| voices::greeting(r, dice, skin, n)),
            Sound::Hello => {
                wait = 0.22;
                self.take("hello".into(), TAKES, |dice, n| voices::hello(r, dice, skin, n))
            }
            Sound::Tap { both } => self.take(format!("tap {both}"), TAKES, |dice, _| voices::tap(r, dice, both)),
            Sound::Grab => self.take("grab".into(), TAKES, |dice, _| voices::grab(r, dice)),
            Sound::LetGo => self.take("let go".into(), TAKES, |dice, _| voices::let_go(r, dice)),
            Sound::Landing => self.take("landing".into(), TAKES, |dice, _| voices::landing(r, dice)),
            Sound::Tumble(speed) => {
                let pace = (speed.clamp(0.0, 1.0) * 3.0).round();
                self.take(format!("tumble {pace}"), TAKES, |dice, _| voices::tumble(r, dice, pace / 3.0))
            }
            Sound::Dash => self.take("dash".into(), TAKES, |dice, _| voices::dash(r, dice)),
            Sound::Dizzy(fall) => self.take("dizzy".into(), TAKES, |dice, _| voices::dizzy(r, dice, skin, fall)),
        };
        let step = self.dice.between(0.98, 1.02);
        self.start(Voice { step, wait: wait * RATE, ..voice(samples) });
    }

    fn purr(&mut self, level: f64, species: Species) {
        let loud = 0.35 + 0.65 * level;
        let mut found = false;
        self.change(|voices| {
            if level == 0.0 {
                return stop_purr(voices);
            }
            for voice in voices.iter_mut().filter(|v| matches!(v.kind, Kind::Purr(_))) {
                if voice.kind == Kind::Purr(species) {
                    voice.fade(loud, PURR_FADE);
                    found = true;
                } else {
                    voice.end(PURR_FADE, PURR_FADE * 6.0);
                }
            }
        });
        if level > 0.0 && !found {
            let samples = self.take(format!("purr {species:?}"), 1, |dice, _| voices::purr_loop(LOW_RATE, dice, species));
            let mut voice = Voice { kind: Kind::Purr(species), step: LOW_RATE / RATE, gain: 0.0, ..voice(samples) };
            voice.fade(loud, PURR_FADE);
            self.start(voice);
        }
    }

    fn change(&self, how: impl FnOnce(&mut [Voice])) {
        if let Ok(mut playing) = self.mix.playing.lock() {
            how(&mut playing.voices);
        }
    }

    fn start(&self, voice: Voice) {
        let Ok(mut playing) = self.mix.playing.lock() else { return };
        playing.voices.push(voice);
        if !std::mem::replace(&mut playing.open, true) {
            let mix = self.mix.clone();
            std::thread::spawn(move || {
                if unsafe { mix_until_quiet(&mix) }.is_err() {
                    // No speakers, or they were unplugged. The next sound tries again
                    if let Ok(mut playing) = mix.playing.lock() {
                        *playing = Playing::default();
                    }
                }
            });
        }
    }
}

fn voice(samples: Arc<Vec<f32>>) -> Voice {
    Voice { kind: Kind::Once, samples, at: 0.0, step: 1.0, wait: 0.0, gain: 1.0, goal: 1.0, ease: 0.0, ends: None }
}

fn stop_purr(voices: &mut [Voice]) {
    voices.iter_mut().filter(|v| matches!(v.kind, Kind::Purr(_))).for_each(|v| v.end(PURR_FADE, PURR_FADE * 6.0));
}

fn stop_doze(voices: &mut [Voice]) {
    voices.iter_mut().filter(|v| v.kind == Kind::Doze).for_each(|v| v.end(0.05, 0.3));
}

/// Hands everything that plays to Windows, until nothing has for a while.
unsafe fn mix_until_quiet(mix: &Mix) -> Result<()> {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let client: IAudioClient = devices.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
    let format = WAVEFORMATEX {
        wFormatTag: 3, // floats
        nChannels: 1,
        nSamplesPerSec: RATE as u32,
        nAvgBytesPerSec: RATE as u32 * 4,
        nBlockAlign: 4,
        wBitsPerSample: 32,
        cbSize: 0,
    };
    let how = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    client.Initialize(AUDCLNT_SHAREMODE_SHARED, how, 0, 0, &format, None)?;
    let bell = Bell(CreateEventW(None, false, false, None)?);
    client.SetEventHandle(bell.0)?;
    let room = client.GetBufferSize()?;
    let speakers: IAudioRenderClient = client.GetService()?;
    let mut started = false;
    let mut heard_at = Instant::now();
    loop {
        let free = room - client.GetCurrentPadding()?;
        if free > 0 {
            let buffer = speakers.GetBuffer(free)?;
            let out = std::slice::from_raw_parts_mut(buffer as *mut f32, free as usize);
            out.fill(0.0);
            let Ok(mut playing) = mix.playing.lock() else { return Ok(()) };
            if !playing.voices.is_empty() {
                heard_at = Instant::now();
            }
            playing.voices.retain_mut(|voice| voice.play(out));
            let over = heard_at.elapsed() > LINGER;
            playing.open = !over;
            drop(playing);
            let volume = f32::from_bits(mix.volume.load(Ordering::Relaxed));
            out.iter_mut().for_each(|x| *x = (*x * volume).clamp(-1.0, 1.0));
            speakers.ReleaseBuffer(free, 0)?;
            if over {
                return client.Stop();
            }
        }
        if !started {
            client.Start()?;
            started = true;
        }
        if WaitForSingleObject(bell.0, 1000) != WAIT_OBJECT_0 {
            client.GetCurrentPadding()?; // says so if the speakers are gone
        }
    }
}

struct Bell(HANDLE);

impl Drop for Bell {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
