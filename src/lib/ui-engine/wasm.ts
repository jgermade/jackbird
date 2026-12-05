// The UI engine as WebAssembly (crates/ui-engine-wasm), for the browser's page: the glue over its
// exports, written by hand as lib/tags/wasm.ts is (no bindings crate). An input goes in as the
// wire's JSON and the output comes out as JSON. See RECORD/2026-12-03.jackbird-rust-ui-engine.WIP.md
// (D3, P0). The module is built by scripts/build-wasm.mjs into `./engine.wasm`.

import type { LibraryInput, LibraryOutput, LibraryPatch } from "./library-wire";
import { engineText } from "./text";
import type { Input, Output, Patch } from "./wire";

type Exports = {
  memory: WebAssembly.Memory;
  engine_input(length: number): number;
  engine_run(): number;
  engine_snapshot(): number;
  engine_output_ptr(): number;
  engine_output_len(): number;
  engine_release(): void;
  library_run(): number;
  library_snapshot(): number;
};

/** The engine in this page. */
export type WasmEngine = {
  /** Takes one input: the effects to run, and the view models that changed. */
  input(input: Input): Output;
  /** Every view model as it is. */
  snapshot(): Patch[];
  /** The library (P2): its own inputs and view models, in the same module. */
  library: {
    input(input: LibraryInput): LibraryOutput;
    snapshot(): LibraryPatch[];
  };
};

const encoder = new TextEncoder();
const decoder = new TextDecoder();

/**
 * The module's imports: text compared by the page's `Intl.Collator` (P1), CLDR's collation as
 * ICU4X's is in the native engine, the page's clock (P2) and its random numbers (P3). `memory` is the instance's, known
 * once it exists.
 */
function importsFor(instance: () => WebAssembly.Instance): WebAssembly.Imports {
  const collators = [new Intl.Collator("en"), new Intl.Collator("es")];
  const text = (at: number, length: number): string =>
    decoder.decode(new Uint8Array((instance().exports as unknown as Exports).memory.buffer, at, length));
  return {
    jackbird: {
      compare: (left: number, leftLength: number, right: number, rightLength: number, locale: number): number =>
        collators[locale].compare(text(left, leftLength), text(right, rightLength)),
      now: (): number => Date.now(),
      random: (at: number): void => {
        crypto.getRandomValues(new Uint8Array((instance().exports as unknown as Exports).memory.buffer, at, 16));
      }
    }
  };
}

/** Instantiates the module with its import. */
async function instantiateWith(
  make: (imports: WebAssembly.Imports) => Promise<WebAssembly.WebAssemblyInstantiatedSource>
): Promise<WasmEngine> {
  let made: WebAssembly.Instance | null = null;
  const { instance } = await make(
    importsFor(() => {
      if (!made) throw new Error("the UI engine is not instantiated yet");
      return made;
    })
  );
  made = instance;
  return engineOf(instance);
}

/** The engine over an instance of the module. */
export function engineOf(instance: WebAssembly.Instance): WasmEngine {
  const exports = instance.exports as unknown as Exports;
  const answer = (): string => {
    const text = decoder.decode(new Uint8Array(exports.memory.buffer, exports.engine_output_ptr(), exports.engine_output_len()));
    exports.engine_release();
    return text;
  };
  const run = (input: unknown, call: () => number): string => {
    const request = encoder.encode(engineText(input));
    const at = exports.engine_input(request.length);
    // The memory may have grown: its buffer is read after every call.
    new Uint8Array(exports.memory.buffer, at, request.length).set(request);
    const status = call();
    const text = answer();
    if (status !== 0) throw new Error(text);
    return text;
  };
  return {
    input: (input) => JSON.parse(run(input, () => exports.engine_run())) as Output,
    snapshot() {
      exports.engine_snapshot();
      return JSON.parse(answer()) as Patch[];
    },
    library: {
      input: (input) => JSON.parse(run(input, () => exports.library_run())) as LibraryOutput,
      snapshot() {
        exports.library_snapshot();
        return JSON.parse(answer()) as LibraryPatch[];
      }
    }
  };
}

/** The engine from the module's bytes (tests and measures, which read `engine.wasm` from disk). */
export function instantiate(module: BufferSource): Promise<WasmEngine> {
  return instantiateWith((imports) => WebAssembly.instantiate(module, imports));
}

/** The engine in the page: the module fetched next to this file, compiled while it downloads. */
export async function load(): Promise<WasmEngine> {
  const response = await fetch(new URL("./engine.wasm", import.meta.url));
  if (!response.ok) throw new Error(`the UI engine could not be loaded (${response.status})`);
  try {
    return await instantiateWith((imports) => WebAssembly.instantiateStreaming(response.clone(), imports));
  } catch {
    // A server that does not say application/wasm: compiled from the bytes instead.
    return instantiate(await response.arrayBuffer());
  }
}
