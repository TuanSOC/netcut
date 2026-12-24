import { Maximize2, Minus, Plus, RotateCcw } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { createSimulation, findNodeAt, isCooled, tick, type SimNode, type SimState } from "@/lib/force-simulation";
import { useApp } from "@/stores/app";
import type { Device } from "@/types";

interface Viewport { ox: number; oy: number; scale: number }

const NODE_RADIUS = 18;
const LABEL_ICONS: Record<string, string> = {
  router: "R", computer: "C", laptop: "L", smartphone: "P", printer: "⎙", iot: "◉", server: "S", unknown: "?",
};
const TRUST_COLORS: Record<string, { light: string; dark: string }> = {
  trusted: { light: "#16a34a", dark: "#22c55e" },
  flagged: { light: "#dc2626", dark: "#ef4444" },
  unknown: { light: "#ca8a04", dark: "#eab308" },
};

function screenToWorld(sx: number, sy: number, vp: Viewport): [number, number] {
  return [(sx - vp.ox) / vp.scale, (sy - vp.oy) / vp.scale];
}

function getDeviceMap(devices: Device[]): Map<number, Device> {
  const m = new Map<number, Device>();
  for (const d of devices) m.set(d.id, d);
  return m;
}

function isDark(): boolean {
  return document.documentElement.classList.contains("dark");
}

function drawGraph(
  ctx: CanvasRenderingContext2D,
  state: SimState,
  deviceMap: Map<number, Device>,
  vp: Viewport,
  cuts: Set<number>,
  blocked: Set<number>,
  animT: number,
) {
  const { width, height } = ctx.canvas;
  const dark = isDark();
  ctx.clearRect(0, 0, width, height);
  ctx.save();
  ctx.translate(vp.ox, vp.oy);
  ctx.scale(vp.scale, vp.scale);

  // Edges
  ctx.strokeStyle = dark ? "rgba(255,255,255,0.1)" : "rgba(0,0,0,0.1)";
  ctx.lineWidth = 1 / vp.scale;
  for (const edge of state.edges) {
    const src = state.nodes.find((n) => n.id === edge.source);
    const tgt = state.nodes.find((n) => n.id === edge.target);
    if (!src || !tgt) continue;
    const sd = deviceMap.get(src.id);
    const td = deviceMap.get(tgt.id);
    if (sd?.online && td?.online) {
      ctx.strokeStyle = dark ? "rgba(255,255,255,0.25)" : "rgba(0,0,0,0.2)";
      ctx.lineWidth = 1.5 / vp.scale;
    }
    ctx.beginPath();
    ctx.moveTo(src.x, src.y);
    ctx.lineTo(tgt.x, tgt.y);
    ctx.stroke();
    ctx.strokeStyle = dark ? "rgba(255,255,255,0.1)" : "rgba(0,0,0,0.1)";
    ctx.lineWidth = 1 / vp.scale;
  }

  // Nodes
  for (const node of state.nodes) {
    const d = deviceMap.get(node.id);
    if (!d) continue;
    const r = NODE_RADIUS;
    ctx.globalAlpha = d.online ? 1 : 0.4;

    // Pulsing ring for cut/blocked
    if (cuts.has(d.id) || blocked.has(d.id)) {
      const pulseR = r + 4 + Math.sin(animT * 3) * 3;
      ctx.beginPath();
      ctx.arc(node.x, node.y, pulseR, 0, Math.PI * 2);
      ctx.strokeStyle = "#ef4444";
      ctx.lineWidth = 2 / vp.scale;
      ctx.stroke();
    }

    // Circle
    const trustColor = TRUST_COLORS[d.trust] ?? TRUST_COLORS.unknown;
    const fill = dark ? trustColor.dark : trustColor.light;
    ctx.beginPath();
    ctx.arc(node.x, node.y, r, 0, Math.PI * 2);
    ctx.fillStyle = d.online ? fill : (dark ? "#555" : "#bbb");
    ctx.fill();

    // Gateway/local ring
    if (d.isGateway || d.isLocal) {
      ctx.lineWidth = 2.5 / vp.scale;
      ctx.strokeStyle = dark ? "#fff" : "#000";
      ctx.stroke();
    }

    // Category icon
    ctx.globalAlpha = 1;
    ctx.fillStyle = dark ? "#000" : "#fff";
    ctx.font = `bold ${Math.round(14)}px system-ui`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(LABEL_ICONS[d.category] ?? "?", node.x, node.y);

    // Label
    const label = d.name ?? d.hostname ?? d.ip;
    const truncated = label.length > 14 ? label.slice(0, 13) + "…" : label;
    ctx.globalAlpha = d.online ? 0.9 : 0.5;
    ctx.fillStyle = dark ? "#ccc" : "#333";
    ctx.font = `11px system-ui`;
    ctx.fillText(truncated, node.x, node.y + r + 12);
  }

  ctx.globalAlpha = 1;
  ctx.restore();
}

