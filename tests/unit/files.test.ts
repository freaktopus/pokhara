import { afterEach, expect, it, vi } from 'vitest';
import { fetchWithProgress } from '../../src/ui/landing/files';

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it('a file waiting behind another is left alone, and tried again once the whole line is silent', async () => {
  vi.useFakeTimers();
  const asked: string[] = [];
  let busy!: ReadableStreamDefaultController<Uint8Array>;
  vi.stubGlobal('fetch', (url: string, { signal }: { signal: AbortSignal }) => {
    asked.push(url);
    return Promise.resolve(new Response(new ReadableStream<Uint8Array>({
      start(c) {
        if (url === 'busy') busy = c;
        signal.addEventListener('abort', () => c.error(new Error('aborted')));
      },
    })));
  });
  void fetchWithProgress('busy', () => {}).catch(() => {});
  void fetchWithProgress('waiting', () => {}).catch(() => {});
  for (let s = 0; s < 60; s += 5) {
    busy.enqueue(new Uint8Array(1));
    await vi.advanceTimersByTimeAsync(5000);
  }
  expect(asked).toEqual(['busy', 'waiting']);
  await vi.advanceTimersByTimeAsync(22_000);
  expect(asked.filter((u) => u === 'waiting')).toHaveLength(2);
});
