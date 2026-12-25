// CHANGED: No wasm-bindgen imports.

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
            if (!this.processor) {
                return;
            }

            switch (data.type) {
                case "gain":
                    this.wasm.audio_set_gain(
                        this.processor,
                        data.value
                    );
                    break;

                case "destroy":
                    this.destroy();
                    break;
            }
        };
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

        for (let i = 0; i < 2; i++) {
            const view = this.samples[i];

            if (
                !view ||
                view.buffer !== this.memory.buffer ||
                view.length !== frames
            ) {
                this.samples[i] = new Float32Array(
                    this.memory.buffer,
                    this.outputPtrs[i],
                    frames
                );
            }
        }

        if (channels.length === 1) {
            const output = channels[0];

            for (let i = 0; i < frames; i++) {
                output[i] = (
                    this.samples[0][i] +
                    this.samples[1][i]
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