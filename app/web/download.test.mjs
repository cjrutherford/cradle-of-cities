import test from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {download} from './download.js';

const data = [Uint8Array.of(0,97,115,109), Uint8Array.of(1,0,0,0)];
const parts = data.map(bytes => [createHash('sha256').update(bytes).digest('hex'), bytes.length]);

test('an interrupted response and a truncated retry only refetch the affected piece', async () => {
  const calls = [0, 0];
  const fetchPart = async url => {
    const i = parts.findIndex(([hash]) => url.includes(hash));
    calls[i]++;
    if (i === 0 && calls[i] === 1) {
      return new Response(new ReadableStream({start(c) {
        c.enqueue(data[0].slice(0, 2));
        c.error(new TypeError('Failed to read from a ReadableStream'));
      }}));
    }
    if (i === 0 && calls[i] === 2) return new Response(data[0].slice(0, 1));
    return new Response(data[i]);
  };
  const bytes = await download(parts, () => {}, fetchPart);
  assert.deepEqual(calls, [3, 1]);
  assert.ok(WebAssembly.validate(bytes));
});

test('bad bytes or an HTTP error never reach the compiler', async () => {
  let calls = 0;
  await assert.rejects(download(parts.slice(0,1), () => {}, async () =>
    ++calls === 1 ? new Response(data[1]) : new Response('', {status: 503})
  ), /503/);
  assert.equal(calls, 3);
});
