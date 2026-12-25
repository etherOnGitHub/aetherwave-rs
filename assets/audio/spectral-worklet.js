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

class SpectralWorklet extends AudioWorkletProcessor {
    constructor(options) {
        super();

        const instance = new WebAssembly.Instance(
            options.processorOptions.module,
            {}
        );

        this.wasm = instance.exports;
        this.memory = this.wasm.memory;

        this.processor = this.wasm.audio_create(sampleRate);

        if (!this.processor) {
            throw new Error("Audio processor allocation failed");
        }

        this.outputPtrs = [
            this.wasm.audio_output_ptr(this.processor, 0),
            this.wasm.audio_output_ptr(this.processor, 1),
        ];

        this.samples = [null, null];

        this.port.onmessage = ({ data }) => {
            this.handleMessage(data);
        };
        this.port.postMessage({
            type: "ready",
            sampleRate,
        });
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
            case "gain": {
                if (!Number.isFinite(data.value)) {
                    this.respond(
                        data,
                        STATUS.INVALID_MESSAGE
                    );

                    return;
                }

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

        const success = this.wasm.audio_process(
            this.processor,
            frames
        );

        if (!success) {
            for (const channel of channels) {
                channel.fill(0);
            }

            return true;
        }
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