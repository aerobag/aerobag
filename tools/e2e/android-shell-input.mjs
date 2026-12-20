// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

const SOURCES = new Set([
  "touchscreen", "touchpad", "touchnavigation", "mouse", "stylus", "trackball", "pointer",
  "keyboard", "dpad", "gamepad", "joystick", "mouse_relative", "rotaryencoder",
]);
const GESTURES = new Set(["tap", "swipe", "draganddrop", "motionevent", "scroll", "press", "roll"]);

// Shared by the journey audit and the final adb argv check. Android accepts
// both "input" and "cmd input", with optional source and display arguments.
export function isShellTouch(command) {
  if (!command.includes("input")) return false;
  const words = command.split(/[\s;&|'"]+/);
  return words.some((word, index) => {
    if (word !== "input" && !word.endsWith("/input")) return false;
    let action = index + 1;
    if (SOURCES.has(words[action])) action++;
    if (words[action] === "-d") action += 2;
    return GESTURES.has(words[action]);
  });
}

export const SHELL_TOUCH_ERROR = "Send physical Android touches through the semantic driver";
