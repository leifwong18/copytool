import React from "react";
import ReactDOM from "react-dom/client";
import { GlassSurfaceProvider } from "@/components/liquid-glass";
import App from "./App";
import { FloatingBallApp } from "./components/FloatingBallApp";
import "./index.css";

const WEBGL_OPT_IN_KEY = "copytool_webgl_glass";

/**
 * Default to our zero-lag, high-fidelity pure-CSS Apple Liquid Glass mode on every PC.
 *
 * Why: Compiling multi-pass WebGL2 GLSL shaders via Windows ANGLE D3D11 (d3dcompiler_47.dll)
 * and running DOM-snapshot readbacks across 15+ buttons freezes older Intel/AMD integrated GPUs,
 * Windows 10 office PCs, RDP sessions, and VMs — even when `failIfMajorPerformanceCaveat` passes.
 *
 * Users on modern discrete GPUs who want live WebGL2 shader refraction can opt in via Settings.
 */
function initGraphicsMode() {
  let enableWebGl = false;
  try {
    const optedIn = window.localStorage.getItem(WEBGL_OPT_IN_KEY) === "1";
    if (optedIn) {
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
          const renderer = String(
            gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || ""
          );
          if (
            /SwiftShader|Basic Render Driver|llvmpipe|Software|WARP|Mesa Offscreen/i.test(
              renderer
            )
          ) {
            software = true;
          }
        }
        gl.getExtension("WEBGL_lose_context")?.loseContext();
        enableWebGl = !software;
      }
    }
  } catch {
    enableWebGl = false;
  }

  if (!enableWebGl) {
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
