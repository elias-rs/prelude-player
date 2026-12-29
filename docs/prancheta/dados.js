// Músicas de exemplo (inventadas) e ícones.
import { ICONS } from './icones.js';
import { desenhaCapa } from './capas.js';

const A = [
  ['Analog Horizons', 'Nocturne Atlas', 2021, 'solstice', '#FF7A59', '#FFB36B', ['Solstice Drift 3:48', 'Linha do Horizonte 4:20', 'Faróis 3:12', 'Maré de Vidro 5:01']],
  ['Refraction EP', 'Kira Vance', 2023, 'glass', '#4CC9F0', '#5B7CFA', ['Glass Corridor 4:12', 'Prisma 3:33', 'Luz Fria 4:44']],
  ['Maré Alta', 'Trio Botânica', 2019, 'velvet', '#34D399', '#0EA472', ['Velvet Meridian 5:06', 'Folha d’Água 3:58', 'Raiz 4:15', 'Sereno 3:27']],
  ['Cassette 09', 'Mono/Chroma', 2022, 'ultraviolet', '#A78BFA', '#EC4899', ['Ultraviolet Tape 3:29', 'Rebobina 2:51', 'Neon Baixo 4:08']],
  ['Rua das Palmeiras', 'Davi Mendonça', 2024, 'amber', '#FBBF24', '#F97316', ['Amber Static 2:57', 'Esquina 3:41', 'Café Passado 3:05', 'Domingo 4:32']],
  ['Orbital Transit', 'Sora & Kenji', 2025, 'orbital', '#F472B6', '#8B5CF6', ['Midnight Telemetry 4:41', 'Órbita Baixa 5:20', 'Sinal 3:16']],
];
export const ALBUNS = A.map(([nome, artista, ano, capa, c1, c2], i) => ({
  id: i, nome, artista, ano, c1, c2, capa: 'data:image/svg+xml,' + encodeURIComponent(desenhaCapa(capa).trim()),
}));
export const MUSICAS = A.flatMap((a, i) => a[6].map((m, n) => {
  const [, titulo, min, seg] = m.match(/(.*) (\d+):(\d+)/);
  return { titulo, seg: min * 60 + +seg, n: n + 1, album: ALBUNS[i] };
})).map((m, id) => ({ ...m, id }));
export const PASTAS = ALBUNS.map((a) => ({ nome: a.nome, caminho: `Músicas › ${a.artista} › ${a.nome}`, album: a }));
export const VERSOS = [
  'A noite passa devagar', 'e a cidade respira comigo', 'Teu reflexo no vidro', 'um corredor de luz',
  'Maré alta em meu peito', 'vou me deixar levar', 'Fita violeta girando', 'rebobina o que ficou',
  'No rádio, a tua voz', 'ainda mora aqui', 'E quando o sol voltar', 'eu canto outra vez',
];
const t = (d, w = 1.9) => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round">${d}</svg>`;
export const ARTISTAS = [...new Set(ALBUNS.map((a) => a.artista))].sort((x, y) => x.localeCompare(y, 'pt'));
export const IC = {
  ...ICONS,
  globo: t('<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.600 2.600 3.900 5.600 3.900 9s-1.300 6.400-3.900 9c-2.600-2.600-3.900-5.600-3.900-9S9.400 5.600 12 3z"/>', 1.85),
  mais: '<svg viewBox="0 0 24 24" fill="currentColor"><circle cx="12" cy="5" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="12" cy="19" r="1.8"/></svg>',
  ordem: t('<path d="M4 6h16M4 12h11M4 18h6"/>'),
  lista: t('<path d="M8 6h12M8 12h12M8 18h12M4 6h.01M4 12h.01M4 18h.01"/>'),
  relogio: t('<circle cx="12" cy="13" r="8"/><path d="M12 9v4l2.5 2M9 2h6"/>'),
  ampliar: t('<path d="M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7"/>'),
  reduzir: t('<path d="M20 10h-6V4M14 10l7-7M4 14h6v6M10 14l-7 7"/>'),
  mudo: t('<path d="M11 5 6 9H2v6h4l5 4V5Z"/><path d="m16 9 6 6M22 9l-6 6"/>'),
  lapis: t('<path d="M4 20h4L19 9a2.8 2.8 0 0 0-4-4L4 16v4Z"/><path d="m13.5 6.500 4 4"/>'),
  alca: t('<path d="M5 9h14M5 15h14"/>'),
  lixo: t('<path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"/>'),
  teclado: t('<rect x="2.500" y="6" width="19" height="12" rx="2.500"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M8 14h8"/>', 1.8),
  desfazer: t('<path d="M9 14 4 9l5-5"/><path d="M4 9h10a6 6 0 0 1 0 12h-3"/>'),
};