export function NetworkGraph({ devices, showOffline }: { devices: Device[]; showOffline: boolean }) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const stateRef = useRef<SimState | null>(null);
  const vpRef = useRef<Viewport>({ ox: 0, oy: 0, scale: 1 });
  const dragRef = useRef<{ node: SimNode | null; panning: boolean; startX: number; startY: number; startOx: number; startOy: number } | null>(null);
  const animRef = useRef(0);
  const [, forceRender] = useState(0);
  const select = useApp((s) => s.select);
  const cuts = useApp((s) => s.cuts);
  const access = useApp((s) => s.access);
  // Built outside the selectors: a selector returning a new object each call loops forever.
  const cutIds = new Set(cuts.map((c) => c.deviceId));
  const blockedIds = new Set(access.filter((a) => a.mode !== "open").map((a) => a.deviceId));

  const filtered = showOffline ? devices : devices.filter((d) => d.online || d.isGateway);
  const deviceMap = getDeviceMap(filtered);

  // Rebuild simulation when devices change
  const deviceKey = filtered.map((d) => d.id).join(",");
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || filtered.length === 0) return;
    const rebuild = () => {
      const rect = canvas.getBoundingClientRect();
      const w = rect.width || 800;
      const h = rect.height || 600;
      const sim = createSimulation(
        filtered.map((d) => ({ id: d.id, isGateway: d.isGateway, isLocal: d.isLocal, mac: d.mac })),
        w, h,
      );
      stateRef.current = sim;
      vpRef.current = { ox: 0, oy: 0, scale: 1 };
    };
    // Delay to ensure layout is computed
    requestAnimationFrame(rebuild);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [deviceKey]);

  // Animation loop
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    let raf = 0;
    let cooledFrames = 0;
    const loop = () => {
      const state = stateRef.current;
      const ctx = canvas.getContext("2d");
      if (!state || !ctx) return;
      if (cooledFrames < 300) {
        tick(state);
        if (isCooled(state)) cooledFrames++;
        else cooledFrames = 0;
      }
      animRef.current += 0.016;
      drawGraph(ctx, state, deviceMap, vpRef.current, cutIds, blockedIds, animRef.current);
      raf = requestAnimationFrame(loop);
    };
    raf = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(raf);
  });

  // Resize — sync the bitmap to the CSS layout and update the simulation's center
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const parent = canvas.parentElement!;
    const obs = new ResizeObserver((entries) => {
      for (const entry of entries) {
        const { width, height } = entry.contentRect;
        if (width === 0 || height === 0) continue;
        canvas.width = width * devicePixelRatio;
        canvas.height = height * devicePixelRatio;
        const ctx = canvas.getContext("2d");
        if (ctx) ctx.scale(devicePixelRatio, devicePixelRatio);
        const st = stateRef.current;
        if (st) { st.width = width; st.height = height; }
      }
    });
    obs.observe(parent);
    return () => obs.disconnect();
  }, []);

  const handleMouseDown = useCallback((e: React.MouseEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current;
    const state = stateRef.current;
    if (!canvas || !state) return;
    const rect = canvas.getBoundingClientRect();
    const sx = e.clientX - rect.left;
    const sy = e.clientY - rect.top;
    const [wx, wy] = screenToWorld(sx, sy, vpRef.current);
    const hit = findNodeAt(state, wx, wy, NODE_RADIUS + 5);
    if (hit) {
      hit.pinned = true;
      dragRef.current = { node: hit, panning: false, startX: sx, startY: sy, startOx: 0, startOy: 0 };
    } else {
      const vp = vpRef.current;
      dragRef.current = { node: null, panning: true, startX: sx, startY: sy, startOx: vp.ox, startOy: vp.oy };
    }
  }, []);

  const handleMouseMove = useCallback((e: React.MouseEvent<HTMLCanvasElement>) => {
    const drag = dragRef.current;
    const canvas = canvasRef.current;
    if (!drag || !canvas) return;
    const rect = canvas.getBoundingClientRect();
    const sx = e.clientX - rect.left;
    const sy = e.clientY - rect.top;
    if (drag.node) {
      const [wx, wy] = screenToWorld(sx, sy, vpRef.current);
      drag.node.x = wx;
      drag.node.y = wy;
      drag.node.vx = 0;
      drag.node.vy = 0;
    } else if (drag.panning) {
      const dx = sx - drag.startX;
      const dy = sy - drag.startY;
      vpRef.current.ox = drag.startOx + dx;
      vpRef.current.oy = drag.startOy + dy;
    }
  }, []);

  const handleMouseUp = useCallback(() => {
    const drag = dragRef.current;
    if (drag?.node) {
      const moved = drag.node.x !== drag.startX || drag.node.y !== drag.startY;
      drag.node.pinned = false;
      if (!moved) select(drag.node.id);
    }
    dragRef.current = null;
  }, [select]);

  const handleClick = useCallback((e: React.MouseEvent<HTMLCanvasElement>) => {
    if (dragRef.current) return;
    const canvas = canvasRef.current;
    const state = stateRef.current;
    if (!canvas || !state) return;
    const rect = canvas.getBoundingClientRect();
    const sx = e.clientX - rect.left;
    const sy = e.clientY - rect.top;
    const [wx, wy] = screenToWorld(sx, sy, vpRef.current);
    const hit = findNodeAt(state, wx, wy, NODE_RADIUS + 5);
    if (hit) select(hit.id);
  }, [select]);

  const handleWheel = useCallback((e: React.WheelEvent<HTMLCanvasElement>) => {
    e.preventDefault();
    const canvas = canvasRef.current;
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const mx = e.clientX - rect.left;
    const my = e.clientY - rect.top;
    const vp = vpRef.current;
    const factor = e.deltaY > 0 ? 0.9 : 1.1;
    const newScale = Math.max(0.2, Math.min(5, vp.scale * factor));
    vp.ox = mx - (mx - vp.ox) * (newScale / vp.scale);
    vp.oy = my - (my - vp.oy) * (newScale / vp.scale);
    vp.scale = newScale;
    forceRender((n) => n + 1);
  }, []);

  const handleDblClick = useCallback(() => {
    vpRef.current = { ox: 0, oy: 0, scale: 1 };
    forceRender((n) => n + 1);
  }, []);

  const zoom = (dir: 1 | -1) => {
    const vp = vpRef.current;
    const canvas = canvasRef.current;
    if (!canvas) return;
    const cx = canvas.getBoundingClientRect().width / 2;
    const cy = canvas.getBoundingClientRect().height / 2;
    const factor = dir > 0 ? 1.2 : 0.8;
    const newScale = Math.max(0.2, Math.min(5, vp.scale * factor));
    vp.ox = cx - (cx - vp.ox) * (newScale / vp.scale);
    vp.oy = cy - (cy - vp.oy) * (newScale / vp.scale);
    vp.scale = newScale;
    forceRender((n) => n + 1);
  };

  const resetLayout = () => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    stateRef.current = createSimulation(
      filtered.map((d) => ({ id: d.id, isGateway: d.isGateway, isLocal: d.isLocal, mac: d.mac })),
      rect.width,
      rect.height,
    );
    vpRef.current = { ox: 0, oy: 0, scale: 1 };
  };

  return (
    <div className="relative h-full w-full">
      <canvas
        ref={canvasRef}
        className="h-full w-full cursor-grab active:cursor-grabbing"
        onMouseDown={handleMouseDown}
        onMouseMove={handleMouseMove}
        onMouseUp={handleMouseUp}
        onClick={handleClick}
        onWheel={handleWheel}
        onDoubleClick={handleDblClick}
      />
      <div className="absolute right-3 top-3 flex flex-col gap-1">
        <Button size="icon" variant="outline" className="size-8" onClick={() => zoom(1)}><Plus className="size-4" /></Button>
        <Button size="icon" variant="outline" className="size-8" onClick={() => zoom(-1)}><Minus className="size-4" /></Button>
        <Button size="icon" variant="outline" className="size-8" onClick={resetLayout}><RotateCcw className="size-4" /></Button>
        <Button size="icon" variant="outline" className="size-8" onClick={handleDblClick}><Maximize2 className="size-4" /></Button>
      </div>
      <div className="absolute bottom-3 left-3 rounded bg-card/80 px-2 py-1 text-xs text-muted-foreground backdrop-blur">
        {filtered.filter((d) => d.online).length} / {filtered.length} online
      </div>
    </div>
  );
}
