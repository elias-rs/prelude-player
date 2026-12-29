// A barra de progresso: UMA gota deitada, reta, com a cabeça à direita.
// A cabeça marca o tempo; o que já tocou é a cauda. Atrás da cauda correm as ondas:
// nascem à esquerda, viajam para a direita e crescem, como se empurrassem a gota.
// Quanto mais a música avança, mais ondas aparecem. Mesma conta de wave.rs.

export const GOTA = {
  cabeca: 0.29,  // raio da cabeça em relação à altura da barra
  contorno: 0.06, // espessura do anel em volta da gota, em relação à altura
  pescoco: 6,    // comprimento do afunilamento, em raios
};
// Colinas longas, cada uma no seu passo: se juntam, se separam e somem suaves nas pontas.
// [comprimento em px, velocidade em px/s, altura, fase, aparece de, até (parte da música)]
export const ONDAS = [
  null, // camada 0 é a própria gota
  [118, 40, 1.12, 0.0, 0.00, 0.06],
  [164, 29, 1.38, 1.9, 0.06, 0.28],
  [ 92, 52, 1.00, 3.7, 0.26, 0.52],
  [138, 21, 1.26, 5.1, 0.48, 0.78],
];

const f = (n) => n.toFixed(1);
const liso = (a, b, x) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
export const raio = (h) => h * GOTA.cabeca;

// Onde fica o centro da cabeça, e o caminho inverso (posição do dedo -> tempo)
export function cabecaX(w, h, p) {
  const r = raio(h);
  return r + Math.min(1, Math.max(0, p)) * (w - 2 * r);
}
export function tempoEm(x, w, h) {
  const r = raio(h);
  return Math.min(1, Math.max(0, (x - r) / (w - 2 * r)));
}

export const anel = (h) => Math.max(1.4, h * GOTA.contorno);

// Player minimizado: só as ondas sobre um fio, sem gota, para não parecer um controle.
// O fio fica mais baixo e as ondas usam a altura toda.
export const FIO = { altura: 0.76, grossura: 3 };
export function fioPath(w, h, p) {
  const c = Math.min(1, Math.max(0, p)) * w, r = Math.min(FIO.grossura / 2, c / 2), y = h * FIO.altura;
  return `M ${f(r)} ${f(y - r)} L ${f(c - r)} ${f(y - r)} A ${f(r)} ${f(r)} 0 0 1 ${f(c - r)} ${f(y + r)} L ${f(r)} ${f(y + r)} A ${f(r)} ${f(r)} 0 0 1 ${f(r)} ${f(y - r)} Z`;
}

// camada -1 = contorno (a mesma gota, um pouco maior, atrás); 0 = a gota; 1 a 4 = ondas.
// seg = segundos tocando; amp = 1 tocando, 0 pausada; fio = true no player minimizado
export function gotaPath(w, h, p, seg, amp, camada, pega = 0, fio = false) {
  const cy = fio ? h * FIO.altura : h / 2, r0 = raio(h), c = fio ? Math.max(0.01, Math.min(1, Math.max(0, p)) * w) : cabecaX(w, h, p);
  const N = 64, cima = [], baixo = [];
  let n = c, L = 0, alt = 0, k = 0, fase = 0;
  if (camada <= 0) { L = Math.min(r0 * GOTA.pescoco, c); n = c - L; }
  else {
    const [comp, vel, forca, f0, de, ate] = ONDAS[camada];
    const larga = Math.min(1.5, Math.max(0.8, w / 320)); // barras largas têm ondas mais longas
    k = (2 * Math.PI) / (comp * larga);
    fase = k * vel * larga * seg - f0;
    // A camada surge aos poucos, cresce ao longo da música e respira devagar
    alt = Math.min(cy - 1, (cy - 1.5) * amp * forca * liso(de, ate, p) * (0.72 + 0.28 * p) * (0.8 + 0.2 * Math.sin(seg * 0.9 + f0 * 2)));
  }
  for (let i = 0; i <= N; i++) {
    const x = (n * i) / N;
    let sobe = 0, desce = 0, grossa = (0.5 + (r0 * 0.3 - 0.5) * (x / c)) * (camada < 0 ? 0.6 : 1);
    if (camada > 0) {
      const cresce = 0.5 + 0.5 * (x / c); // menor ao nascer, cheia ao chegar perto da gota
      const borda = liso(0, Math.min(70, c * 0.35), x) * liso(0, fio ? Math.min(60, c * 0.35) : r0 * 4, n - x);
      const colina = (0.5 + 0.5 * Math.sin(k * x - fase)) ** 2; // macia: nunca faz bico
      const eco = (0.5 + 0.5 * Math.sin(k * x - fase - 2.1)) ** 2; // reflexo mais baixo, atrasado
      sobe = colina * alt * cresce * borda;
      desce = fio ? 0 : eco * alt * 0.42 * cresce * borda;
      grossa = 0.4;
    }
    cima.push([x, cy - grossa - sobe]); baixo.push([x, cy + grossa + desce]);
  }
  let d = `M ${f(cima[0][0])} ${f(cima[0][1])}`;
  const quad = (a, b) => { d += ` Q ${f(a[0])} ${f(a[1])} ${f((a[0] + b[0]) / 2)} ${f((a[1] + b[1]) / 2)}`; };
  for (let i = 0; i < N; i++) quad(cima[i], cima[i + 1]);
  d += ` L ${f(cima[N][0])} ${f(cima[N][1])}`;
  if (camada <= 0) {
    // Pescoço -> volta da cabeça -> pescoço, sempre pela tangente (sem quinas)
    const r = r0 * (1 + 0.16 * pega) + (camada < 0 ? anel(h) : 0);
    const abre = 0.86 * Math.acos(Math.min(1, r / Math.max(L, 0.01)));
    const a0 = Math.PI + abre, a1 = 3 * Math.PI - abre, kk = L * 0.42;
    const pt = (a) => [c + r * Math.cos(a), cy + r * Math.sin(a)], tg = (a) => [-Math.sin(a), Math.cos(a)];
    const cub = (p1, p2, p3) => { d += ` C ${f(p1[0])} ${f(p1[1])} ${f(p2[0])} ${f(p2[1])} ${f(p3[0])} ${f(p3[1])}`; };
    const A = pt(a0), ta = tg(a0), B = pt(a1), tb = tg(a1);
    cub([n + L * 0.3, cima[N][1]], [A[0] - ta[0] * kk, A[1] - ta[1] * kk], A);
    const da = (a1 - a0) / 4, q = (4 / 3) * Math.tan(da / 4) * r;
    for (let i = 0; i < 4; i++) {
      const u = a0 + da * i, v = u + da, P = pt(u), Q = pt(v), tu = tg(u), tv = tg(v);
      cub([P[0] + tu[0] * q, P[1] + tu[1] * q], [Q[0] - tv[0] * q, Q[1] - tv[1] * q], Q);
    }
    cub([B[0] + tb[0] * kk, B[1] + tb[1] * kk], [n + L * 0.3, baixo[N][1]], baixo[N]);
  }
  for (let i = N; i > 0; i--) quad(baixo[i], baixo[i - 1]);
  return d + ' Z';
}
