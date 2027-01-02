import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";

// Use the shipped module and model MessagePort's synchronous snapshot of data.
const module = new WebAssembly.Module(readFileSync(process.argv[2] ?? "assets/audio/pkg/aetherwave_audio_bg.wasm"));
const source = readFileSync("assets/audio/spectral-worklet.js", "utf8");

// Catch misspelled ABI exports even on command paths the timing tests never use.
const functions = new Set(WebAssembly.Module.exports(module)
    .filter(entry => entry.kind === "function")
    .map(entry => entry.name));
for (const name of new Set(source.match(/\bwasm\.(audio_\w+)/g)?.map(call => call.slice(5)))) {
    assert(functions.has(name), `Missing worklet WASM export: ${name}`);
}

function create(sampleRate = 48000, incompatible = false, seed) {
    let Worklet;
    const frames = [], replies = [], events = [], instruments = [];
    class AudioWorkletProcessor {
        port = { postMessage(message) {
            const copy = structuredClone(message);
            events.push(copy.type);
            if (copy.type === "harmonic-telemetry") {
                frames.push(copy.frame);
                instruments.push(copy.instrument);
            }
            if (copy.type === "command-result") replies.push(copy);
        }};
    }
    // Only override the version for the incompatible-module test.
    const Instance = incompatible ? class {
        exports = { ...new WebAssembly.Instance(module).exports, audio_telemetry_version: () => 99 };
    } : WebAssembly.Instance;
    runInNewContext(source, {
        AudioWorkletProcessor, sampleRate, WebAssembly: { Instance },
        registerProcessor(name, ctor) {
            assert.equal(name, "aetherwave-spectral");
            Worklet = ctor;
        }
    });
    const w = new Worklet({ processorOptions: { module, seed } });
    function send(type, fields = {}, status = 0) {
        w.port.onmessage({ data: { type, ...fields } });
        assert.equal(replies.pop()?.status, status);
    }
    const stereo = [new Float32Array(128), new Float32Array(128)];
    const outputs = [stereo];
    const tick = () => w.process(null, outputs);
    function render(samples) {
        while (samples >= 128) {
            assert.equal(tick(), true);
            samples -= 128;
        }
        if (samples) assert.equal(w.process(null, [[new Float32Array(samples)]]), true);
    }
    return { events, instruments, frames, send, render, tick, stereo, w };
}

// Compare actual worklet output against an identical drone without interactions.
{
    const a = create(48000, false, 42n);
    const b = create(48000, false, 42n);
    const play = (group, element) => a.w.port.onmessage({data: {type: "play-element", group, element}});
    const gain = value => [a,b].forEach(p => p.send("gain", {value}));
    const render = n => [a,b].forEach(p => p.render(n));
    const memory = a.w.memory.buffer;
    play(0, 0);
    gain(0.8);
    play(-1, 2);
    play(0, 2.5);
    render(256);
    assert.deepEqual(a.stereo, b.stereo);
    for (let group = 0; group < 12; group++) play(group, group % 7);
    render(4096);
    assert.notDeepEqual(a.stereo, b.stereo);
    assert(a.stereo.every(channel => channel.every(sample => Number.isFinite(sample) && Math.abs(sample) < 1)));
    gain(0);
    play(2, 0);
    render(22016);
    gain(0.8);
    render(4096);
    assert.deepEqual(a.stereo, b.stereo);
    assert.equal(a.w.memory.buffer, memory);
    console.log("Seeded ensemble, opt-in, mute and resume passed");
}

