const LONGEST = 8000; // ms: Play waits for this, and a driver can be very slow or never say that a program is done

/**
 * Compiles the engine's shader programs while its files still download, when the graphics chip has nothing to do:
 * otherwise a first visit stands still for about five seconds while the engine makes them one after another. They are
 * made in a context of their own; Chromium keeps compiled programs by their source and hands them to the engine's
 * context. Other browsers don't share them, so there this would only be extra work. One at a time, since anything else
 * the page draws waits for all that has been asked for. tests/perf/shaders.mjs records the list for each engine.
 */
export async function warmShaders(url: string): Promise<void> {
  if (!('userAgentData' in navigator)) return;
  const until = performance.now() + LONGEST;
  try {
    const res = await fetch(url, { signal: AbortSignal.timeout(LONGEST) });
    if (!res.ok || !res.headers.get('content-type')?.includes('json')) return; // not recorded: the engine makes them itself
    const { shaders, programs } = (await res.json()) as { shaders: string[]; programs: [number, number][] };
    const gl = document.createElement('canvas').getContext('webgl2', { antialias: false, powerPreference: 'high-performance' });
    const later = gl?.getExtension('KHR_parallel_shader_compile');
    if (gl && later) {
      const made: WebGLShader[] = [];
      const shader = (k: number, type: number) => {
        if (!made[k]) {
          gl.shaderSource((made[k] = gl.createShader(type)!), shaders[k]);
          gl.compileShader(made[k]);
        }
        return made[k];
      };
      for (const [vertex, fragment] of programs) {
        if (performance.now() >= until) break;
        const p = gl.createProgram();
        gl.attachShader(p, shader(vertex, gl.VERTEX_SHADER));
        gl.attachShader(p, shader(fragment, gl.FRAGMENT_SHADER));
        gl.linkProgram(p);
        while (performance.now() < until && !gl.isContextLost() && !gl.getProgramParameter(p, later.COMPLETION_STATUS_KHR)) await new Promise((r) => setTimeout(r, 10));
      }
    }
    gl?.getExtension('WEBGL_lose_context')?.loseContext();
  } catch (err) {
    console.warn('shaders:', err); // only slower
  }
}
