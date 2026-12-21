function hasUnsupportedPaintState(context) {
  return (
    (context.globalAlpha !== undefined && context.globalAlpha !== 1) ||
    (context.globalCompositeOperation !== undefined &&
      context.globalCompositeOperation !== "source-over") ||
    (context.filter !== undefined && context.filter !== "none") ||
    (context.shadowBlur !== undefined && context.shadowBlur !== 0) ||
    (context.shadowOffsetX !== undefined && context.shadowOffsetX !== 0) ||
    (context.shadowOffsetY !== undefined && context.shadowOffsetY !== 0)
  );
}

const CAPTURED_METHODS = new Set([
  "save",
  "restore",
  "translate",
  "scale",
  "rotate",
  "fillRect",
  "strokeRect",
  "fillText",
  "drawImage",
]);

const UNSUPPORTED_DRAW_METHODS = new Set([
  "beginPath",
  "closePath",
  "moveTo",
  "lineTo",
  "bezierCurveTo",
  "quadraticCurveTo",
  "arc",
  "arcTo",
  "ellipse",
  "rect",
  "roundRect",
  "clip",
  "fill",
  "stroke",
  "clearRect",
  "putImageData",
  "setTransform",
  "resetTransform",
  "transform",
  "setLineDash",
]);

/**
 * Record selected Canvas 2D calls while preserving native drawing behavior.
 *
 * The wrapper is opt-in and applies only to the supplied context. It does not
 * patch global prototypes or instrument unrelated pages. assetResolver must
 * return a stable capture asset ID and retain the corresponding asset bytes
 * for the host's CaptureDocument.
 */
export function captureCanvas2D(context, { assetResolver = () => null } = {}) {
  if (!context || !context.canvas) {
    throw new TypeError("captureCanvas2D requires a CanvasRenderingContext2D-like object");
  }
  if (typeof assetResolver !== "function") {
    throw new TypeError("assetResolver must be a function");
  }

  const commands = [];
  const unsupportedOperations = [];
  const assetIds = new Set();

  const recordUnsupported = (operation) => {
    commands.push({ op: operation });
    unsupportedOperations.push(operation);
  };

  const capture = (operation, args, target) => {
    switch (operation) {
      case "save":
      case "restore":
        commands.push({ op: operation });
        return;
      case "translate":
        commands.push({ op: operation, x: args[0], y: args[1] });
        return;
      case "scale":
        commands.push({ op: operation, x: args[0], y: args[1] });
        return;
      case "rotate":
        commands.push({ op: operation, radians: args[0] });
        return;
      case "fillRect":
        commands.push({
          op: operation,
          x: args[0],
          y: args[1],
          width: args[2],
          height: args[3],
          style: typeof target.fillStyle === "string" ? target.fillStyle : null,
        });
        return;
      case "strokeRect":
        commands.push({
          op: operation,
          x: args[0],
          y: args[1],
          width: args[2],
          height: args[3],
          lineWidth: target.lineWidth,
          style: typeof target.strokeStyle === "string" ? target.strokeStyle : null,
        });
        return;
      case "fillText": {
        if (target.textAlign !== "start" || target.textBaseline !== "alphabetic") {
          recordUnsupported("fillTextWithNonDefaultAlignment");
          return;
        }
        const fontPrefix = String(target.font).split("px", 1)[0].trim().split(/\\s+/);
        if (fontPrefix.slice(0, -1).some((modifier) => modifier !== "normal")) {
          recordUnsupported("fillTextWithUnsupportedFont");
          return;
        }
        commands.push({
          op: operation,
          text: String(args[0]),
          x: args[1],
          y: args[2],
          font: target.font,
          style: typeof target.fillStyle === "string" ? target.fillStyle : null,
        });
        return;
      }
      case "drawImage": {
        let assetId;
        try {
          assetId = assetResolver(args[0]);
        } catch {
          recordUnsupported("drawImageAssetCaptureFailed");
          return;
        }
        if (typeof assetId !== "string" || assetId.length === 0) {
          recordUnsupported("drawImageWithoutCapturedAsset");
          return;
        }
        let x;
        let y;
        let width;
        let height;
        if (args.length === 3) {
          [x, y] = args.slice(1);
          width = args[0]?.width;
          height = args[0]?.height;
        } else if (args.length === 5) {
          [, x, y, width, height] = args;
        } else {
          recordUnsupported("drawImageWithSourceCrop");
          return;
        }
        if (![x, y, width, height].every(Number.isFinite) || width <= 0 || height <= 0) {
          recordUnsupported("drawImageWithInvalidGeometry");
          return;
        }
        assetIds.add(assetId);
        commands.push({ op: operation, assetId, x, y, width, height });
        return;
      }
      default:
        return;
    }
  };

  const wrapped = new Proxy(context, {
    get(target, property, receiver) {
      const value = Reflect.get(target, property, target);
      if (typeof value !== "function") return value;

      const operation = typeof property === "string" ? property : "";
      if (!CAPTURED_METHODS.has(operation) && !UNSUPPORTED_DRAW_METHODS.has(operation)) {
        return value.bind(target);
      }

      return (...args) => {
        const result = Reflect.apply(value, target, args);
        if (CAPTURED_METHODS.has(operation)) {
          const isPaint = ["fillRect", "strokeRect", "fillText", "drawImage"].includes(operation);
          if (isPaint && hasUnsupportedPaintState(target)) {
            recordUnsupported(`${operation}WithUnsupportedCanvasState`);
          } else {
            capture(operation, args, target);
          }
        } else {
          recordUnsupported(operation);
        }
        return result;
      };
    },
    set(target, property, value) {
      // WebIDL-backed Canvas properties require the actual context as setter receiver.
      return Reflect.set(target, property, value, target);
    },
  });

  return {
    context: wrapped,
    toCapture() {
      const payload = {
        width: context.canvas.width,
        height: context.canvas.height,
        commands: commands.slice(),
      };
      return {
        payload,
        json: JSON.stringify(payload),
        assetIds: [...assetIds].sort(),
        unsupportedOperations: unsupportedOperations.slice(),
      };
    },
    clearCapture() {
      commands.length = 0;
      unsupportedOperations.length = 0;
      assetIds.clear();
    },
  };
}
