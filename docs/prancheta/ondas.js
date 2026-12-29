// O fundo vivo: as mesmas ondas da barra de tempo, enormes e desfocadas, atrás da capa.
// É pintado em uma imagem minúscula e ampliado: a ampliação já desfoca, quase sem custo.
// Mesma conta de para-o-app/fundo.rs.
export const LARG = 48, ALT = 72;
const P2 = Math.PI * 2;
// Velocidade negativa: a onda anda da esquerda para a direita, como na barra de tempo
// [altura, amplitude, voltas, velocidade, fase, cor (0 = c1, 1 = c2), força, cauda]
const ESCURO = [[.20, .070, .80, -.030, 0.0, 1, .60, .30], [.34, .090, .62, -.022, 1.7, 0, .68, .26], [.50, .075, .95, -.036, 3.1, 1, .50, .20], [.63, .060, .70, -.026, 4.6, 0, .46, .22]];
const CLARO = [[.16, .060, .70, -.024, 0.6, 0, .62, .34], [.33, .085, .55, -.018, 2.3, 1, .52, .30], [.50, .070, .85, -.028, 3.9, 0, .44, .24], [.66, .055, .62, -.022, 5.2, 1, .34, .20]];
const mistura = (a, b, k) => a + (b - a) * k;
const liso = (a, b, x) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };

// px: bytes RGBA; t: segundos de música tocada; c1 e c2: [r, g, b] da capa
export function pintaFundo(px, w, h, t, c1, c2, escuro) {
  const fundo = escuro ? [26, 28, 33] : [241, 242, 245];
  const topo = c1.map((v, i) => mistura(fundo[i], v, escuro ? .20 : .24));
  // No escuro a onda é luz sobre o escuro; no claro é tinta diluída em branco
  const cores = [c1, c2].map((c) => c.map((v) => mistura(v, escuro ? 20 : 255, escuro ? .30 : .34)));
  const ondas = escuro ? ESCURO : CLARO;
  for (let x = 0; x < w; x++) {
    const u = x / (w - 1);
    const ys = ondas.map(([y, a, f, s, p]) => y + a * (Math.sin(P2 * (f * u + s * t) + p) * .62 + Math.sin(P2 * (f * 1.9 * u + s * 1.7 * t) + p * 1.7) * .38));
    for (let y = 0; y < h; y++) {
      const v = y / (h - 1), i = (y * w + x) * 4;
      let r = mistura(topo[0], fundo[0], v), g = mistura(topo[1], fundo[1], v), b = mistura(topo[2], fundo[2], v);
      for (let k = 0; k < 4; k++) {
        const [, , , , , cor, forca, cauda] = ondas[k];
        // No escuro a cauda escorre para baixo da crista; no claro ela sobe, como névoa
        const d = escuro ? v - ys[k] : ys[k] - v;
        const m = forca * (d < 0 ? Math.exp(-((d / .035) ** 2)) : Math.exp(-d / cauda * 1.9));
        const c = cores[cor];
        r = mistura(r, c[0], m * .62); g = mistura(g, c[1], m * .62); b = mistura(b, c[2], m * .62);
        const brilho = Math.exp(-((d / .022) ** 2)) * (escuro ? .10 : .42); // fio de luz na crista
        r = mistura(r, 255, brilho); g = mistura(g, 255, brilho); b = mistura(b, 255, brilho);
      }
      // A parte de baixo se acalma para os textos e botões ficarem legíveis
      const calma = liso(.42, .74, v) * (escuro ? .86 : .72);
      px[i] = mistura(r, fundo[0], calma); px[i + 1] = mistura(g, fundo[1], calma); px[i + 2] = mistura(b, fundo[2], calma); px[i + 3] = 255;
    }
  }
}
