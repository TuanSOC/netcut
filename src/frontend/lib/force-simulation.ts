export interface SimNode {
  id: number;
  x: number;
  y: number;
  vx: number;
  vy: number;
  layer: "gateway" | "local" | "segment" | "routed";
  pinned: boolean;
}

export interface SimEdge {
  source: number;
  target: number;
}

export interface SimState {
  nodes: SimNode[];
  edges: SimEdge[];
  width: number;
  height: number;
}

const REPULSION = 5000;
const ATTRACTION = 0.005;
const CENTER_PULL = 0.01;
const DAMPING = 0.85;
const MAX_VELOCITY = 8;
const COOLDOWN_THRESHOLD = 0.3;

const LAYER_RADIUS: Record<SimNode["layer"], number> = {
  gateway: 0,
  local: 80,
  segment: 200,
  routed: 350,
};

export function createSimulation(
  devices: { id: number; isGateway: boolean; isLocal: boolean; mac: string | null }[],
  width: number,
  height: number,
): SimState {
  const cx = width / 2;
  const cy = height / 2;
  const nodes: SimNode[] = [];
  const edges: SimEdge[] = [];
  const gatewayId = devices.find((d) => d.isGateway)?.id;

  for (let i = 0; i < devices.length; i++) {
    const d = devices[i];
    const layer: SimNode["layer"] = d.isGateway
      ? "gateway"
      : d.isLocal
        ? "local"
        : d.mac
          ? "segment"
          : "routed";
    const r = LAYER_RADIUS[layer];
    const angle = (i / Math.max(devices.length, 1)) * Math.PI * 2 + Math.random() * 0.3;
    nodes.push({
      id: d.id,
      x: cx + Math.cos(angle) * r + (Math.random() - 0.5) * 20,
      y: cy + Math.sin(angle) * r + (Math.random() - 0.5) * 20,
      vx: 0,
      vy: 0,
      layer,
      pinned: false,
    });
    if (gatewayId !== undefined && !d.isGateway) {
      edges.push({ source: d.id, target: gatewayId });
    }
  }
  return { nodes, edges, width, height };
}

export function tick(state: SimState): SimState {
  const { nodes } = state;
  const cx = state.width / 2;
  const cy = state.height / 2;
  const n = nodes.length;

  for (let i = 0; i < n; i++) {
    const a = nodes[i];
    if (a.pinned) continue;

    let fx = 0;
    let fy = 0;

    // Repulsion between all pairs
    for (let j = 0; j < n; j++) {
      if (i === j) continue;
      const b = nodes[j];
      let dx = a.x - b.x;
      let dy = a.y - b.y;
      const distSq = dx * dx + dy * dy;
      if (distSq < 1) { dx = Math.random() - 0.5; dy = Math.random() - 0.5; }
      const dist = Math.sqrt(distSq || 1);
      const force = REPULSION / (distSq || 1);
      fx += (dx / dist) * force;
      fy += (dy / dist) * force;
    }

    // Centering
    fx += (cx - a.x) * CENTER_PULL;
    fy += (cy - a.y) * CENTER_PULL;

    // Layer bias
    const targetR = LAYER_RADIUS[a.layer];
    const dx2 = a.x - cx;
    const dy2 = a.y - cy;
    const currentR = Math.sqrt(dx2 * dx2 + dy2 * dy2) || 1;
    const rDiff = (targetR - currentR) * 0.02;
    fx += (dx2 / currentR) * rDiff;
    fy += (dy2 / currentR) * rDiff;

    a.vx = (a.vx + fx) * DAMPING;
    a.vy = (a.vy + fy) * DAMPING;

    const v = Math.sqrt(a.vx * a.vx + a.vy * a.vy);
    if (v > MAX_VELOCITY) {
      a.vx = (a.vx / v) * MAX_VELOCITY;
      a.vy = (a.vy / v) * MAX_VELOCITY;
    }
  }

  // Edge attraction
  for (const edge of state.edges) {
    const src = nodes.find((n) => n.id === edge.source);
    const tgt = nodes.find((n) => n.id === edge.target);
    if (!src || !tgt) continue;
    const dx = tgt.x - src.x;
    const dy = tgt.y - src.y;
    const force = ATTRACTION;
    if (!src.pinned) { src.vx += dx * force; src.vy += dy * force; }
    if (!tgt.pinned) { tgt.vx -= dx * force; tgt.vy -= dy * force; }
  }

  // Integrate
  for (const node of nodes) {
    if (node.pinned) continue;
    node.x += node.vx;
    node.y += node.vy;
  }

  return state;
}

export function isCooled(state: SimState): boolean {
  let maxV = 0;
  for (const n of state.nodes) {
    const v = n.vx * n.vx + n.vy * n.vy;
    if (v > maxV) maxV = v;
  }
  return maxV < COOLDOWN_THRESHOLD * COOLDOWN_THRESHOLD;
}

export function findNodeAt(
  state: SimState,
  wx: number,
  wy: number,
  radius = 20,
): SimNode | null {
  let closest: SimNode | null = null;
  let closestDist = radius * radius;
  for (const n of state.nodes) {
    const dx = n.x - wx;
    const dy = n.y - wy;
    const d = dx * dx + dy * dy;
    if (d < closestDist) {
      closestDist = d;
      closest = n;
    }
  }
  return closest;
}
