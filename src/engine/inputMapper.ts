export const TOUCH_DOWN = 0;
export const TOUCH_UP = 1;
export const TOUCH_MOVE = 2;

export const KEY_DOWN = 0;
export const KEY_UP = 1;

export type DeviceNavAction =
  | "back"
  | "home"
  | "recents"
  | "power"
  | "volume_up"
  | "volume_down"
  | "rotate"
  | "screen_off"
  | "screen_on";

/**
 * Maps a DOM pointer event on `<canvas>` to Android device pixel coordinates.
 */
export function mapPointerToDevice(
  canvas: HTMLCanvasElement,
  clientX: number,
  clientY: number,
  deviceWidth: number,
  deviceHeight: number
): { x: number; y: number } {
  const rect = canvas.getBoundingClientRect();
  if (rect.width <= 0 || rect.height <= 0) {
    return { x: 0, y: 0 };
  }

  const normX = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
  const normY = Math.min(1, Math.max(0, (clientY - rect.top) / rect.height));

  return {
    x: Math.round(normX * deviceWidth),
    y: Math.round(normY * deviceHeight),
  };
}

const CODE_TO_AKEYCODE: Record<string, number> = {
  Backspace: 67,
  Tab: 61,
  Enter: 66,
  NumpadEnter: 66,
  Escape: 111,
  Space: 62,
  ArrowUp: 19,
  ArrowDown: 20,
  ArrowLeft: 21,
  ArrowRight: 22,
  Home: 122,
  End: 123,
  Delete: 112,
  PageUp: 92,
  PageDown: 93,
};

/**
 * Maps special DOM `KeyboardEvent.code` values to Android `AKEYCODE_*` constants.
 * Printable single characters are injected via `sendTextInput` for accurate Unicode/layout support.
 */
export function mapSpecialKeyToAndroidKeycode(code: string): number | null {
  return CODE_TO_AKEYCODE[code] ?? null;
}

export function normalizeWheelDeltaToI16(delta: number): number {
  const clamped = Math.max(-1, Math.min(1, -delta / 120));
  return Math.round(clamped * 32767);
}
