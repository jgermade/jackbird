import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { passkeyProvider } from "./passkey-providers.ts";
import { aaguidOf } from "./passkeys.ts";

describe("passkeyProvider", () => {
  it("names the password managers and platforms, and nothing else", () => {
    assert.equal(passkeyProvider("EA9B8D66-4D01-1D21-3CE4-B6B48CB575D4"), "Google Password Manager");
    assert.equal(passkeyProvider("bada5566-a7aa-401f-bd96-45619a55120d"), "1Password");
    assert.equal(passkeyProvider("00000000-0000-0000-0000-000000000000"), "");
    assert.equal(passkeyProvider(null), "");
  });
});

describe("aaguidOf", () => {
  const data = (flags: number, aaguid: number[]): Uint8Array => {
    const bytes = new Uint8Array(70);
    bytes[32] = flags;
    bytes.set(aaguid, 37);
    return bytes;
  };
  const onePassword = [0xba, 0xda, 0x55, 0x66, 0xa7, 0xaa, 0x40, 0x1f, 0xbd, 0x96, 0x45, 0x61, 0x9a, 0x55, 0x12, 0x0d];
  it("reads the AAGUID of attested data", () => {
    assert.equal(aaguidOf(data(0x45, onePassword)), "bada5566-a7aa-401f-bd96-45619a55120d");
  });
  it("is none without attested data, all zeros, or too short", () => {
    assert.equal(aaguidOf(data(0x05, onePassword)), null);
    assert.equal(aaguidOf(data(0x45, new Array(16).fill(0))), null);
    assert.equal(aaguidOf(new Uint8Array(40)), null);
  });
});
