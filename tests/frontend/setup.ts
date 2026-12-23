import "@testing-library/jest-dom/vitest";
import { cleanup, configure } from "@testing-library/react";
import { afterEach, vi } from "vitest";

// Pages are lazy; the first import on a cold cache takes longer than the default 1 s.
configure({ asyncUtilTimeout: 8000 });

// jsdom lacks these; Radix and Recharts need them.
globalThis.ResizeObserver = class { observe() {} unobserve() {} disconnect() {} };
Element.prototype.hasPointerCapture = () => false;
Element.prototype.scrollIntoView = () => {};

afterEach(() => { cleanup(); vi.clearAllMocks(); });
