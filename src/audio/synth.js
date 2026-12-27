// Warm, soft, natural Web Audio API synthesizer for per-species voices & tactile plush SFX

export class CatSynth {
  constructor() {
    this.ctx = null;
    this.enabled = true;
    this.volume = 0.75;
    this._noiseBuf = null;
  }

  _ensureCtx() {
    if (!this.enabled) return null;
    if (!this.ctx) {
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      if (!AudioCtx) return null;
      this.ctx = new AudioCtx();
    }
    if (this.ctx.state === 'suspended') {
      this.ctx.resume().catch(() => {});
    }
    return this.ctx;
  }

  _getNoiseBuffer(ctx) {
    if (this._noiseBuf && this._noiseBuf.sampleRate === ctx.sampleRate) {
      return this._noiseBuf;
    }
    const len = Math.floor(ctx.sampleRate * 0.6);
    const buf = ctx.createBuffer(1, len, ctx.sampleRate);
    const data = buf.getChannelData(0);
    // Soft pink-ish filtered noise
    let b0 = 0, b1 = 0, b2 = 0;
    for (let i = 0; i < len; i++) {
      const white = Math.random() * 2 - 1;
      b0 = 0.997 * b0 + white * 0.029;
      b1 = 0.985 * b1 + white * 0.032;
      b2 = 0.950 * b2 + white * 0.048;
      data[i] = (b0 + b1 + b2 + white * 0.015) * 2.2;
    }
    this._noiseBuf = buf;
    return buf;
  }

  setEnabled(flag) {
    this.enabled = Boolean(flag);
  }

  setVolume(vol) {
    this.volume = Math.max(0, Math.min(1, vol));
  }

  playVoice(voice = 'cat', pitchScale = 1) {
    switch (voice) {
      case 'fox': return this._playFoxYip(pitchScale);
      case 'bunny': return this._playBunnySqueak(pitchScale);
      case 'dog': return this._playDogWoof(pitchScale);
      case 'bear': return this._playBearGrr(pitchScale);
      default: return this.playMeow(pitchScale);
    }
  }

  /**
   * Warm, sweet dual-formant kitten meow with gentle vibrato and soft breathiness.
   */
  playMeow(pitchScale = 1) {
    const ctx = this._ensureCtx();
    if (!ctx || this.volume <= 0.01) return;

    const now = ctx.currentTime;
    const dur = 0.44;
    const base = 520 * pitchScale * (0.95 + Math.random() * 0.1);

    // Warm triangle + sine sub-harmonic (much smoother than raw sawtooth)
    const osc1 = ctx.createOscillator();
    const osc2 = ctx.createOscillator();
    osc1.type = 'triangle';
    osc2.type = 'sine';

    // Gentle pitch vibrato for natural vocal warmth
    const vib = ctx.createOscillator();
    const vibGain = ctx.createGain();
    vib.frequency.setValueAtTime(6.2, now);
    vibGain.gain.setValueAtTime(11, now);
    vib.connect(vibGain);
    vibGain.connect(osc1.frequency);

    // Natural "m-ee-oww" contour
    osc1.frequency.setValueAtTime(base * 0.86, now);
    osc1.frequency.exponentialRampToValueAtTime(base * 1.22, now + 0.11);
    osc1.frequency.exponentialRampToValueAtTime(base * 1.06, now + 0.25);
    osc1.frequency.exponentialRampToValueAtTime(base * 0.72, now + dur);

    osc2.frequency.setValueAtTime(base * 1.72, now);
    osc2.frequency.exponentialRampToValueAtTime(base * 2.44, now + 0.11);
    osc2.frequency.exponentialRampToValueAtTime(base * 1.44, now + dur);

    // Dual parallel vowel formant filters ("ee" -> "aa" -> "oo")
    const f1 = ctx.createBiquadFilter();
    f1.type = 'bandpass';
    f1.Q.setValueAtTime(2.8, now);
    f1.frequency.setValueAtTime(920 * pitchScale, now);
    f1.frequency.exponentialRampToValueAtTime(1150 * pitchScale, now + 0.14);
    f1.frequency.exponentialRampToValueAtTime(620 * pitchScale, now + dur);

    const f2 = ctx.createBiquadFilter();
    f2.type = 'bandpass';
    f2.Q.setValueAtTime(3.6, now);
    f2.frequency.setValueAtTime(2150 * pitchScale, now);
    f2.frequency.exponentialRampToValueAtTime(1480 * pitchScale, now + 0.22);
    f2.frequency.exponentialRampToValueAtTime(980 * pitchScale, now + dur);

    // Subtle breathy air layer
    const breath = ctx.createBufferSource();
    breath.buffer = this._getNoiseBuffer(ctx);
    const breathGain = ctx.createGain();
    breathGain.gain.setValueAtTime(0.03 * this.volume, now);

    const g2 = ctx.createGain();
    g2.gain.value = 0.22;

    const master = ctx.createGain();
    const peak = 0.24 * this.volume;
    master.gain.setValueAtTime(0.0001, now);
    master.gain.linearRampToValueAtTime(peak, now + 0.055);
    master.gain.setValueAtTime(peak * 0.88, now + 0.22);
    master.gain.exponentialRampToValueAtTime(0.0001, now + dur);

    osc1.connect(f1);
    osc1.connect(f2);
    osc2.connect(g2);
    g2.connect(f2);
    breath.connect(breathGain);
    breathGain.connect(f2);

    f1.connect(master);
    f2.connect(master);
    master.connect(ctx.destination);

    osc1.start(now);
    osc2.start(now);
    vib.start(now);
    breath.start(now);
    osc1.stop(now + dur + 0.03);
    osc2.stop(now + dur + 0.03);
    vib.stop(now + dur + 0.03);
    breath.stop(now + dur + 0.03);
  }

