import { afterEach, expect, it, vi } from 'vitest';
import { warmShaders } from '../../src/core/warm';

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it('gives up on a graphics driver that never says a program is done, so that Play can go on', async () => {
  vi.useFakeTimers();
  const linkProgram = vi.fn();
  const gl = {
    getExtension: () => ({ COMPLETION_STATUS_KHR: 0x91b1, loseContext() {} }),
    createShader: () => ({}), shaderSource() {}, compileShader() {}, createProgram: () => ({}), attachShader() {}, linkProgram,
    isContextLost: () => false,
    getProgramParameter: () => false,
  };
  vi.stubGlobal('navigator', { userAgentData: {} });
  vi.stubGlobal('document', { createElement: () => ({ getContext: () => gl }) });
  vi.stubGlobal('fetch', async () => Response.json({ shaders: ['v', 'f'], programs: [[0, 1], [0, 1]] }));
  const done = vi.fn();
  void warmShaders('shaders.json').then(done);
  await vi.advanceTimersByTimeAsync(10_000);
  expect(done).toHaveBeenCalled();
  expect(linkProgram).toHaveBeenCalledTimes(1); // nothing more is asked of it
});
