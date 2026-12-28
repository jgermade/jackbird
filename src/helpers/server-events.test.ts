import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { clockOffset, EventReader, retryDelay } from "./server-events.ts";

describe("EventReader", () => {
  it("cuts the stream into events, whatever pieces it comes in", () => {
    const text = 'event: hello\ndata: {"at":5}\n\n: keep alive\n\nid: r-1\nevent: queue\ndata: {"a":1}\n\n';
    const whole = new EventReader().read(text);
    const expected = [
      { id: "", name: "hello", data: '{"at":5}' },
      { id: "r-1", name: "queue", data: '{"a":1}' }
    ];
    assert.deepEqual(whole, expected);
    // A character at a time: the same events.
    const reader = new EventReader();
    assert.deepEqual(
      [...text].flatMap((character) => reader.read(character)),
      expected
    );
  });

  it("reads the rules' corners: CRLF, no space, several data lines, no name, a field alone", () => {
    const events = new EventReader().read("data:a\r\ndata: b\r\n\r\nid: 7\ndata\n\nevent: e\n\nretry: 5\nfoo: bar\n\n");
    assert.deepEqual(events, [
      { id: "", name: "message", data: "a\nb" },
      { id: "7", name: "message", data: "" },
      { id: "7", name: "e", data: "" }
    ]);
    assert.deepEqual(new EventReader().read("id: a\0b\ndata: x\n\n"), [{ id: "", name: "message", data: "x" }]);
  });
});

describe("retryDelay", () => {
  it("doubles from a second, up to thirty", () => {
    assert.deepEqual([0, 1, 2, 3, 5, 6, 20].map(retryDelay), [1000, 1000, 2000, 4000, 16000, 30000, 30000]);
  });
});

describe("clockOffset", () => {
  it("is how far this machine is behind the server", () => {
    assert.equal(clockOffset(10_500, 10_000), 500);
    assert.equal(clockOffset(9_000, 10_000), -1000);
  });
});
