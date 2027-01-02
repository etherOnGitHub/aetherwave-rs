const STATUS = Object.freeze({
    OK: 0,
    NULL_PROCESSOR: 1,
    INVALID_PITCH: 2,
    INVALID_MODE: 3,
    INVALID_DURATION: 4,
    TRANSITION_FAILED: 5,
    UNKNOWN_COMMAND: 6,
    INVALID_MESSAGE: 7,
});

const VALID_MODES = new Set([0, 2, 4, 5, 7, 9, 11]);

const MAX_TRANSITION_SECONDS = 60;

const TELEMETRY_VERSION = 1;
const TELEMETRY_FRAME_BYTES = 128;
const TELEMETRY_RATE = 30;

class SpectralWorklet extends AudioWorkletProcessor {
    constructor(options) {
        super();

        const instance = new WebAssembly.Instance(
            options.processorOptions.module,
            {}
        );

        this.wasm = instance.exports;
        this.memory = this.wasm.memory;

        const { seed } = options.processorOptions;

        if (
            seed !== undefined && (
                typeof seed !== "bigint" ||
                seed < 0n ||
                seed > 0xffff_ffff_ffff_ffffn
            )
        ) {
            throw new TypeError("Invalid session seed")
        }

        this.processor = seed === undefined
            ? this.wasm.audio_create(sampleRate)
            : this.wasm.audio_create_seeded(sampleRate, seed);

        if (!this.processor) {
            throw new Error("Audio processor allocation failed");
        }

        this.outputPtrs = [
            this.wasm.audio_output_ptr(this.processor, 0),
            this.wasm.audio_output_ptr(this.processor, 1),
        ];

        this.samples = [null, null];

        this.outputReported = false;

        this.telemetryEnabled = false;
        this.telemetryAccumulator = 0;
        this.telemetryView = null;
        this.telemetryBuffer = new Uint8Array(
            TELEMETRY_FRAME_BYTES
        );
        this.instrumentBuffer = new Uint8Array(88);
        this.telemetrySupported = this.validateTelemetry();

        this.port.onmessage = ({ data }) => {
            this.handleMessage(data);
        };
        // Acknowledge transport changes only after processing audio.
        this.starting = false;
        this.ensembleEnabled = false;
        this.fadeFrames = 0;
    }
    validateTelemetry() {
        const wasm = this.wasm;

        return (
            typeof wasm.audio_telemetry_ptr === "function" &&
            typeof wasm.audio_telemetry_size === "function" &&
            typeof wasm.audio_telemetry_version === "function" &&
            wasm.audio_telemetry_version() === TELEMETRY_VERSION &&
            wasm.audio_telemetry_size() === TELEMETRY_FRAME_BYTES
        );
    }
    publishTelemetry() {
        const pointer = this.wasm.audio_telemetry_ptr(
            this.processor
        );

        if (!pointer) {
            this.telemetryEnabled = false;
            return;
        }

        const memory = this.memory.buffer;

        if (
            pointer < 0 || pointer + TELEMETRY_FRAME_BYTES > memory.byteLength
        ) {
            this.telemetryEnabled = false;
            return;
        }

        if (
            !this.telemetryView ||
            this.telemetryView.buffer !== memory ||
            this.telemetryView.byteOffset !== pointer
        ) {
            this.telemetryView = new Uint8Array(
                memory,
                pointer,
                TELEMETRY_FRAME_BYTES
            );
        }
        this.telemetryBuffer.set(this.telemetryView);
        // Copy both snapshots before posting. WASM memory can grow between blocks.
        const instrument = this.wasm.audio_instrument_ptr?.(this.processor);
        if (instrument && instrument + 88 <= memory.byteLength) {
            if (this.instrumentView?.buffer !== memory || this.instrumentView.byteOffset !== instrument) {
                this.instrumentView = new Uint8Array(memory, instrument, 88);
            }
            this.instrumentBuffer.set(this.instrumentView);
        } else {
            this.instrumentBuffer.fill(0);
        }

        this.port.postMessage({
            type: "harmonic-telemetry",
            frame: this.telemetryBuffer,
            instrument: this.instrumentBuffer,
        });
    }
    advanceTelemetry(frames) {
        if (!this.telemetryEnabled) {
            return;
        }

        this.telemetryAccumulator += frames * TELEMETRY_RATE;

        if (this.telemetryAccumulator >= sampleRate) {
            this.telemetryAccumulator %= sampleRate;
            this.publishTelemetry();
        }
    }
    validDuration(seconds) {
        return (
            Number.isFinite(seconds) &&
            seconds >= 0 &&
            seconds <= MAX_TRANSITION_SECONDS
        );
    }
    validPitch(root) {
        return (
            Number.isInteger(root) &&
            root >= 0 &&
            root < 12
        );
    }
    validMode(mode) {
        return VALID_MODES.has(mode);
    }
    respond(data, status) {
        this.port.postMessage({
            type: "command-result",
            command: data.type,
            requestId: data.requestId ?? null,
            status,
        });
    }
    handleMessage(data) {
        if (!data || typeof data !== "object") {
            this.port.postMessage({
                type: "command-result",
                command: null,
                requestId: null,
                status: STATUS.INVALID_MESSAGE,
            });

            return;
        }

        if (!this.processor) {
            this.respond(data, STATUS.NULL_PROCESSOR);
            return;
        }

        switch (data.type) {
            // Fire and forget. Musical gestures never enter the command ACK queue.
            case "expression": {
                if (this.ensembleEnabled && Number.isFinite(data.x) &&
                    Number.isFinite(data.y) && Number.isFinite(data.scroll)) {
                    this.wasm.audio_expression(this.processor, data.x, data.y, data.scroll);
                }
                break;
            }
            case "release-element": {
                if (this.ensembleEnabled) this.wasm.audio_hover(this.processor, 0xffffffff, 0);
                break;
            }
            case "hover-element":
            case "play-element": {
                if (this.ensembleEnabled && Number.isInteger(data.group) &&
                    Number.isInteger(data.element) && data.group >= 0 && data.group < 12 &&
                    data.element >= 0 && data.element <= 127) {
                    const play = data.type === "hover-element" ?
                        this.wasm.audio_hover : this.wasm.audio_play_element;
                    play(this.processor, data.group, data.element);
                }
                break;
            }
            case "start-conductor": {
                if (
                    typeof data.seed !== "bigint" ||
                    data.seed < 0n ||
                    data.seed > 0xFFFFFFFFFFFFFFFFn
                ) {
                    this.respond(data, STATUS.INVALID_MESSAGE);
                    return;
                }
                const status = this.wasm.audio_start_conductor(
                    this.processor,
                    data.seed
                );

                this.respond(data, status);

                break;
            }
            case "stop-conductor": {
                const status = this.wasm.audio_stop_conductor(
                    this.processor
                );

                this.respond(data, status);

                break;
            }
            case "telemetry": {
                if (typeof data.enabled !== "boolean") {
                    this.respond(data, STATUS.INVALID_MESSAGE);
                    return;
                }
                if (data.enabled && !this.telemetrySupported) {
                    this.respond(data, STATUS.UNKNOWN_COMMAND);
                    return;
                }
                this.telemetryEnabled = data.enabled;
                this.telemetryAccumulator = 0;
                this.respond(data, STATUS.OK)

                if (this.telemetryEnabled) {
                    this.publishTelemetry();
                }
                break;
            }
            case "gain": {
                if (!Number.isFinite(data.value)) {
                    this.respond(
                        data,
                        STATUS.INVALID_MESSAGE
                    );

                    return;
                }

                this.starting = data.value > 0;
                if (!this.starting && this.ensembleEnabled) {
                    this.wasm.audio_hover(this.processor, 0xffffffff, 0);
                }
                this.ensembleEnabled = this.starting;
                // Fifteen time constants of the processor's 30 ms gain smoother.
                this.fadeFrames = data.value === 0 ? Math.ceil(sampleRate * 0.45) : 0;
                this.wasm.audio_set_gain(
                    this.processor,
                    data.value
                );

                this.respond(data, STATUS.OK);
                break;
            }

            case "set-context": {
                if (!this.validPitch(data.root)) {
                    this.respond(
                        data,
                        STATUS.INVALID_PITCH
                    );

                    return;
                }

                if (!this.validMode(data.mode)) {
                    this.respond(
                        data,
                        STATUS.INVALID_MODE
                    );

                    return;
                }

                if (!this.validDuration(data.seconds)) {
                    this.respond(
                        data,
                        STATUS.INVALID_DURATION
                    );

                    return;
                }

                const status = this.wasm.audio_set_context(
                    this.processor,
                    data.root,
                    data.mode,
                    data.seconds
                );

                this.respond(data, status);
                break;
            }

            case "next-fifth": {
                if (!this.validDuration(data.seconds)) {
                    this.respond(
                        data,
                        STATUS.INVALID_DURATION
                    );

                    return;
                }

                const status = this.wasm.audio_next_fifth(
                    this.processor,
                    data.seconds
                );

                this.respond(data, status);
                break;
            }

            case "previous-fifth": {
                if (!this.validDuration(data.seconds)) {
                    this.respond(
                        data,
                        STATUS.INVALID_DURATION
                    );

                    return;
                }

                const status = this.wasm.audio_previous_fifth(
                    this.processor,
                    data.seconds
                );

                this.respond(data, status);
                break;
            }

            case "set-root": {
                // Never forward a mode from a potentially stale UI snapshot.
                if (!this.validPitch(data.root)) {
                    this.respond(data, STATUS.INVALID_PITCH);
                    return;
                }
                if (!this.validDuration(data.seconds)) {
                    this.respond(data, STATUS.INVALID_DURATION);
                    return;
                }
                if (typeof this.wasm.audio_set_root !== "function") {
                    this.respond(data, STATUS.UNKNOWN_COMMAND);
                    return;
                }
                this.respond(data, this.wasm.audio_set_root(
                    this.processor, data.root, data.seconds
                ));
                break;
            }

            case "set-mode": {
                if (!this.validMode(data.mode)) {
                    this.respond(
                        data,
                        STATUS.INVALID_MODE
                    );

                    return;
                }

                if (!this.validDuration(data.seconds)) {
                    this.respond(
                        data,
                        STATUS.INVALID_DURATION
                    );

                    return;
                }

                const status = this.wasm.audio_set_mode(
                    this.processor,
                    data.mode,
                    data.seconds
                );

                this.respond(data, status);
                break;
            }

            case "destroy": {
                this.destroy();

                this.respond(data, STATUS.OK);
                break;
            }

            default: {
                this.respond(
                    data,
                    STATUS.UNKNOWN_COMMAND
                );

                break;
            }
        }
    }

