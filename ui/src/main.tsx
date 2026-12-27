import React from "react";
import ReactDOM from "react-dom/client";
import { GlassSurfaceProvider } from "@/components/liquid-glass";
import App from "./App";
import { FloatingBallApp } from "./components/FloatingBallApp";
import "./index.css";

/**
 * Guard against CPU software-emulated WebGL2 (e.g. Microsoft Basic Render Driver, SwiftShader,
 * WARP, RDP, VMs, or older office PCs with blacklisted GPU drivers).
 *
 * Without this guard, WebGL2 shaders compile & run on the CPU, freezing WebView2 for 15-60s
 * and leaving the app completely unclickable. When no fast hardware WebGL2 GPU is present,
 * we immediately switch to our zero-lag, high-fidelity pure-CSS Apple Liquid Glass mode.
 */
function initGraphicsMode() {
  let hasFastGpu = false;
  try {
    const probe = document.createElement("canvas");
    const gl = probe.getContext("webgl2", {
      failIfMajorPerformanceCaveat: true,
      alpha: true,
      antialias: false,
      depth: false,
      stencil: false,
    });
    if (gl) {
      let software = false;
      const dbg = gl.getExtension("WEBGL_debug_renderer_info");
      if (dbg) {
        const renderer = String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || "");
        if (/SwiftShader|Basic Render Driver|llvmpipe|Software|WARP|Mesa Offscreen/i.test(renderer)) {
          software = true;
        }
      }
      gl.getExtension("WEBGL_lose_context")?.loseContext();
      hasFastGpu = !software;
    }
  } catch {
    hasFastGpu = false;
  }

  if (!hasFastGpu) {
    document.documentElement.classList.add("css-glass-mode");
    const origGetContext = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (
      this: HTMLCanvasElement,
      contextId: string,
      options?: unknown
    ) {
      if (
        contextId === "webgl2" ||
        contextId === "webgl" ||
        contextId === "experimental-webgl"
      ) {
        return null;
      }
      return origGetContext.call(
        this,
        contextId as "2d",
        options as CanvasRenderingContext2DSettings | undefined
      );
    } as typeof HTMLCanvasElement.prototype.getContext;
  }
}

initGraphicsMode();

const params = new URLSearchParams(window.location.search);
const isBallMode = params.get("mode") === "ball";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <GlassSurfaceProvider surface="frosted">
      {isBallMode ? <FloatingBallApp /> : <App />}
    </GlassSurfaceProvider>
  </React.StrictMode>
);
