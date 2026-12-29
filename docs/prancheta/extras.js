// Telas novas: abrir álbum, pasta ou playlist; editar playlist; atalhos do teclado; widget; barra de tarefas.
import { ALBUNS, ARTISTAS, MUSICAS, PASTAS, IC } from './dados.js';
import { b, img, linha, tempo, atual, vazio, capasDe, barrinhas, simples, esc, gota, tocar } from './telas.js';
import { gotaPath, FIO, fioPath } from './gota.js';

// ---------- Abrir um item: capa inteira, que se desfaz na página, e abaixo detalhes, botões e faixas ----------
export function itensDe(S, [t, i] = S.aberto || []) {
  if (t === 'pl') return S.pls[i].ids.map((x) => MUSICAS[x]);
  if (t === 'pa') return MUSICAS.filter((m) => m.album === PASTAS[i].album);
  if (t === 'ar') return MUSICAS.filter((m) => m.album.artista === ARTISTAS[i]);
  return MUSICAS.filter((m) => m.album.id === +i);
}
export const capasPl = (p) => p.capa != null ? [ALBUNS[p.capa]] : p.ids.length ? capasDe(p.ids) : [ALBUNS[0]];
const duracao = (ms) => { const n = Math.round(ms.reduce((s, m) => s + m.seg, 0) / 60); return n >= 60 ? `${Math.floor(n / 60)} h ${n % 60} min` : `${n} min`; };
const quantas = (n) => `${n} ${n === 1 ? 'música' : 'músicas'}`;
const fotoCheia = (fotos) => `<div class="capa-cheia"><div class="borrao" aria-hidden="true">${img(fotos[0])}</div><div class="foto-cheia">${fotos.length > 1 ? `<span class="mosaico">${fotos.slice(0, 4).map((x) => img(x)).join('')}</span>` : img(fotos[0])}</div></div>`;
export function cabecalho(S) {
  const [t, i] = S.aberto, ms = itensDe(S), pl = t === 'pl' ? S.pls[i] : null, pa = t === 'pa' ? PASTAS[i] : null, al = t === 'al' ? ALBUNS[i] : null, ar = t === 'ar' ? ARTISTAS[i] : null;
  const nome = pl ? pl.nome : pa ? pa.nome : ar || al.nome;
  const sub = pl ? `${quantas(ms.length)}, ${duracao(ms)}` : pa ? `${pa.caminho}<br>${quantas(ms.length)}, ${duracao(ms)}` : ar ? `${quantas(ms.length)}, ${duracao(ms)}` : `${al.artista} · ${al.ano}<br>${quantas(ms.length)}, ${duracao(ms)}`;
  return `<div class="volta">${b('arrowLeft', 'Voltar', 'volta')}</div>${fotoCheia(pl ? capasPl(pl) : ar ? capasDe(ms.map((m) => m.id)) : [(pa ? pa.album : al)])}
    <header class="ficha-det"><small>${pl ? 'Playlist' : pa ? 'Pasta' : ar ? 'Artista' : 'Álbum'}</small><h1>${esc(nome)}</h1><p>${sub}</p>
    <div class="acoes">${b('shuffle', 'Tocar em ordem aleatória', 'todas:mix', { extra: ms.length ? '' : 'disabled' })}<button class="pilula" data-a="todas" ${ms.length ? '' : 'disabled'}>${IC.play}Tocar</button>${pl ? b('lapis', 'Editar playlist', `edita:${i}`) : b('plus', 'Guardar em uma nova playlist', 'guardatudo')}</div></header>`;
}
export const detalhe = (S) => `${cabecalho(S)}<div class="faixas-det">${itensDe(S).map((m, n) => linha(S, m, n)).join('') || `${vazio('queue', 'Playlist vazia', 'Escolha as músicas que vão entrar nela.')}<div class="acoes centro-a"><button class="pilula" data-a="edita:${S.aberto[1]}:mais">${IC.plus}Adicionar músicas</button></div>`}</div>`;

