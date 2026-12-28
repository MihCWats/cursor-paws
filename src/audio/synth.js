// Plays the pet's sounds (made in voices.js). The audio engine sleeps whenever nothing plays, so that sounds cost no CPU
// in between.

import { dash, dizzy, doze, grab, greeting, hello, landing, letGo, purrLoop, tap, tumble } from './voices.js';

const TAKES = 5; // how many versions of a sound are kept, made the first times it plays
const PURR_FADE = 0.16; // seconds
const LOW_RATE = 16000; // samples a second for purring and snoring. There is nothing high in them, and fewer are made faster

export class CatSynth {
  constructor() {
    this.ctx = null;
    this.out = null;
    this.enabled = true;
    this.volume = 0.75;
    this.takes = new Map();
    this.purring = null; // { voice, source, gain, level }
    this.dozing = null; // { source, gain }
    this.playing = 0;
    this.restTimer = null;
  }

  setEnabled(flag) {
    this.enabled = Boolean(flag);
    if (!this.enabled) this.hush();
  }

  setVolume(vol) {
    this.volume = Math.max(0, Math.min(1, vol));
    if (this.out) this.out.gain.value = this.volume / 0.75;
  }

  /** Someone you just picked says hello. */
  playGreeting(voice, id) {
    this._play(`greeting ${voice} ${id}`, (rate, take) => greeting(rate, voice, id, take));
  }

  /** It peeks back in. */
  playHello(voice, id) {
    this._play(`hello ${voice} ${id}`, (rate, take) => hello(rate, voice, id, take), 0.22);
  }

  playTap(both = false) {
    this._play(both ? 'both paws' : 'paw', (rate) => tap(rate, both));
  }

  /** It got hold of what you drag. */
  playGrab() {
    this._play('grab', grab);
  }

  playLetGo() {
    this._play('let go', letGo);
  }

  playLanding() {
    this._play('landing', landing);
  }

  /** `speed` 0 to 1 */
  playTumble(speed) {
    const pace = Math.round(Math.max(0, Math.min(1, speed)) * 3) / 3;
    this._play(`tumble ${pace}`, (rate) => tumble(rate, pace));
  }

  playDash() {
    this._play('dash', dash);
  }

  /** `fall`: seconds until it falls over */
  playDizzy(voice, id, fall) {
    this._play(`dizzy ${voice} ${id}`, (rate) => dizzy(rate, voice, id, fall));
  }

  /** It falls asleep, `asleep` seconds from now. */
  playDoze(voice, asleep) {
    const ctx = this._wake();
    if (!ctx) return;
    this.stopDoze();
    const source = ctx.createBufferSource();
    source.buffer = this._take(`doze ${voice}`, (rate) => doze(rate, voice, asleep), TAKES, LOW_RATE);
    const gain = ctx.createGain();
    source.connect(gain).connect(this.out);
    source.start();
    this._count(source);
    this.dozing = { source, gain };
  }

  /** Something woke it. */
  stopDoze() {
    if (!this.dozing) return;
    const { source, gain } = this.dozing;
    this.dozing = null;
    gain.gain.setTargetAtTime(0, this.ctx.currentTime, 0.05);
    source.stop(this.ctx.currentTime + 0.3);
  }

  /** Ends whatever would go on by itself. */
  hush() {
    this.stopPurr();
    this.stopDoze();
  }

  /** Keeps purring as loud as `level` (0 to 1) says, until that is 0. */
  purr(level, voice) {
    if (level < 0.12 || !this.enabled) {
      this.stopPurr();
      return;
    }
    if (this.purring?.voice !== voice) {
      this.stopPurr();
      const ctx = this._wake();
      if (!ctx) return;
      const source = ctx.createBufferSource();
      source.buffer = this._take(`purr ${voice}`, (rate) => purrLoop(rate, voice), 1, LOW_RATE);
      source.loop = true;
      const gain = ctx.createGain();
      gain.gain.value = 0;
      source.connect(gain).connect(this.out);
      source.start();
      this._count(source);
      this.purring = { voice, source, gain, level: 0 };
    }
    if (Math.abs(level - this.purring.level) < 0.03) return;
    this.purring.level = level;
    this.purring.gain.gain.setTargetAtTime(0.35 + 0.65 * level, this.ctx.currentTime, PURR_FADE);
  }

  stopPurr() {
    if (!this.purring) return;
    const { source, gain } = this.purring;
    this.purring = null;
    gain.gain.cancelScheduledValues(this.ctx.currentTime);
    gain.gain.setTargetAtTime(0, this.ctx.currentTime, PURR_FADE);
    source.stop(this.ctx.currentTime + PURR_FADE * 6);
  }

  _play(name, make, delay = 0) {
    const ctx = this._wake();
    if (!ctx) return;
    const source = ctx.createBufferSource();
    source.buffer = this._take(name, make, TAKES);
    source.playbackRate.value = 0.98 + Math.random() * 0.04;
    source.connect(this.out);
    source.start(ctx.currentTime + delay);
    this._count(source);
  }

  /** The next version of a sound: a new one until there are enough, then any but the last one. */
  _take(name, make, most, rate = this.ctx.sampleRate) {
    const kept = this.takes.get(name) ?? { list: [], last: -1 };
    this.takes.set(name, kept);
    if (kept.list.length < most) {
      const samples = make(rate, kept.list.length);
      const buffer = this.ctx.createBuffer(1, samples.length, rate);
      buffer.copyToChannel(samples, 0);
      kept.last = kept.list.push(buffer) - 1;
    } else if (most > 1) {
      kept.last = (kept.last + 1 + Math.floor(Math.random() * (most - 1))) % most;
    }
    return kept.list[kept.last];
  }

  _wake() {
    if (!this.enabled || this.volume <= 0.01) return null;
    if (!this.ctx) {
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      if (!AudioCtx) return null;
      this.ctx = new AudioCtx();
      this.out = this.ctx.createGain();
      this.out.gain.value = this.volume / 0.75;
      this.out.connect(this.ctx.destination);
    }
    clearTimeout(this.restTimer);
    if (this.ctx.state === 'suspended') this.ctx.resume().catch(() => {});
    return this.ctx;
  }

  /** Lets the audio engine sleep again a little after the last sound. */
  _count(source) {
    this.playing++;
    source.onended = () => {
      this.playing--;
      if (this.playing > 0) return;
      clearTimeout(this.restTimer);
      this.restTimer = setTimeout(() => {
        if (this.playing === 0) this.ctx.suspend().catch(() => {});
      }, 1500);
    };
  }
}
