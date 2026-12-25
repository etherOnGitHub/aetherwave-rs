// Run from the workspace root. Optionally pass the 02R.01 reference WAV.
import { readFileSync, writeFileSync } from "node:fs";
import assert from "node:assert/strict";

const binary = readFileSync("target/wasm32-unknown-unknown/release/aetherwave_audio.wasm");
const module = new WebAssembly.Module(binary);
assert.deepEqual(WebAssembly.Module.imports(module), []);

function render(blockSize) {
    const { exports: audio } = new WebAssembly.Instance(module);
    const handle = audio.audio_create(48000);
    assert(handle);
    const memory = audio.memory.buffer;
    const pointers = [0, 1].map(c => audio.audio_output_ptr(handle, c));
    assert(pointers[0] && pointers[1] && pointers[0] !== pointers[1]);
    const output = new Float32Array(192000 * 2);
    try {
        audio.audio_set_gain(handle, 0.1);
        for (let i = 0; i < 192000;) {
            if (i === 48000) assert.equal(audio.audio_next_fifth(handle, 2), 0);
            if (i === 96000) assert.equal(audio.audio_previous_fifth(handle, 1), 0);
            const count = Math.min(blockSize, 48000 - i % 48000);
            assert.equal(audio.audio_process(handle, count), 1);
            assert.equal(memory, audio.memory.buffer);
            for (const channel of [0, 1]) {
                assert.equal(audio.audio_output_ptr(handle, channel), pointers[channel]);
                const samples = new Float32Array(memory, pointers[channel], count);
                for (let j = 0; j < count; j++) output[2 * (i + j) + channel] = samples[j];
            }
            i += count;
        }
        assert.equal(audio.audio_process(handle, 2049), 0);
        assert.equal(audio.audio_set_mode(handle, 1, 1), 3);
        assert.equal(audio.audio_set_context(handle, 12, 0, 1), 2);
        assert.equal(audio.audio_set_context(handle, 2, 4, 0.5), 0);
        assert.equal(audio.audio_set_mode(handle, 9, 0.1), 0);
    } finally {
        audio.audio_destroy(handle);
    }
    return output;
}

const samples = render(128);
for (const size of [1, 64, 127, 256, 512, 2048]) {
    assert(Buffer.from(samples.buffer).equals(Buffer.from(render(size).buffer)));
}
const rms = data => Math.sqrt(data.reduce((sum, x) => sum + x*x, 0) / data.length);
const peak = data => data.reduce((p, x) => Math.max(p, Math.abs(x)), 0);
assert(peak(samples) < 0.2 && rms(samples) > 0);
console.log("ABI and seven render sizes passed", { peak: peak(samples), rms: rms(samples) });

if (process.argv[2]) {
    const wav = readFileSync(process.argv[2]);
    // The baseline is a stereo float WAV with a 56-byte header including fact.
    assert.equal(wav.toString("ascii",48,52),"data");
    assert.equal(wav.readUInt16LE(20),3);
    assert.equal(wav.readUInt16LE(22),2);
    assert.equal(wav.readUInt32LE(24),48000);
    assert.equal(wav.length, 56 + samples.byteLength);
    const reference = new Float32Array(wav.buffer, wav.byteOffset + 56, samples.length);
    // Reuse the verified header so the two captures have identical encoding.
    if (process.argv.includes("--capture")) {
        writeFileSync("target/drone-02r.wav", Buffer.concat([wav.subarray(0,56), Buffer.from(samples.buffer)]));
    }
    const difference = samples.map((x,i) => x-reference[i]);
    console.log({ referenceRms:rms(reference), peakError:peak(difference),
        rmsError:rms(difference), snrDb:20*Math.log10(rms(reference)/rms(difference)) });
}