// A stationary pointer should keep sounding after a full one-shot or arp.
// Once released, only the unchanged drone should remain.
{
    const held = create(48000, false, 42n);
    const reference = create(48000, false, 42n);
    const send = (type, fields = {}) => held.w.port.onmessage({data: {type, ...fields}});
    const render = samples => [held, reference].forEach(p => p.render(samples));
    send("hover-element", {group: 0, element: 1});
    for (const p of [held, reference]) p.send("gain", {value: 0.8});
    render(1024);
    assert.deepEqual(held.stereo, reference.stereo);
    send("hover-element", {group: 0, element: 1});
    send("expression", {x: 0.1, y: 0.4, scroll: 0.9});
    render(48000 * 4);
    assert.notDeepEqual(held.stereo, reference.stereo);
    send("release-element");
    render(48000 * 3);
    assert.deepEqual(held.stereo, reference.stereo);
    console.log("Continuous hover and natural release passed");
}

// A render failure must never acknowledge a running engine.
{
    const p = create();
    p.send("gain", {value: 0.2});
    assert(!p.events.includes("ready"));
    assert.equal(p.w.process(null, [[new Float32Array(2049)]]), false);
    assert(p.events.includes("render-error"));
    assert(!p.events.includes("ready"));
}
{
    const p = create(48000, false, 42n);
    p.send("telemetry", {enabled:true});
    p.send("gain", {value:0.2});
    p.tick();
    assert(p.events.includes("ready"));
    const instrument = p.instruments[0];
    assert.equal(instrument.length,88);
    assert.equal(instrument[0],1);
    assert.equal(instrument[2],31);
    assert.equal(instrument[3],32);
    const view = new DataView(instrument.buffer);
    let sum = 0;
    for (let i=0; i<7; i++) {
        if (!(instrument[1] & (1<<i))) continue;
        assert(view.getFloat32(4+12*i,true)>0);
        sum += view.getFloat32(12+12*i,true);
    }
    assert(Math.abs(sum - 1)<1e-6);
    p.send("gain",{value:0});
    p.render(21504);
    assert(!p.events.includes("paused"));
    p.tick();
    assert(p.events.includes("paused"));
    p.send("gain",{value:0.2});
    p.tick();
    assert.equal(p.events.filter(e=>e==="ready").length,2);
    p.send("destroy");
    assert.equal(p.tick(),false);
}

// Exercise the shipped seeded path through a glide at maximum master gain.
// Seed 105 is sparse, 45 is dense, and 432 uses all 64 fractional slots.
function audition(seed, rate) {
    const p = create(rate, false, seed);
    p.send("telemetry", { enabled: true });
    p.send("gain", { value: 0.2 });
    const header = p.instruments[0].slice(0, 4);
    const blocks = Math.ceil(rate / 128);
    const pcm = new Float32Array(blocks * 256);
    try {
        for (let i = 0; i < blocks; i++) {
            if (i === Math.floor(blocks / 4)) p.send("next-fifth", { seconds: 0.5 });
            assert.equal(p.tick(), true);
            pcm.set(p.stereo[0], i * 256);
            pcm.set(p.stereo[1], i * 256 + 128);
        }
        assert.deepEqual(p.instruments.at(-1).slice(0, 4), header);
        assert(pcm.every(x => Number.isFinite(x) && Math.abs(x) < 1));
        return pcm;
    } finally {
        p.send("destroy");
    }
}

for (const rate of [44100, 48000, 96000]) {
    const levels = [105n, 45n, 432n].map(seed => {
        const pcm = audition(seed, rate);
        const rms = Math.sqrt(pcm.reduce((sum, x) => sum + x * x, 0) / pcm.length);
        assert(rms > 0.0001);
        return rms;
    });
    // Allow for different pitches, voice weights and unison interference.
    assert(Math.max(...levels) / Math.min(...levels) < 2);
}
assert.deepEqual(audition(42n, 48000), audition(42n, 48000));
console.log("Seeded stereo replay, glide and level checks passed");

// Capture the opening before the conductor can make its first decision.
function opening(seed) {
    const a = create(48000, false, seed);
    a.send("telemetry", { enabled: true });
    assert.equal(a.frames.length, 1);
    a.send("start-conductor", { seed });
    a.send("destroy");
    return a.frames[0];
}
assert.deepEqual(opening(42n), opening(42n));
assert.notDeepEqual(opening(0n), opening(0xffff_ffff_ffff_ffffn));
for (const seed of [42, -1n, 1n << 64n]) {
    assert.throws(() => create(48000, false, seed), /Invalid session seed/);
}

