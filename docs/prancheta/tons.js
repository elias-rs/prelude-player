// Até 4 tons vivos tirados da capa, para as ondas. Mesma conta de tons.rs.
const FAIXAS = 24;
const hsv = ([r, g, b]) => { const m = Math.max(r, g, b), d = m - Math.min(r, g, b); if (!d) return [0, 0, m]; const h = m === r ? (((g - b) / d) % 6 + 6) % 6 : m === g ? (b - r) / d + 2 : (r - g) / d + 4; return [h / 6, d / m, m]; };
const deHsv = (h, s, v) => [5, 3, 1].map((n) => { const k = (n + h * 6) % 6; return v - v * s * Math.min(1, Math.max(0, Math.min(k, 4 - k))); });
const luz = (c) => c.map((v) => v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4).reduce((a, v, i) => a + v * [0.2126, 0.7152, 0.0722][i], 0);
function viva(h, s) { let v = 0.95, sat = Math.min(0.78, Math.max(0.45, s)), c = deHsv(h, sat, v); while (luz(c) < 0.3 && sat > 0.2) { sat -= 0.05; v = 1; c = deHsv(h, sat, v); } return c; }
const clara = (c, q) => c.map((v) => v + (1 - v) * q);

export function tons(px) {
  const f = Array.from({ length: FAIXAS }, () => [0, 0, 0, 0]);
  for (let i = 0; i < px.length; i += 4) {
    const c = [px[i] / 255, px[i + 1] / 255, px[i + 2] / 255], [h, s, v] = hsv(c), p = s * s * v, b = f[Math.floor(h * FAIXAS) % FAIXAS];
    b[0] += p; c.forEach((x, k) => { b[k + 1] += x * p; });
  }
  const dist = (a, b) => Math.min(Math.abs(a - b), FAIXAS - Math.abs(a - b)), escolhidas = [];
  const ordem = f.map((_, i) => i).sort((a, b) => f[b][0] - f[a][0]), maior = f[ordem[0]][0];
  if (maior / (px.length / 4) < 0.004) return null; // capa em preto e branco
  for (const i of ordem) if (escolhidas.length < 4 && f[i][0] > maior * 0.05 && escolhidas.every((j) => dist(i, j) >= 2)) escolhidas.push(i);
  const cores = escolhidas.map((i) => { const [h, s] = hsv(f[i].slice(1).map((c) => c / f[i][0])); return viva(h, s); });
  return completa(cores);
}
// Capa com poucas cores: completa com versões mais claras e vizinhas das que existem
export function completa(c) {
  const [h, s] = hsv(c[0]), extra = [clara(c[0], 0.45), viva((h + 0.07) % 1, s), clara(c[1] || c[0], 0.65)];
  return [...c, ...extra].slice(0, 4).map((t) => `rgb(${t.map((v) => Math.round(v * 255))})`);
}