// ---------- Editar playlist ----------
export function editor(S) {
  const e = S.edita;
  if (e.mais) {
    const q = simples(e.busca || ''), ms = MUSICAS.filter((m) => simples(`${m.titulo} ${m.album.artista} ${m.album.nome}`).includes(q));
    return `<header class="barra-ed"><button class="pilula leve" data-a="edmais">Voltar</button><b>Adicionar músicas</b><span>${e.ids.length} na playlist</span></header>
      <label class="campo filtro-ed">${IC.search}<input data-edbusca data-foco="edbusca" placeholder="Filtrar" value="${esc(e.busca || '')}" aria-label="Filtrar músicas" autocomplete="off"></label>
      ${ms.map((m) => { const on = e.ids.includes(m.id); return `<div class="linha"><button class="corpo" data-a="edpoe:${m.id}" aria-pressed="${on}">${img(m.album)}<span class="txt"><b>${m.titulo}</b><small>${m.album.artista}</small></span><span class="marca-ed ${on ? 'on' : ''}">${on ? IC.check : IC.plus}</span></button></div>`; }).join('') || vazio('search', 'Nada encontrado', 'Tente outra parte do nome.')}`;
  }
  const capas = capasDe(e.ids);
  return `<header class="barra-ed"><button class="pilula leve" data-a="edcancela">Cancelar</button><b>${e.nova ? 'Nova playlist' : 'Editar playlist'}</b><button class="pilula" data-a="edsalva">Salvar</button></header>
    <label class="nome-ed"><small>Nome</small><input data-ednome data-foco="ednome" value="${esc(e.nome)}" maxlength="60" autocomplete="off"></label>
    <h2>Capa</h2><div class="capas-ed" role="radiogroup" aria-label="Capa da playlist" data-rol="capas-ed"><button role="radio" aria-checked="${e.capa == null}" class="${e.capa == null ? 'on' : ''}" data-a="edcapa:auto"><span class="foto">${capas.length > 1 ? `<span class="mosaico">${capas.slice(0, 4).map((x) => img(x)).join('')}</span>` : img(capas[0] || ALBUNS[0])}</span>Automática</button>
      ${capas.map((a) => `<button role="radio" aria-checked="${e.capa === a.id}" class="${e.capa === a.id ? 'on' : ''}" data-a="edcapa:${a.id}" aria-label="Capa de ${a.nome}"><span class="foto">${img(a)}</span></button>`).join('')}<button data-a="exemplo:foto"><span class="foto vazia">${IC.plus}</span>Foto</button></div>
    <h2>Músicas</h2><button class="linha add-ed" data-a="edmais"><span class="bolha">${IC.plus}</span><span class="txt"><b>Adicionar músicas</b></span></button>
    <div class="lista-ed">${e.ids.map((id, i) => { const m = MUSICAS[id]; return `<div class="linha ${S._pega === i ? 'na-mao' : ''}" data-i="${i}">${b('x', `Tirar ${m.titulo}`, `edtira:${i}`)}<span class="corpo">${img(m.album)}<span class="txt"><b>${m.titulo}</b><small>${m.album.artista}</small></span></span><button class="bt alca" data-alca="${i}" data-foco="alca${id}" aria-label="Mover ${m.titulo}. Use as setas para cima e para baixo" title="Arraste para mudar a ordem">${IC.alca}</button></div>`; }).join('')}</div>
    ${e.nova ? '' : `<button class="linha apagar" data-a="edapaga"><span class="bolha">${IC.lixo}</span><span class="txt"><b>Apagar playlist</b><small>As músicas continuam na biblioteca</small></span></button>`}`;
}

// ---------- Atalhos do teclado ----------
export const ATALHOS = [
  ['Tocar', [['tocar', 'Tocar ou pausar', 'Espaço'], ['prox', 'Próxima música', 'Ctrl+→'], ['ant', 'Música anterior', 'Ctrl+←'], ['mais5', 'Avançar 5 segundos', '→'], ['menos5', 'Voltar 5 segundos', '←'], ['mais30', 'Avançar 30 segundos', 'Shift+→'], ['menos30', 'Voltar 30 segundos', 'Shift+←'], ['inicio', 'Recomeçar a música', 'Home'], ['mistura', 'Aleatório', 'S'], ['repete', 'Repetir', 'R'], ['fav', 'Favoritar', 'F']]],
  ['Som', [['volmais', 'Aumentar o volume', 'Ctrl+↑'], ['volmenos', 'Diminuir o volume', 'Ctrl+↓'], ['mudo', 'Silenciar', 'M'], ['velmais', 'Mais rápido', 'Ctrl+.'], ['velmenos', 'Mais devagar', 'Ctrl+,']]],
  ['Telas', [['tocando', 'Tocando agora', 'Ctrl+T'], ['busca', 'Buscar', 'Ctrl+F'], ['letra', 'Letra', 'L'], ['fila', 'Fila', 'Q'], ['eq', 'Equalizador', 'E'], ['novapl', 'Nova playlist', 'Ctrl+N'], ['mini', 'Modo mini', 'Ctrl+M'], ['ajuda', 'Ver os atalhos', 'F1'], ['fechar', 'Fechar ou voltar', 'Esc']]],
];
export const padraoTeclas = () => Object.fromEntries(ATALHOS.flatMap(([, l]) => l.map(([id, , t]) => [id, t])));
const capinhas = (t) => t ? t.split('+').map((x) => `<kbd>${x}</kbd>`).join('') : '<em>sem atalho</em>';
export const atalhos = (S) => `<header class="barra-ed"><button class="pilula leve" data-a="atalhos">Voltar</button><b>Atalhos do teclado</b><button class="pilula leve" data-a="tecpadrao">Restaurar</button></header>
  <p class="nota larga">As teclas de mídia do teclado (tocar, próxima, anterior, parar e volume) já funcionam, mesmo com o Prelude minimizado. Os atalhos abaixo valem com a janela do Prelude na frente. Para trocar, clique em um e aperte a nova combinação.</p>
  ${ATALHOS.map(([g, l]) => `<h2>${g}</h2><section class="grupo teclas">${l.map(([id, n]) => `<button class="tecla-l ${S.grava === id ? 'grava' : ''}" data-a="grava:${id}"><span>${n}</span><span class="kbds">${S.grava === id ? 'Aperte as teclas' : capinhas(S.teclas[id])}</span></button>`).join('')}</section>`).join('')}
  <h2>Em qualquer programa</h2><section class="grupo"><div class="ajuste"><span class="bolha">${IC.zap}</span><div><b>Atalhos globais</b><small>Ctrl+Alt com espaço ou setas controla a música com outra janela na frente. Vem desligado.</small></div>${interruptor(S.globais, 'globais', 'Atalhos globais')}</div></section>`;
