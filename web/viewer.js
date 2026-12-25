import { mountDashboard } from "/ui/dashboard.js";
const status = document.querySelector("#status");
const url = new URL(location.href);
let renderer;
let starting = false;
let timer;

async function supportsWebGPU() {
    try {
        return Boolean(await navigator.gpu?.requestAdapter());
    } catch {
        return false;
    }
}

function supportsWebGL2() {
    const gl = document.createElement("canvas").getContext("webgl2");
    gl?.getExtension("WEBGL_lose_context")?.loseContext();
    return Boolean(gl);
}

function startupFailed(error) {
    if (!starting) return;
    starting = false;
    clearTimeout(timer);
    if (renderer === "webgpu") {
        // A failed Bevy event loop can own the canvas and GPU device. Retry in
        // a fresh document, with the URL preventing a second retry.
        console.warn("WebGPU startup failed; retrying with WebGL2.", error);
        url.searchParams.set("renderer", "webgl2");
        location.replace(url);
    } else {
        status.textContent = `WebGL2 could not start: ${error?.message ?? error}`;
    }
}

window.addEventListener("error", event => startupFailed(event.error ?? event.message));
window.addEventListener("unhandledrejection", event => startupFailed(event.reason));
window.addEventListener("eye-ready", () => {
    starting = false;
    clearTimeout(timer);
    status.hidden = true;
    document.querySelector("#workspace").inert = false;
}, { once: true });

async function boot() {
    renderer = url.searchParams.get("renderer") !== "webgl2" && await supportsWebGPU()
        ? "webgpu" : "webgl2";
    if (renderer === "webgl2" && !supportsWebGL2()) {
        throw new Error("This browser needs WebGPU or WebGL2 with hardware acceleration enabled.");
    }
    const name = renderer === "webgpu" ? "WebGPU" : "WebGL2";
    status.textContent = `Loading ${name} viewer…`;
    let viewer;
    try {
        viewer = await import(`/wasm/${renderer}/eye.js`);
        await viewer.default();
    } catch (error) {
        starting = true;
        startupFailed(error);
        return;
    }
    status.textContent = "Loading portfolio prices…";
    const portfolio = await viewer.load_snapshot();
    mountDashboard(viewer, JSON.parse(portfolio.catalog()));
    status.textContent = `Starting ${name}…`;
    starting = true;
    timer = setTimeout(() => startupFailed(new Error("Renderer startup timed out.")), 45000);
    portfolio.start();
}

boot().catch(error => {
    if (starting) startupFailed(error);
    else status.textContent = error.message ?? String(error);
});
