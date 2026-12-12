// @vitest-environment jsdom
// SPDX-FileCopyrightText: 2026 Aerobag contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

import { act } from "react";
import { createRoot } from "react-dom/client";
import { expect, it, vi } from "vitest";
import { FlightPlanWorkspaceLayout } from "./FlightPlanWorkspaceLayout";

it("measures the workspace after browser layout, including resize and remount", async () => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true);
  const observers: Array<{ notify: () => void; disconnect: ReturnType<typeof vi.fn> }> = [];
  vi.stubGlobal("ResizeObserver", class {
    disconnect = vi.fn();
    constructor(notify: () => void) { observers.push({ notify, disconnect: this.disconnect }); }
    observe() {}
  });
  let height = 800;
  const frameRead = vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockImplementation(() => height);
  const bandRead = vi.spyOn(HTMLElement.prototype, "scrollHeight", "get").mockReturnValue(76);
  const host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  const mount = () => act(async () => root.render(
    <FlightPlanWorkspaceLayout slot="active" band={<div>Standby</div>}><div>Editor</div></FlightPlanWorkspaceLayout>,
  ));
  try {
    await mount();
    // Synchronous geometry reads in componentDidMount force layout of the
    // entire newly mounted app, including pages hidden by visibility: hidden.
    expect(frameRead).not.toHaveBeenCalled();
    expect(bandRead).not.toHaveBeenCalled();
    const frame = host.firstElementChild as HTMLElement;
    observers[0].notify();
    expect(frame.style.getPropertyValue("--plan-band-height")).toBe("76px");
    expect(frame.style.getPropertyValue("--plan-editor-height")).toBe("716px");
    height = 100;
    observers[0].notify();
    expect(frame.style.getPropertyValue("--plan-band-height")).toBe("50px");
    expect(frame.style.getPropertyValue("--plan-editor-height")).toBe("42px");
    await act(async () => root.render(null));
    expect(observers[0].disconnect).toHaveBeenCalledOnce();
    frameRead.mockClear(); bandRead.mockClear();
    await mount();
    expect(frameRead).not.toHaveBeenCalled();
    expect(bandRead).not.toHaveBeenCalled();
    observers[1].notify();
    expect((host.firstElementChild as HTMLElement).style.getPropertyValue("--plan-editor-height")).toBe("42px");
  } finally {
    await act(async () => root.unmount());
    host.remove();
    vi.restoreAllMocks(); vi.unstubAllGlobals();
  }
});