  _playFoxYip(pitchScale = 1) {
    const ctx = this._ensureCtx();
    if (!ctx || this.volume <= 0.01) return;
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    osc.type = 'triangle';
    const b = 650 * pitchScale;
    osc.frequency.setValueAtTime(b * 0.8, now);
    osc.frequency.exponentialRampToValueAtTime(b * 1.42, now + 0.07);
    osc.frequency.exponentialRampToValueAtTime(b * 0.9, now + 0.19);

    const lp = ctx.createBiquadFilter();
    lp.type = 'lowpass';
    lp.frequency.setValueAtTime(2200, now);

    const gain = ctx.createGain();
    gain.gain.setValueAtTime(0.0001, now);
    gain.gain.linearRampToValueAtTime(0.18 * this.volume, now + 0.02);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.21);

    osc.connect(lp);
    lp.connect(gain);
    gain.connect(ctx.destination);
    osc.start(now);
    osc.stop(now + 0.23);
  }

  _playBunnySqueak(pitchScale = 1) {
    const ctx = this._ensureCtx();
    if (!ctx || this.volume <= 0.01) return;
    const now = ctx.currentTime;
    for (const [d, f] of [[0, 1080], [0.1, 1240]]) {
      const osc = ctx.createOscillator();
      osc.type = 'sine';
      osc.frequency.setValueAtTime(f * pitchScale, now + d);
      osc.frequency.exponentialRampToValueAtTime(f * 1.24 * pitchScale, now + d + 0.055);
      const gain = ctx.createGain();
      gain.gain.setValueAtTime(0.0001, now + d);
      gain.gain.linearRampToValueAtTime(0.11 * this.volume, now + d + 0.018);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + d + 0.08);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(now + d);
      osc.stop(now + d + 0.09);
    }
  }

  _playDogWoof(pitchScale = 1) {
    const ctx = this._ensureCtx();
    if (!ctx || this.volume <= 0.01) return;
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    osc.type = 'triangle';
    const b = 300 * pitchScale;
    osc.frequency.setValueAtTime(b * 1.22, now);
    osc.frequency.exponentialRampToValueAtTime(b * 0.54, now + 0.15);

    const filter = ctx.createBiquadFilter();
    filter.type = 'lowpass';
    filter.frequency.setValueAtTime(920, now);
    filter.frequency.exponentialRampToValueAtTime(320, now + 0.16);

    const gain = ctx.createGain();
    gain.gain.setValueAtTime(0.0001, now);
    gain.gain.linearRampToValueAtTime(0.22 * this.volume, now + 0.018);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.17);

    osc.connect(filter);
    filter.connect(gain);
    gain.connect(ctx.destination);
    osc.start(now);
    osc.stop(now + 0.19);
  }

  _playBearGrr(pitchScale = 1) {
    const ctx = this._ensureCtx();
    if (!ctx || this.volume <= 0.01) return;
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    osc.type = 'triangle';
    osc.frequency.setValueAtTime(145 * pitchScale, now);
    osc.frequency.exponentialRampToValueAtTime(96 * pitchScale, now + 0.3);

    const filter = ctx.createBiquadFilter();
    filter.type = 'lowpass';
    filter.frequency.setValueAtTime(360, now);

    const gain = ctx.createGain();
    gain.gain.setValueAtTime(0.0001, now);
    gain.gain.linearRampToValueAtTime(0.2 * this.volume, now + 0.04);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.32);

    osc.connect(filter);
    filter.connect(gain);
    gain.connect(ctx.destination);
    osc.start(now);
    osc.stop(now + 0.34);
  }

  /**
   * Soft velvety feline purr (low-passed warm rumble + gentle 26Hz amplitude modulation), louder the happier it is (0 to 1).
   */
  playPurr(strength = 1) {
    const ctx = this._ensureCtx();
    if (!ctx || this.volume <= 0.01) return;

    const now = ctx.currentTime;
    const dur = 0.95;
    const loud = 0.4 + 0.6 * strength;

    const carrier = ctx.createOscillator();
    carrier.type = 'triangle';
    carrier.frequency.setValueAtTime(48, now);

    const noise = ctx.createBufferSource();
    noise.buffer = this._getNoiseBuffer(ctx);
    noise.loop = true;

    const noiseGain = ctx.createGain();
    noiseGain.gain.setValueAtTime(0.22, now);

    const filter = ctx.createBiquadFilter();
    filter.type = 'lowpass';
    filter.frequency.setValueAtTime(165, now);

    // 26 Hz feline purr flutter
    const am = ctx.createGain();
    am.gain.setValueAtTime(0.55, now);
    const lfo = ctx.createOscillator();
    lfo.type = 'sine';
    lfo.frequency.setValueAtTime(26, now);
    const lfoDepth = ctx.createGain();
    lfoDepth.gain.setValueAtTime(0.45, now);
    lfo.connect(lfoDepth);
    lfoDepth.connect(am.gain);

    const env = ctx.createGain();
    env.gain.setValueAtTime(0.0001, now);
    env.gain.linearRampToValueAtTime(0.22 * this.volume * loud, now + 0.18);
    env.gain.linearRampToValueAtTime(0.18 * this.volume * loud, now + 0.65);
    env.gain.exponentialRampToValueAtTime(0.0001, now + dur);

    carrier.connect(filter);
    noise.connect(noiseGain);
    noiseGain.connect(filter);
    filter.connect(am);
    am.connect(env);
    env.connect(ctx.destination);

    carrier.start(now);
    noise.start(now);
    lfo.start(now);
    carrier.stop(now + dur + 0.03);
    noise.stop(now + dur + 0.03);
    lfo.stop(now + dur + 0.03);
  }

  /**
   * Soft cushioned paw pat (cozy, gentle, non-shrill).
   */
  playSwat(isDouble = false) {
    const ctx = this._ensureCtx();
    if (!ctx || this.volume <= 0.01) return;

    const triggerTap = (delay, freq) => {
      const now = ctx.currentTime + delay;
      const osc = ctx.createOscillator();
      osc.type = 'sine';
      osc.frequency.setValueAtTime(freq, now);
      osc.frequency.exponentialRampToValueAtTime(freq * 0.45, now + 0.065);

      const gain = ctx.createGain();
      gain.gain.setValueAtTime(0.0001, now);
      gain.gain.linearRampToValueAtTime(0.11 * this.volume, now + 0.008);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.072);

      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(now);
      osc.stop(now + 0.08);
    };

    triggerTap(0, 250 + Math.random() * 35);
    if (isDouble) triggerTap(0.07, 210);
  }

  /**
   * Gentle playful dizzy tumble sound.
   */
  playDizzy() {
    const ctx = this._ensureCtx();
    if (!ctx || this.volume <= 0.01) return;

    const now = ctx.currentTime;
    const dur = 0.48;
    const osc = ctx.createOscillator();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(380, now);
    osc.frequency.linearRampToValueAtTime(560, now + 0.12);
    osc.frequency.linearRampToValueAtTime(310, now + 0.26);
    osc.frequency.exponentialRampToValueAtTime(210, now + dur);

    const gain = ctx.createGain();
    gain.gain.setValueAtTime(0.0001, now);
    gain.gain.linearRampToValueAtTime(0.095 * this.volume, now + 0.04);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + dur);

    osc.connect(gain);
    gain.connect(ctx.destination);
    osc.start(now);
    osc.stop(now + dur + 0.02);
  }

  /**
   * Muffled soft velvet roll whoosh for scroll wheel, a little brighter the faster the pet rolls (speed 0 to 1).
   */
  playRollTick(speed = 0.4) {
    const ctx = this._ensureCtx();
    if (!ctx || this.volume <= 0.01) return;

    const now = ctx.currentTime;
    const src = ctx.createBufferSource();
    src.buffer = this._getNoiseBuffer(ctx);

    const bp = ctx.createBiquadFilter();
    bp.type = 'bandpass';
    bp.Q.setValueAtTime(1.8, now);
    const pitch = 320 + 250 * Math.min(1, speed);
    bp.frequency.setValueAtTime(pitch, now);
    bp.frequency.exponentialRampToValueAtTime(pitch * 0.57, now + 0.07);

    const gain = ctx.createGain();
    gain.gain.setValueAtTime(0.0001, now);
    gain.gain.linearRampToValueAtTime(0.08 * this.volume, now + 0.015);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.075);

    src.connect(bp);
    bp.connect(gain);
    gain.connect(ctx.destination);
    src.start(now);
    src.stop(now + 0.085);
  }
}