// Interrupt a mode glide before another telemetry frame can reach the UI.
const rootChange = create(48000, false, 42n);
rootChange.send("telemetry", { enabled: true });
const staleMode = rootChange.frames[0][4];
const newMode = staleMode === 2 ? 9 : 2;
rootChange.send("set-mode", { mode: newMode, seconds: 4 });
rootChange.send("set-root", { root: 7, seconds: 1 });
rootChange.send("set-root", { root: 12, seconds: 1 }, 2);
rootChange.send("set-root", { root: 0, seconds: -1 }, 4);
rootChange.render(1600);
const target = rootChange.frames.at(-1);
assert.equal(target[3], 7);
assert.equal(target[4], newMode);
assert.equal(target[6], staleMode);
rootChange.send("destroy");

// Exercise the actual command dispatch with a full-width seed.
const session = create();
session.send("start-conductor", { seed: 0xffff_ffff_ffff_ffffn });
session.send("stop-conductor");
session.send("destroy");

for (const rate of [44100, 48000, 96000]) {
    const a = create(rate);
    a.render(rate);
    a.send("telemetry", { enabled: 1 }, 7);
    assert.equal(a.frames.length, 0);
    a.send("telemetry", { enabled: true });
    assert.equal(a.frames.length, 1);
    assert.equal(a.frames[0].length, 128);
    const first = a.frames[0].slice();
    a.send("next-fifth", { seconds: 1 });
    a.render(rate / 2);
    assert.equal(a.frames.length, 16);
    const mid = new DataView(a.frames.at(-1).buffer);
    assert.equal(mid.getFloat32(8, true), 0.5);
    assert.equal(mid.getUint32(12, true), rate / 2);
    a.send("next-fifth", { seconds: 1 });
    a.w.memory.grow(1);
    a.render(rate / 2);
    assert.equal(a.frames.length, 31);
    assert.equal(a.frames.at(-1)[3], 2);
    assert.equal(new DataView(a.frames.at(-1).buffer).getFloat32(8, true), 0.5);
    assert.deepEqual(a.frames[0], first);
    a.send("telemetry", { enabled: false });
    a.render(rate);
    assert.equal(a.frames.length, 31);
    a.send("destroy");
    assert.equal(a.tick(), false);
    console.log(rate, "Hz subscription, timing, interruption, memory growth and teardown passed");
}

const old = create(48000, true);
old.send("telemetry", { enabled: true }, 6);
old.send("gain", { value: 0.1 });
old.render(1024);
assert(old.stereo[0].some(x => x !== 0));
old.send("destroy");

const a = create(), b = create();
a.send("telemetry", { enabled: true });
for (const p of [a,b]) {
    p.send("gain", {value: 0.1});
    p.send("next-fifth", {seconds: 2});
}
for (let i = 0; i < 750; i++) {
    a.tick();
    b.tick();
    for (const ch of [0,1]) {
        assert.deepEqual(new Uint32Array(a.stereo[ch].buffer), new Uint32Array(b.stereo[ch].buffer));
    }
}
assert.equal(a.frames.length, 61);
console.log("Incompatible ABI fallback and stereo equivalence passed");

// Indicative Node timings only. Alternate order to reduce warmup bias.
function measure(p) {
    const start = performance.now();
    for (let i = 0; i < 750; i++) p.tick();
    return (performance.now() - start) * 1000 / 750;
}
const times = new Map([[a, []], [b, []]]);
for (let i = 0; i < 11; i++) {
    for (const p of i % 2 ? [a,b] : [b,a]) times.get(p).push(measure(p));
}
for (const p of [a,b]) {
    console.log(p === a ? "On" : "Off", times.get(p).sort((x,y) => x-y)[5], "median us/block");
    p.send("destroy");
}
