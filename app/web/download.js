// Assemble the module in order, even when pieces arrive out of order. Keep
// only three requests in flight to bound temporary memory on mobile.
export async function download(parts, report, request = fetch) {
  const size = parts.reduce((n, [, length]) => n + length, 0);
  const bytes = new Uint8Array(size);
  let next = 0, offset = 0, done = 0, stopped = false;

  async function worker() {
    while (!stopped && next < parts.length) {
      const [hash, length] = parts[next++];
      const start = offset;
      offset += length;
      for (let attempt = 0; attempt < 3 && !stopped; attempt++) {
        const controller = new AbortController();
        const timer = setTimeout(() => controller.abort(), 90000);
        try {
          const response = await request('./pkg/parts/' + hash + '.wasm', {
            signal: controller.signal,
            cache: attempt ? 'reload' : 'default'
          });
          if (!response.ok) throw new Error('HTTP ' + response.status);
          const piece = await response.arrayBuffer();
          if (piece.byteLength !== length) throw new Error('Incomplete download');
          if (globalThis.crypto?.subtle) {
            const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', piece));
            const actual = Array.from(digest, b => b.toString(16).padStart(2, '0')).join('');
            if (actual !== hash) throw new Error('Damaged download');
          }
          if (stopped) return;
          bytes.set(new Uint8Array(piece), start);
          done += length;
          report(done, size, false);
          break;
        } catch (error) {
          if (stopped) return;
          if (attempt === 2) {
            stopped = true;
            throw error;
          }
          report(done, size, true);
          await new Promise(resolve => setTimeout(resolve, 500 * (attempt + 1)));
        } finally {
          clearTimeout(timer);
        }
      }
    }
  }
  await Promise.all([worker(), worker(), worker()]);
  return bytes;
}