    destroy() {
        if (this.processor) {
            this.wasm.audio_destroy(this.processor);

            this.processor = 0;
            this.outputPtrs = [0, 0];
            this.samples = [null, null];

            this.telemetryEnabled = false;
            this.telemetryView = null;
            this.telemetryAccumulator = 0;
        }
    }

    process(inputs, outputs) {
        if (!this.processor) {
            return false;
        }

        const channels = outputs[0];

        if (!channels || channels.length === 0) {
            return true;
        }

        const frames = channels[0].length;

        if (!this.outputReported) {
            this.port.postMessage({
                type: "output-configuration",
                channels: channels.length,
                frames,
                sampleRate,
            });

            this.outputReported = true;
        }

        const success = this.wasm.audio_process(
            this.processor,
            frames
        );

        if (!success) {
            for (const channel of channels) {
                channel.fill(0);
            }

            this.port.postMessage({ type: "render-error" });
            this.destroy();
            return false;
        }
        if (this.starting) {
            this.starting = false;
            this.port.postMessage({ type: "ready", sampleRate });
        }
        if (this.fadeFrames > 0 && (this.fadeFrames -= frames) <= 0) {
            this.port.postMessage({ type: "paused" });
        }
        this.advanceTelemetry(frames);

        const buffer = this.memory.buffer;

        for (let i = 0; i < 2; i++) {
            const view = this.samples[i];
            if (
                !view ||
                view.buffer !== buffer ||
                view.length !== frames
            ) {
                this.samples[i] = new Float32Array(
                    buffer,
                    this.outputPtrs[i],
                    frames
                );
            }
        }

        if (channels.length === 1) {
            const output = channels[0];

            const left = this.samples[0];
            const right = this.samples[1];

            for (let i = 0; i < frames; i++) {
                output[i] = (
                    left[i] + right[i]
                ) * 0.5;
            }

            return true;
        }

        channels[0].set(this.samples[0]);
        channels[1].set(this.samples[1]);

        return true;
    }
}

registerProcessor("aetherwave-spectral", SpectralWorklet);
