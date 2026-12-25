// node tests/perf/audio.mjs [folder] [scenes] — actual browser decoder and graph. No speakers or station requests. With a folder,
// the scenes are saved there as WAV files; it also runs on older versions of the sound, for a before and after.
import { spawnSync } from 'node:child_process';
import { existsSync, readdirSync } from 'node:fs';
import { chromium } from '@playwright/test';
import { createServer } from 'vite';
import { fft, peak, rms, seam } from '../../pipeline/audio/dsp.ts';

const rate = 48000, [, , folder, ...only] = process.argv;
const db = (x) => (20 * Math.log10(x + 1e-10)).toFixed(1);
const server = await createServer({ server: { host: '127.0.0.1', port: 0 }, logLevel: 'error' });
await server.listen();
const chrome = process.env.CHROME ?? '/usr/bin/google-chrome-stable';
const browser = await chromium.launch({ executablePath: existsSync(chrome) ? chrome : undefined });
try {
  const page = await browser.newPage();
  await page.route('**/meter.html', (r) => r.fulfill({ contentType: 'text/html', body: '<title>Audio</title>' }));
  await page.goto(server.resolvedUrls.local[0] + 'meter.html');
  await page.exposeFunction('measure', (name, data, bounds) => {
    const channels = data.map((s) => {
      const b = Buffer.from(s, 'base64');
      return new Float32Array(b.buffer, b.byteOffset, b.length / 4);
    });
    const x = channels[0], top = Math.max(...channels.map(peak));
    if (!Number.isFinite(top) || top >= 1 || top === 0) throw Error(`${name}: peak ${top}`);
    let note = '';
    if (bounds) {
      const jumps = channels.map((c) => seam(c.subarray(Math.round(bounds[0] * rate), Math.round(bounds[1] * rate))));
      note = ` wrap ${db(Math.max(...jumps.map((s) => s.wrap)))} dBFS (${Math.round(100 * Math.max(...jumps.map((s) => s.wrap / s.inside)))}% of max internal step)`;
      if (jumps.some((s) => s.wrap > s.inside * 0.1)) throw Error(name + note);
    }
    if (!bounds && name.includes(':')) {
      if (name.startsWith('mix:') && peak(x.subarray(15.75 * rate)) > 0.0001) throw Error(name + ': pause still audible');
      const stereo = new Float32Array(x.length * 2);
      for (let i = 0; i < stereo.length; i++) stereo[i] = channels[i % 2][i >> 1];
      if (folder) spawnSync('ffmpeg', ['-v', 'error', '-y', '-f', 'f32le', '-ar', String(rate), '-ac', '2', '-i', '-', `${folder}/${name.replace(':', '-')}.wav`], { input: Buffer.from(stereo.buffer) });
      const summary = spawnSync('ffmpeg', ['-hide_banner', '-nostats', '-f', 'f32le', '-ar', String(rate), '-ac', '2', '-i', '-', '-af', 'ebur128=framelog=verbose', '-f', 'null', '-'], {
        input: Buffer.from(stereo.buffer), stdio: ['pipe', 'ignore', 'pipe'],
      });
      if (summary.status !== 0) throw Error(summary.stderr.toString());
      const lufs = summary.stderr.toString().match(/I:\s+([-\d.]+) LUFS/)[1];
      // 250 ms windows over the moving section, excluding the starter, idle and pause.
      const levels = [], spectrum = new Float64Array(8192);
      for (let i = 4 * rate; i < 13 * rate; i += rate / 4) {
        levels.push(+db(rms(x.subarray(i, i + rate / 4))));
        const re = Float64Array.from(spectrum, (_, j) => x[i + j] * Math.sin(Math.PI * j / spectrum.length) ** 2);
        const im = new Float64Array(re.length);
        fft(re, im);
        for (let j = 0; j < re.length / 2; j++) spectrum[j] += re[j] ** 2 + im[j] ** 2;
      }
      const sum = (lo, hi) => spectrum.slice(Math.round(lo * spectrum.length / rate), Math.round(hi * spectrum.length / rate)).reduce((a, b) => a + b, 0);
      const bands = [30, 160, 1000, 5000, 16000];
      const step = Math.max(...levels.slice(1).map((v, i) => Math.abs(v - levels[i])));
      const pct = bands.slice(1).map((hi, i) => Math.round(100 * sum(bands[i], hi) / sum(0, 24000)));
      note = ` ${lufs} LUFS; moving ${Math.min(...levels)}..${Math.max(...levels)} dBFS; max 250ms change ${step.toFixed(1)} dB; bands % ${pct.join('/')}`;
    }
    console.log(`${name.padEnd(18)} n=${x.length} rms ${db(rms(x))} peak ${db(top)}${note}`);
  });
  await page.evaluate(async ([names, only]) => {
    const wanted = (name) => !only.length || only.includes(name);
    const { buildSound } = await import('/src/core/sound.ts');
    const { loadAudio, loopBounds, PAD } = await import('/src/core/audio.ts');
    const { loadEngines } = await import('/src/core/ride-sound.ts').catch(() => ({}));
    const decode = new OfflineAudioContext(2, 1, 48000);
    const clips = new Map(await Promise.all(names.map(async (name) => [name, await loadAudio(decode, name)])));
    const send = (name, b, bounds) => window.measure(name, Array.from({ length: b.numberOfChannels }, (_, i) => new Uint8Array(b.getChannelData(i).buffer).toBase64()), bounds);
    for (const [name, b] of only.length ? [] : clips) {
      if (!b) throw Error(`decode ${name}`);
      const start = name === 'bike-horn' ? 0.2 : name === 'car-horn' ? 0.14 : PAD;
      const loop = /^(bike-(?!start)|car-|plane-|wind|town|lake|hills|temple|tyres|roll-|squeal|skid|rain|pass-|bazaar|cafes|aarti|night|frogs)/.test(name);
      await send(name, b, loop ? loopBounds(b, start) : null);
    }
    for (const [vehicle, max, name] of [[0, 20, 'bike'], [1, 33, 'car'], [2, 55, 'plane'], [3, 2, 'walk'], [4, 3, 'boat'], [0, 20, 'stress'], [1, 33, 'radio'], [3, 1.4, 'hills'], [0, 0, 'speech'], [2, 55, 'feedback'], [1, 0, 'horn']]) {
      if (!wanted(name)) continue;
      const c = new OfflineAudioContext(2, 16 * 48000, 48000);
      await loadEngines?.(c);
      const graph = buildSound(c, clips);
      graph.levels(name === 'stress' ? { on: true, music: 1, effects: 1 } : { on: true, music: 0.6, effects: 0.7 }, 0);
      graph.fade(true, 0);
      if (name === 'stress') graph.water([[0, 0, 10, 0, 10, 10]]);
      if (name === 'hills') graph.water([], [[320, 0, 650, 10]]);
      if (name === 'speech') {
        const buffer = await c.decodeAudioData(await (await fetch('/voices/shop-1.mp3')).arrayBuffer());
        const p = new PannerNode(c, { panningModel: 'HRTF', refDistance: 4, positionX: 3, positionZ: -4 });
        p.connect(graph.speech);
        const src = new AudioBufferSourceNode(c, { buffer });
        src.connect(p);
        src.start(6);
      }
      for (let i = 0; i < 15 * 60; i++) {
        const t = i / 60, speed = max * Math.max(0, Math.min((t - 3) / 6, 1, (14 - t) / 3));
        graph.update([0, vehicle === 2 ? speed * 5 : 0, 0, speed, 0, vehicle], t, 1 / 60, name === 'radio', name === 'speech' && t >= 6 && t < 8);
        if ((name === 'stress' || name === 'horn') && i === 360) graph.horn(t);
        if ((name === 'feedback' || name === 'stress') && i % 120 === 0 && i >= 120 && i <= 720) {
          graph.cue(['airport', 'ring', 'chat', 'toast', 'finish', 'rupees'][i / 120 - 1], t);
        }
        if (i === 600) graph.hornUp();
      }
      graph.fade(false, 15);
      await send(`mix:${name}`, await c.startRendering(), null);
    }
    // Fixed scenes on the engine's full `state()`: a scooter as engine/sim/src/motor.rs turns it, and boots on the ground.
    const smooth = (x) => { x = Math.min(1, Math.max(0, x)); return x * x * (3 - 2 * x); };
    const scenes = {
      // Idle, flat out, half throttle, shut, the brake; two bumps on the way.
      lakeside: { hand: (t) => (t < 2.5 ? [0, 0] : t < 7 ? [1, 0] : t < 10.5 ? [0.45, 0] : t < 12.5 ? [0, 0] : [0, 1]), events: [[6, 31, 1.4, 0], [9, 31, 2.8, 0]] },
      // A wet bend taken too fast: the tyres let go from 7 to 9 s.
      wet: { hand: (t) => (t < 1 ? [0, 0] : t < 7 ? [1, 0] : [0.3, 0]), wetness: 0.8, slip: (t) => smooth((t - 7) / 0.4) * smooth((9 - t) / 0.6) * 0.7, events: [] },
      // The same bend dry.
      dry: { hand: (t) => (t < 1 ? [0, 0] : t < 7 ? [1, 0] : [0.3, 0]), slip: (t) => smooth((t - 7) / 0.4) * smooth((9 - t) / 0.6) * 0.7, events: [] },
      // Off the road onto gravel at 5 s, grass at 8 s, and into a wall at 10 s.
      crash: { hand: (t) => (t < 1 ? [0, 0] : t < 10 ? [0.7, 0] : [0, 1]), surface: (t) => (t < 5 ? 0 : t < 8 ? 2 : 3), shake: (t) => (t < 5 ? 0.05 : 0.5), wall: 10, events: [[5, 31, 1.6, 2]] },
      // On foot: paving, the jetty, grass, then a run over temple stone with a jump.
      ground: { foot: (t) => (t < 11 ? 1.5 : 3.8), surface: (t) => (t < 4 ? 1 : t < 7.5 ? 4 : t < 11 ? 3 : 7), jump: 13, events: [] },
    };
    // Everyone else, as the engine's `sounds_near()` has them: [id, kind, x, z, speed, heading] at the moment each is abreast.
    const EAST = -Math.PI / 2, WEST = Math.PI / 2, NORTH = 0, SOUTH = Math.PI;
    Object.assign(scenes, {
      // Standing on the kerb: a scooter from the left, a motorbike from the right, a microbus, an electric car, a petrol car.
      kerb: { foot: () => 0, surface: () => 1, events: [], others: [[4, 1, 0, 0, -3, 9, EAST], [6.5, 2, 1, 0, -6, 12, WEST], [9, 3, 4, 0, -3, 8, EAST], [11, 4, 3, 0, -6, 11, WEST], [13, 5, 2, 0, -3, 11, EAST]] },
      // Riding at 6 m/s: overtaken by a motorbike that says so first, and a bus the other way.
      overtaken: { hand: (t) => (t < 1 ? [0, 0] : [0.28, 0]), events: [], near: [[8, 11, 1, 2, 11, NORTH], [11, 12, 4, 3, 9, SOUTH]] },
      // On the shore: two boats go by.
      boats: { foot: () => 0, surface: () => 2, events: [], lake: true, others: [[5, 1000, 5, 0, -7, 1.6, EAST], [10, 1001, 5, 4, -12, 1.4, WEST]] },
      // Places at their hours, standing still: dusk at the ghat, an evening by the cafés, noon in the bazaar, night on the shore, dawn in the hills.
      ghat: { foot: () => 0, surface: () => 7, events: [], lake: true, place: 'aarti', air: { night: 0.3, rain: 0, hour: 18.5 } },
      cafes: { foot: () => 0, surface: () => 1, events: [], place: 'cafes', air: { night: 1, rain: 0, hour: 20 } },
      bazaar: { foot: () => 0, surface: () => 1, events: [], place: 'bazaar', air: { night: 0, rain: 0, hour: 12 } },
      shore: { foot: () => 0, surface: () => 3, events: [], lake: true, wetness: 0.6, air: { night: 1, rain: 0, hour: 22, windX: 2 } },
      dawn: { foot: () => 0, surface: () => 3, events: [], far: true, air: { night: 0.1, rain: 0, hour: 6, windX: 4 } },
      // A wet night in the street, and a stroke of lightning.
      rain: { foot: () => 0, surface: () => 1, events: [], wetness: 1, air: { night: 1, rain: 0.8, hour: 21, windX: 6, strike: 0, strikeDistance: 1200, strikeBearing: 1 }, storm: 3, others: [[6, 1, 0, 0, -3, 8, EAST], [10, 3, 2, 0, -5, 9, WEST]] },
    });
    for (const [name, s] of Object.entries(scenes)) {
      if (!wanted(name)) continue;
      const c = new OfflineAudioContext(2, 16 * 48000, 48000);
      await loadEngines?.(c);
      // As live: the start's recordings first, the rest a moment later.
      const early = new Map([...clips].filter(([n]) => !n.startsWith('pass-') && n !== 'rain')), graph = buildSound(c, early);
      for (const [n, b] of clips) if (!early.has(n) && early.set(n, b)) graph.arrived?.(n);
      if (s.lake) graph.water([[-200, -200, 200, -200, 200, -2, -200, -2]], [[-500, 300, 500, 300]]);
      if (s.place) graph.water([], [], [{ sound: s.place, x: 20, z: 0, radius: 200 }]);
      if (s.far) graph.water([], [[600, 0, 900, 0]]);
      graph.levels({ on: true, music: 0.6, effects: 0.7 }, 0);
      graph.fade(true, 0);
      let z = 0;
      let v = 0, rpm = 1650, throttle = 0;
      const dt = 1 / 60;
      for (let i = 0; i < 15 * 60; i++) {
        const t = i * dt, [hand, brake] = s.hand?.(t) ?? [0, 0], turning = (v / 0.255) * (60 / (2 * Math.PI));
        throttle += (hand - throttle) * (1 - Math.exp(-dt * (hand < throttle ? 22 : 12)));
        const ratio = Math.min(24, Math.max(8.6, (3300 + 3752 * throttle) / Math.max(1, turning)));
        const goal = Math.max(turning * ratio, 1650 + 2046 * smooth(throttle * 2.5));
        rpm += (goal - rpm) * (1 - Math.exp(-dt * (goal > rpm ? 11 : 8)));
        v = Math.max(0, v + ((throttle * 9 * ratio * 0.88) / 0.255 / 170 - 0.0035 * v * v - 0.2 - brake * 5) * dt);
        if (s.wall && Math.abs(t - s.wall) < dt / 2) {
          graph.event?.(30, v, 0, t);
          v = 0;
        }
        for (const [at, kind, a, b] of s.events) if (Math.abs(t - at) < dt / 2) graph.event?.(kind, a, b, t);
        const speed = s.foot ? s.foot(t) : v, air = t - (s.jump ?? 99), y = air > 0 && air < 0.8 ? 4 * air - 5 * air * air : 0;
        if (!s.foot) z -= v * dt;
        if (s.storm && t > s.storm) s.air.strike = 1;
        if (i % 6 === 0 && !globalThis.alone) {
          const near = (s.others ?? s.near ?? []).map(([at, id, kind, x, off, pace, h]) => {
            const along = (t - at) * pace, meet = s.near ? -6.3 * (at - 1.5) : 0;
            return [id, kind, x - Math.sin(h) * along, 0, (s.near ? meet : off) - Math.cos(h) * along, pace, h, kind === 5 ? (t / 1.25) % 1 : 0];
          });
          graph.near?.(near.filter((r) => Math.hypot(r[2], r[4] - z) < 140).flat(), t);
        }
        graph.update([0, y, s.near ? z : 0, speed, 0, s.foot ? 3 : 0, 0, throttle, s.foot ? 0 : rpm, 1, s.slip?.(t) ?? 0, s.surface?.(t) ?? 0, s.shake?.(t) ?? 0.05, brake, s.wetness ?? 0, 2], t, dt, false, false, s.air);
      }
      graph.fade(false, 15);
      await send(`mix:${name}`, await c.startRendering(), null);
    }
  }, [readdirSync('public/audio').map((f) => f.slice(0, -4)), only]);
} finally {
  await browser.close();
  await server.close();
}