export const interruptor = (on, a, nome) => `<button class="chave ${on ? 'on' : ''}" role="switch" aria-checked="${!!on}" aria-label="${nome}" data-a="${a}"><i></i></button>`;

// ---------- Barra de tarefas com o Windhawk ----------
export const barraTarefas = (S) => `<div class="barra-tarefas" aria-label="Exemplo da barra de tarefas"><button class="bt-pre" data-a="minimo" title="Abrir o Prelude">${img(atual(S).album)}<span class="txt"><b>${atual(S).titulo}</b><small>${atual(S).album.artista}</small></span></button>${b('prev', 'Anterior', 'ant', { cls: 'forte' })}${b(S.tocando ? 'pause' : 'play', S.tocando ? 'Pausar' : 'Tocar', 'tocar', { cls: 'forte' })}${b('next', 'Próxima', 'prox', { cls: 'forte' })}<div class="gota fina so-ver" role="progressbar" aria-label="Andamento"><svg aria-hidden="true"><line/><path class="o4"/><path class="o3"/><path class="o2"/><path class="o1"/><path class="g"/></svg><span></span></div><span class="meio-bt"><i></i><i></i><i></i><i></i></span><span class="hora">10:10<br>29/12/2026</span></div>`;

// ---------- Widget do Android: um só, que muda conforme o tamanho ----------
// Desenho parado, como no aparelho: a onda é uma imagem refeita quando a música muda, pausa ou avança um minuto
function ondaW(S, w, h) {
  const p = Math.floor(S.p * 24) / 24 + 0.02, seg = 8 + S.pos * 3 + p * 40;
  return `<svg class="onda-w" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none" aria-hidden="true"><line x1="${p * w + 6}" x2="${w - 2}" y1="${h * FIO.altura}" y2="${h * FIO.altura}"/>${[4, 3, 2, 1].map((i) => `<path class="o${i}" d="${gotaPath(w, h, p, seg, S.tocando ? 1 : 0.12, i, 0, true)}"/>`).join('')}<path class="g" d="${fioPath(w, h, p)}"/></svg>`;
}
const playW = (S) => `<button class="bt play" data-a="tocar" aria-label="${S.tocando ? 'Pausar' : 'Tocar'}">${S.tocando ? IC.pause : IC.play}</button>`;
const ctlW = (S, tudo) => `<div class="ctl-w">${tudo ? b('shuffle', 'Aleatório', 'mistura', { on: S.mistura }) : ''}${b('prev', 'Anterior', 'ant', { cls: 'forte' })}${playW(S)}${b('next', 'Próxima', 'prox', { cls: 'forte' })}${tudo ? b(S.fav.has(atual(S).id) ? 'heartFill' : 'heart', 'Favoritar', `fav:${atual(S).id}`, { on: S.fav.has(atual(S).id) }) : ''}</div>`;
const nomeW = (S) => `<span class="txt"><b>${atual(S).titulo}</b><small>${atual(S).album.artista}</small></span>`;
export function widgets(S) {
  const topo = `<div class="topo-w">${img(atual(S).album)}<div>${nomeW(S)}${ondaW(S, 210, 30)}${ctlW(S, true)}</div></div>`;
  const prox = S.fila.map((id, i) => [id, i]).slice(S.pos + 1, S.pos + 7);
  return `<div class="tela casa"><div class="papel" aria-hidden="true"></div><div class="status"><span>10:10</span><i></i></div>
    <p class="rot-w">4 x 1</p><section class="widget w41">${img(atual(S).album)}<div class="meio-w">${nomeW(S)}${ondaW(S, 130, 18)}</div>${ctlW(S)}</section>
    <p class="rot-w">4 x 2</p><section class="widget w42">${topo}</section>
    <p class="rot-w">4 x 4</p><section class="widget w44">${topo}<div class="fila-w" data-rol="fila-w">${prox.map(([id, i]) => `<button data-a="pula:${i}">${img(MUSICAS[id].album)}<span class="txt"><b>${MUSICAS[id].titulo}</b><small>${MUSICAS[id].album.artista}</small></span><span class="dur">${tempo(MUSICAS[id].seg)}</span></button>`).join('') || '<p class="nota">A fila termina nesta música.</p>'}</div></section></div>`;
}
