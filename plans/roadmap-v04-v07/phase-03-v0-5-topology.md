---
phase: 3
title: "v0.5 Topology"
status: pending
effort: "5d"
priority: P1
dependencies: [2]
---

# Phase 3: v0.5 — Interactive Topology Graph

## Overview

Replace the static card-based topology page with an interactive force-directed network graph rendered on HTML Canvas. No external graph library (d3, vis.js) — custom simulation keeps the bundle small. Reuses the existing `layers()` function for initial node placement, then applies physics for organic layout.

## Architecture

### Force Simulation Engine (pure functions, no DOM)

```
SimState { nodes: Node[], edges: Edge[] }
Node { id, x, y, vx, vy, layer, pinned }
Edge { source, target }

tick(state, dt) → state
  applyRepulsion(state)    // coulomb between all pairs
  applyAttraction(state)   // hooke on edges
  applyCentering(state)    // gentle pull toward center
  applyLayerBias(state)    // gateway→center, routed→outer
  integrateVelocity(state, dt, damping=0.9)
```

### Canvas Renderer

- `drawEdge(ctx, edge)` — gray line, thicker if both online
- `drawNode(ctx, node, device)` — circle fill by trust (green/yellow/red/gray), category icon text, 0.4 opacity if offline, pulsing ring if cut/blocked
- `drawLabel(ctx, node, device)` — hostname or IP below node
- Full redraw each frame via `requestAnimationFrame`

### Interaction Layer

- **Hit testing**: spatial hash grid (cell size ~50px) for O(1) click lookup
- **Drag**: mousedown on node → pin, mousemove → update position, mouseup → unpin
- **Pan**: mousedown on canvas → drag viewport offset
- **Zoom**: wheel → scale factor (0.2–5.0), pinch on trackpad
- **Click**: select node → open device sheet via `useApp.getState().select(id)`
- **Double-click**: reset viewport to center

### Performance Target

- 500 nodes smooth at 60fps
- Spatial hashing for hit testing avoids O(n) scan
- Skip force tick when simulation has cooled (max velocity < threshold)
- Offscreen nodes: skip draw (viewport culling)

## Related Code Files

| File | Role |
|------|------|
| `src/frontend/pages/topology.tsx` | Current static card layout — **replace content** |
| `src/frontend/stores/app.ts` | `devices`, `select()` for sheet opening |
| `src/frontend/components/device-sheet.tsx` | Opens on device select |
| `src/frontend/i18n/en.ts` | Add topology interaction keys |
| `src/frontend/i18n/vi.ts` | Vietnamese translations |

## New Files

| File | Purpose |
|------|---------|
| `src/frontend/components/network-graph.tsx` | Canvas graph component (simulation + renderer + interactions) |
| `src/frontend/lib/force-simulation.ts` | Pure force simulation engine (testable without DOM) |

## Implementation Steps

### Step 1: Force simulation engine (`lib/force-simulation.ts`)

- [ ] Define `SimNode`, `SimEdge`, `SimState` types
- [ ] `createSimulation(devices, gateway)` — initialize node positions using `layers()` mapping: gateway at center, local nearby, segment mid-ring, routed outer ring
- [ ] `tick(state, dt)` — apply forces: repulsion (inverse-square, capped), edge attraction (Hooke), centering, layer bias
- [ ] `cooldown(state)` → boolean — true when max velocity below threshold (stop ticking to save CPU)
- [ ] Unit tests: tick converges, nodes don't overlap gateway, cooldown triggers

### Step 2: Canvas renderer

- [ ] `drawGraph(ctx, state, devices, viewport, theme)` — full frame draw
- [ ] Node rendering: 20px circle, fill color by `trust_level` (trusted→green, flagged→red, default→yellow), gray+0.4 opacity when offline
- [ ] Edge rendering: 1px gray line from device to its gateway
- [ ] Label rendering: `display_name || hostname || ip` centered below node, truncated to 12 chars
- [ ] Pulsing ring animation for cut/blocked devices (sin-based radius oscillation)
- [ ] Category icon: single emoji or letter inside circle (R=router, P=phone, L=laptop, S=server, ?=unknown)
- [ ] Dark/light theme: read from `useApp` theme state, adjust background + text colors

### Step 3: Interaction layer

- [ ] Spatial hash grid: build on each tick, `findNodeAt(x, y)` returns nearest node within radius
- [ ] Mouse event handlers: `onMouseDown`, `onMouseMove`, `onMouseUp`, `onWheel`, `onDblClick`
- [ ] Drag: pin node on mousedown, update `x,y` on mousemove, unpin on mouseup
- [ ] Pan: shift+drag or drag on empty space → adjust viewport offset
- [ ] Zoom: wheel delta → multiply scale factor (clamp 0.2–5.0), zoom toward cursor position
- [ ] Click (no drag): `select(node.deviceId)` to open device sheet
- [ ] Double-click: reset viewport to `{x:0, y:0, scale:1}` with smooth transition

### Step 4: NetworkGraph component (`components/network-graph.tsx`)

- [ ] `useRef<HTMLCanvasElement>` + `useEffect` for setup/teardown
- [ ] `useApp(s => s.devices)` → rebuild simulation when device list changes (debounce 500ms)
- [ ] `requestAnimationFrame` loop: tick simulation if not cooled, draw frame, check interactions
- [ ] Resize observer: canvas fills parent, update dimensions + redraw
- [ ] Cleanup: cancel animation frame on unmount

### Step 5: Controls overlay

- [ ] Zoom in/out buttons (top-right corner, absolute positioned)
- [ ] Reset layout button — reinitialize simulation from `layers()`
- [ ] Toggle: show/hide offline devices (filter from simulation)
- [ ] Device count badge showing `online / total`

### Step 6: Integrate into topology page

- [ ] Replace card-based layout in `pages/topology.tsx` with `<NetworkGraph />`
- [ ] Keep page header and any existing controls
- [ ] Full-height layout: `h-[calc(100vh-header)]` for canvas container

### Step 7: i18n keys

- [ ] `en.ts`: `topo.drag_hint`, `topo.zoom_hint`, `topo.reset`, `topo.toggle_offline`, `topo.online_count`
- [ ] `vi.ts`: Vietnamese equivalents

### Step 8: Performance validation

- [ ] Create dev-only test: generate 500 synthetic devices, render graph
- [ ] Verify 60fps with Chrome DevTools Performance panel
- [ ] Verify click/drag responsiveness at 500 nodes
- [ ] Memory: no leaks on repeated device list updates (animation frame cleanup)

## Success Criteria

- [ ] Force-directed graph renders all devices from store with correct colors by trust level
- [ ] Gateway node centered, layer rings visible (local/segment/routed)
- [ ] Click node opens device sheet
- [ ] Drag nodes to rearrange, positions persist during session
- [ ] Scroll zoom works smoothly
- [ ] Offline devices shown at reduced opacity (or hidden via toggle)
- [ ] Cut/blocked devices show pulsing ring indicator
- [ ] 500 nodes renders at 60fps
- [ ] Dark/light theme supported
- [ ] No external graph library added to bundle

## Risk Assessment

| Risk | Impact | Mitigation |
|------|--------|------------|
| Canvas hit testing inaccurate at zoom extremes | Medium | Spatial hash rebuilt per frame, transform mouse coords to world space |
| Force simulation oscillates / never settles | Medium | Damping factor 0.9, cooldown threshold, cap max velocity |
| Performance degrades >500 nodes | Low | Viewport culling, skip offscreen draws, reduce tick rate when cooled |
| Accessibility (keyboard nav) | Low | Phase 1: mouse only, add keyboard nav as follow-up if needed |
