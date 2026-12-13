// SPDX-FileCopyrightText: 2026 Aerobag contributors
// SPDX-License-Identifier: AGPL-3.0-or-later
// @ts-check

/** @typedef {Record<string, unknown>} Control */
/** @template T
 * @typedef {{complete: () => Promise<T>, completionSatisfied: (state: T) => boolean}} Completion
 */
/** @typedef {{
 * driver: {readAction: (id: string) => Promise<Control | null>},
 * action: <T>(description: string, id: string, contract: Completion<T>) => Promise<T>
 * }} ControlRuntime
 */
/**
 * Opening an interactive surface owns the wait for its requested input.
 * Callers supply identity, never a visibility/completion predicate. Input still
 * goes through the runtime's single-action transition and unchanged deadline.
 * @param {ControlRuntime} runtime
 * @param {string} description
 * @param {string} launcherId
 * @param {string | (() => Promise<string | null>)} target
 * @returns {Promise<Control>}
 */
export async function openInteractiveControl(runtime, description, launcherId, target) {
  const state = await runtime.action(description, launcherId, {
    complete: async () => {
      const actionId = typeof target === "function" ? await target() : target;
      if (actionId !== null && (typeof actionId !== "string" || !actionId)) {
        throw new Error(`${description} must resolve a control ID or null`);
      }
      return { actionId, control: actionId ? await runtime.driver.readAction(actionId) : null };
    },
    completionSatisfied: state => Boolean(state.control),
  });
  if (!state.control) throw new Error(`${description} completed without an actionable control`);
  return state.control;
}
