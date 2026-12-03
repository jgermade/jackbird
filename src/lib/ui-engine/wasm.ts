// The UI engine as WebAssembly (crates/ui-engine-wasm), for the browser's page: the glue over its
// exports, written by hand as lib/tags/wasm.ts is (no bindings crate). An input goes in as the
// wire's JSON and the output comes out as JSON. See RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md
// (D3, P0). The module is built by scripts/build-wasm.mjs into `./engine.wasm`.

import type { Input, Output, Patch } from "./wire";

type Exports = {
  memory: WebAssembly.Memory;
  engine_input(length: number): number;
  engine_run(): number;
  engine_snapshot(): number;
  engine_output_ptr(): number;
  engine_output_len(): number;
  engine_release(): void;
};

/** The engine in this page. */
export type WasmEngine = {
  /** Takes one input: the effects to run, and the view models that changed. */
  input(input: Input): Output;
  /** Every view model as it is. */
  snapshot(): Patch[];
};

const encoder = new TextEncoder();
const decoder = new TextDecoder();

/** The engine over an instance of the module. */
export function engineOf(instance: WebAssembly.Instance): WasmEngine {
  const exports = instance.exports as unknown as Exports;
  const answer = (): string => {
    const text = decoder.decode(new Uint8Array(exports.memory.buffer, exports.engine_output_ptr(), exports.engine_output_len()));
    exports.engine_release();
    return text;
  };
  return {
    input(input) {
      const request = encoder.encode(JSON.stringify(input));
      const at = exports.engine_input(request.length);
      // The memory may have grown: its buffer is read after every call.
      new Uint8Array(exports.memory.buffer, at, request.length).set(request);
      const status = exports.engine_run();
      const text = answer();
      if (status !== 0) throw new Error(text);
      return JSON.parse(text) as Output;
    },
    snapshot() {
      exports.engine_snapshot();
      return JSON.parse(answer()) as Patch[];
    }
  };
}

/** The engine from the module's bytes (tests and measures, which read `engine.wasm` from disk). */
export async function instantiate(module: BufferSource): Promise<WasmEngine> {
  const { instance } = await WebAssembly.instantiate(module, {});
  return engineOf(instance);
}

/** The engine in the page: the module fetched next to this file, compiled while it downloads. */
export async function load(): Promise<WasmEngine> {
  const response = await fetch(new URL("./engine.wasm", import.meta.url));
  if (!response.ok) throw new Error(`the UI engine could not be loaded (${response.status})`);
  try {
    const { instance } = await WebAssembly.instantiateStreaming(response.clone(), {});
    return engineOf(instance);
  } catch {
    // A server that does not say application/wasm: compiled from the bytes instead.
    return instantiate(await response.arrayBuffer());
  }
}
