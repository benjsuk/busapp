const encoder = new TextEncoder();
const decoder = new TextDecoder();
const wasm = WebAssembly.instantiateStreaming(fetch('/bus.wasm')).then(({instance}) => instance.exports);

function processPlan(exports, data) {
  const bytes = encoder.encode(JSON.stringify({kind:'plan', data}));
  const pointer = exports.input(bytes.length);
  new Uint8Array(exports.memory.buffer, pointer, bytes.length).set(bytes);
  const length = exports.process();
  return JSON.parse(decoder.decode(new Uint8Array(exports.memory.buffer, exports.output(), length)));
}

self.onmessage = async ({data}) => {
  try {
    const exports = await wasm;
    self.postMessage({id:data.id, result:processPlan(exports, data.plan)});
  } catch (error) {
    self.postMessage({id:data.id, error:String(error)});
  }
};
