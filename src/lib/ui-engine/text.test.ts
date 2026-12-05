import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { engineText } from "./text.ts";

describe("engineText", () => {
  it("writes each type first, at any depth, and leaves the rest as built", () => {
    const intent = { act: { email: "a@b.c", type: "askCode" }, type: "account", list: [{ b: 1, type: "x" }] };
    assert.equal(
      engineText({ intent }),
      '{"intent":{"type":"account","act":{"type":"askCode","email":"a@b.c"},"list":[{"type":"x","b":1}]}}'
    );
    assert.equal(engineText({ type: "plain", a: [1, "type"] }), '{"type":"plain","a":[1,"type"]}');
  });
});
