import test from "node:test";
import assert from "node:assert/strict";
import { captureCanvas2D } from "./futr-canvas-capture.js";

function fakeContext() {
  return {
    canvas: { width: 320, height: 180 },
    fillStyle: "#336699",
    strokeStyle: "#ff0000",
    lineWidth: 2,
    globalAlpha: 1,
    globalCompositeOperation: "source-over",
    filter: "none",
    shadowBlur: 0,
    shadowOffsetX: 0,
    shadowOffsetY: 0,
    font: "20px Arial",
    textAlign: "start",
    textBaseline: "alphabetic",
    calls: [],
    fillRect(...args) { this.calls.push(["fillRect", ...args]); },
    strokeRect(...args) { this.calls.push(["strokeRect", ...args]); },
    fillText(...args) { this.calls.push(["fillText", ...args]); },
    translate(...args) { this.calls.push(["translate", ...args]); },
    scale(...args) { this.calls.push(["scale", ...args]); },
    rotate(...args) { this.calls.push(["rotate", ...args]); },
    save() { this.calls.push(["save"]); },
    restore() { this.calls.push(["restore"]); },
    drawImage(...args) { this.calls.push(["drawImage", ...args]); },
    beginPath() { this.calls.push(["beginPath"]); },
    measureText(text) { return { width: String(text).length * 5 }; },
  };
}

test("records supported calls while preserving native method results", () => {
  const raw = fakeContext();
  const recorder = captureCanvas2D(raw, { assetResolver: () => "logo" });
  const ctx = recorder.context;

  ctx.save();
  ctx.translate(4, 5);
  ctx.fillRect(1, 2, 30, 40);
  ctx.strokeRect(2, 3, 20, 10);
  ctx.fillText("FUTR", 8, 32);
  ctx.rotate(Math.PI / 2);
  ctx.restore();

  assert.equal(raw.calls.length, 7);
  const capture = recorder.toCapture();
  assert.equal(capture.payload.width, 320);
  assert.equal(capture.payload.height, 180);
  assert.equal(capture.payload.commands.length, 7);
  assert.deepEqual(capture.payload.commands[2], {
    op: "fillRect", x: 1, y: 2, width: 30, height: 40, style: "#336699",
  });
  assert.equal(capture.payload.commands[4].font, "20px Arial");
});

test("normalizes captured image assets and reports unsupported drawing operations", () => {
  const raw = fakeContext();
  const recorder = captureCanvas2D(raw, { assetResolver: () => "background" });
  recorder.context.drawImage({ width: 64, height: 32 }, 2, 3);
  recorder.context.beginPath();
  const capture = recorder.toCapture();

  assert.deepEqual(capture.assetIds, ["background"]);
  assert.equal(capture.payload.commands[0].assetId, "background");
  assert.deepEqual(capture.unsupportedOperations, ["beginPath"]);
});

test("does not claim source-cropped drawImage or non-default text alignment", () => {
  const raw = fakeContext();
  raw.textAlign = "center";
  const recorder = captureCanvas2D(raw, { assetResolver: () => "asset" });
  recorder.context.fillText("centered", 10, 20);
  recorder.context.drawImage({ width: 8, height: 8 }, 0, 0, 4, 4, 10, 10, 20, 20);
  const capture = recorder.toCapture();
  assert.deepEqual(capture.unsupportedOperations, [
    "fillTextWithNonDefaultAlignment",
    "drawImageWithSourceCrop",
  ]);
});

test("supports clearing capture state and rejects invalid contexts", () => {
  assert.throws(() => captureCanvas2D(null), TypeError);
  const recorder = captureCanvas2D(fakeContext());
  recorder.context.fillRect(0, 0, 1, 1);
  recorder.clearCapture();
  assert.equal(recorder.toCapture().payload.commands.length, 0);
});

test("preserves Canvas property setters and reports unrepresented paint state", () => {
  const raw = fakeContext();
  const recorder = captureCanvas2D(raw);
  const ctx = recorder.context;
  ctx.fillStyle = "#00ff00";
  ctx.globalAlpha = 0.5;
  ctx.fillRect(0, 0, 5, 5);

  assert.equal(raw.fillStyle, "#00ff00");
  assert.equal(raw.calls.length, 1);
  assert.deepEqual(recorder.toCapture().unsupportedOperations, [
    "fillRectWithUnsupportedCanvasState",
  ]);
});
