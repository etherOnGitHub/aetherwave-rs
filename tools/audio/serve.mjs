// Local smoke test only. Expose the same two audio paths as Axum.
import { createServer } from "node:http";
import { readFileSync } from "node:fs";

const files = new Map([
    ["/", ["text/html", "tools/audio/test.html"]],
    ["/audio/spectral-worklet.js", ["text/javascript", "assets/audio/spectral-worklet.js"]],
    ["/audio/pkg/aetherwave_audio_bg.wasm", ["application/wasm", "assets/audio/pkg/aetherwave_audio_bg.wasm"]],
]);
const server = createServer((request, response) => {
    const asset = files.get(request.url);
    if (!asset) return response.writeHead(404).end();
    const [type, path] = asset;
    try {
        const content = readFileSync(path);
        response.writeHead(200, {
            "Content-Type": type,
            "Cache-Control": "no-store",
            "Cross-Origin-Opener-Policy": "same-origin",
            "Cross-Origin-Embedder-Policy": "require-corp",
        });
        response.end(content);
    } catch {
        response.writeHead(404).end("Run tools/audio/build.ps1 first");
    }
});
server.listen(49217, "127.0.0.1", () => console.log("http://127.0.0.1:49217/"));
setTimeout(() => server.close(), 300000);
