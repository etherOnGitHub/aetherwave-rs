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

        this.outputPtr = this.wasm.audio_output_ptr(
            this.processor
        );

        this.samples = null;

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
            this.outputPtr = 0;
            this.samples = null;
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

        if (
            !this.samples ||
            this.samples.buffer !== this.memory.buffer ||
            this.samples.length !== frames
        ) {
            this.samples = new Float32Array(
                this.memory.buffer,
                this.outputPtr,
                frames
            );
        }

        for (const channel of channels) {
            channel.set(this.samples);
        }

        return true;
    }
}

registerProcessor("aetherwave-spectral", SpectralWorklet);