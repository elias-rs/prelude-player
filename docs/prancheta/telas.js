import { detalhe, cabecalho, itensDe, editor, atalhos, capasPl, barraTarefas, interruptor } from './extras.js';
import { ICONE_P, ICONE_G } from './marca.js';
// Desenho das telas. Cada função recebe o estado S e devolve HTML.
import { ALBUNS, ARTISTAS, MUSICAS, PASTAS, VERSOS, IC } from './dados.js';

export const tempo = (s) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
export const FAIXAS = ['31', '62', '125', '250', '500', '1k', '2k', '4k', '8k', '16k'];
export const PRONTOS = { Plano: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], Grave: [7, 6, 5, 3, 1, 0, 0, 0, 0, 0], Voz: [-3, -2, 0, 2, 4, 4, 3, 1, 0, -1], Rock: [5, 4, 2, 0, -1, 0, 2, 3, 4, 4], Acústico: [3, 3, 2, 1, 1, 1, 2, 2, 2, 1] };

export const esc = (s) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
export const b = (icone, nome, a, { on = false, cls = '', extra = '' } = {}) =>
  `<button class="bt ${on ? 'on' : ''} ${cls}" data-a="${a}" aria-label="${nome}" title="${nome}" ${extra}>${IC[icone]}</button>`;
export const img = (al, cls = '') => `<img class="${cls}" src="${al.capa}" alt="" draggable="false">`;
// Visuais: os clássicos só existem no Windows; no celular e no tablet viram Vidro
export const VISUAIS = [['vidro', 'Vidro', 'Peças foscas e calmas'], ['original', 'Original', 'Plano, encaixado nas bordas'], ['liquido', 'Líquido', 'Vidro transparente sobre ondas vivas'], ['expressivo', 'Expressivo', 'Blocos grandes, player à direita no PC']];
export const SO_PC = [['fluent', 'Fluent', 'Mica e acrílico do Windows 11'], ['classico', 'Clássico', 'Janela polida, lista em colunas; claro ou escuro pelo tema']];
export const vis = (S) => S.disp !== 'windows' && SO_PC.some(([k]) => k === S.visual) ? 'vidro' : S.visual;
export const atual = (S) => MUSICAS[S.fila[S.pos]];
export const barrinhas = '<span class="barrinhas" role="img" aria-label="Tocando agora"><i></i><i></i><i></i></span>';
export const vazio = (icone, titulo, texto) => `<div class="vazio">${IC[icone]}<h3>${titulo}</h3><p>${texto}</p></div>`;

// ---------- Player ----------
export const gota = (cls = '') => `
  <div class="gota ${cls}" data-arrasta="tempo" role="slider" tabindex="0" data-foco="gota${cls}" aria-label="Posição na música" aria-valuemin="0" aria-valuemax="100">
    <svg aria-hidden="true"><line/><path class="o4"/><path class="o3"/><path class="o2"/><path class="o1"/><circle class="luz"/><path class="aro"/><path class="g"/></svg><span class="balao" aria-hidden="true"></span></div>`;
// No player minimizado, só as ondas: sem gota, porque ali a barra não é um controle
const andamento = '<div class="gota fina so-ver" role="progressbar" aria-label="Andamento da música" aria-valuemin="0" aria-valuemax="100"><svg aria-hidden="true"><line/><path class="o4"/><path class="o3"/><path class="o2"/><path class="o1"/><path class="g"/></svg><span></span></div>';
const volume = (S) => `<div class="vol" data-arrasta="volume" role="slider" tabindex="0" data-foco="vol" aria-label="Volume" aria-valuemin="0" aria-valuemax="100"><svg aria-hidden="true"><line/><path class="g"/></svg></div>`;
export const tocar = (S) => `<button class="bt play" data-a="tocar" aria-label="${S.tocando ? 'Pausar' : 'Tocar'}" title="${S.tocando ? 'Pausar' : 'Tocar'} (Espaço)">${S.tocando ? IC.pause : IC.play}</button>`;
const rep = (S) => b(['repeatOff', 'repeat', 'repeatOne'][S.repete], ['Repetição desligada', 'Repetindo todas', 'Repetindo esta música'][S.repete], 'repete', { on: S.repete > 0 });
const controles = (S) => `<div class="controles">
  ${b('shuffle', S.mistura ? 'Aleatório ligado' : 'Aleatório desligado', 'mistura', { on: S.mistura })}
  ${b('prev', 'Anterior', 'ant', { cls: 'forte' })}${tocar(S)}${b('next', 'Próxima', 'prox', { cls: 'forte' })}${rep(S)}</div>`;
const coracao = (S, m) => b(S.fav.has(m.id) ? 'heartFill' : 'heart', S.fav.has(m.id) ? 'Tirar das favoritas' : 'Favoritar', `fav:${m.id}`, { on: S.fav.has(m.id), cls: S._pulsa === m.id ? 'pulsa' : '' });
const face = (S, f, icone, nome) => b(icone, S.face === f ? `Voltar para a capa` : nome, `face:${f}`, { on: S.face === f, extra: `aria-pressed="${S.face === f}"` });

export const versos = (S) => {
  const i = Math.min(VERSOS.length - 1, Math.floor(S.p * VERSOS.length));
  return `<p class="longe" aria-hidden="true">${VERSOS[i - 1] || '&nbsp;'}</p><p class="agora">${VERSOS[i]}</p><p class="longe" aria-hidden="true">${VERSOS[i + 1] || '&nbsp;'}</p>`;
};
const filaLista = (S) => `<div class="fila-caixa"><header><h3>Fila</h3><span>${S.pos + 1} de ${S.fila.length}</span></header><div class="fila" data-rol="fila">${S.fila.map((id, i) => {
  const m = MUSICAS[id];
  return `<div class="linha ${i === S.pos ? 'atual' : ''}"><button class="corpo" data-a="pula:${i}">${img(m.album)}<span class="txt"><b>${m.titulo}</b><small>${m.album.artista}</small></span></button>
    ${i === S.pos ? (S.tocando ? barrinhas : '<span></span>') : `<span class="dur">${tempo(m.seg)}</span>`}${i === S.pos ? '<span class="bt oco"></span>' : b('x', 'Tirar da fila', `tira:${i}`)}</div>`;
}).join('')}</div></div>`;
const equalizador = (S) => `<div class="eq"><header><h3>Equalizador</h3></header>
  <div class="prontos">${Object.keys(PRONTOS).map((n) => `<button class="ficha ${S.eqNome === n ? 'on' : ''}" data-a="eq:${n}">${n}</button>`).join('')}</div>
  <div class="bandas">${S.eq.map((v, i) => `<div><div class="banda" data-arrasta="eq" data-i="${i}" style="--v:${(v + 12) / 24}" role="slider" tabindex="0" data-foco="eq${i}" aria-orientation="vertical" aria-label="${FAIXAS[i]} hertz" aria-valuemin="-12" aria-valuemax="12" aria-valuenow="${v}"><i></i></div><b>${v > 0 ? '+' : ''}${v}</b><small>${FAIXAS[i]}</small></div>`).join('')}</div></div>`;
// O palco: a capa dá lugar à fila, à letra ou ao equalizador. Nada abre por cima.
const conteudoFace = (S, f) => f === 'fila' ? filaLista(S) : f === 'letra' ? `<div class="versos" aria-live="off">${versos(S)}</div>` : f === 'eq' ? equalizador(S)
  : `<div class="capa">${img(atual(S).album)}</div>`;
const palco = (S, f = S.face) => `<div class="palco f-${f} ${S._vira ? 'vira' : ''}">${conteudoFace(S, f)}</div>`;
const meta = (S) => { const m = atual(S); return `<div class="meta"><b>${m.titulo}</b><span>${m.album.artista}</span></div>`; };
const tempos = (S) => `<div class="tempos"><span data-t>${tempo(S.p * atual(S).seg)}</span><span>${tempo(atual(S).seg)}</span></div>`;
// + e coração ficam ao lado do título, logo acima da barra de tempo
const mais = (S) => b('plus', 'Adicionar a uma playlist', `menu:${atual(S).id}:pl`);
const metaLinha = (S, m = meta(S)) => `<div class="meta-linha">${mais(S)}${m}${coracao(S, atual(S))}</div>`;
const barraTempo = (S) => `<div class="barra-tempo">${gota()}${tempos(S)}</div>`;
const botLetra = (S) => face(S, 'letra', 'lyrics', 'Mostrar a letra');
const botFila = (S) => face(S, 'fila', 'queue', 'Mostrar a fila');
const botEq = (S) => face(S, 'eq', 'eq', 'Equalizador');
// O mesmo conjunto, na mesma ordem, em todo aparelho e em todo visual
const deck = (S) => `${metaLinha(S)}${barraTempo(S)}${controles(S)}<div class="ferramentas">${botLetra(S)}${botFila(S)}</div>`;
// Recolher de um lado, equalizador do outro
const topoPlayer = (S) => `<header class="topo-player">${b('chevronDown', 'Recolher', 'fecha')}<div><small>Tocando de</small><b>${atual(S).album.nome}</b></div>${botEq(S)}</header>`;
const ambiente = (S, forte) => forte || vis(S) === 'liquido' ? `<div class="ambiente forte ${!forte || S.face !== 'capa' ? 'calmo' : ''}" aria-hidden="true"><canvas class="ondas"></canvas></div>`
  : `<div class="ambiente" aria-hidden="true">${S._antes ? img(S._antes) : ''}${img(atual(S).album, S._antes ? 'entra' : '')}</div>`;

// ---------- Conteúdo (igual em todas as versões; as colunas aparecem conforme a largura) ----------
const letraDe = (t) => { const l = t[0].normalize('NFD')[0].toUpperCase(); return l >= 'A' && l <= 'Z' ? l : '#'; };
const chaveDe = (S, m) => S.aberto ? m.titulo : S.ordem === 'artista' ? m.album.artista : S.ordem === 'album' ? m.album.nome : m.titulo;
export const linha = (S, m, i) => {
  const on = m.id === atual(S).id;
  return `<div class="linha ${on ? 'atual' : ''}" data-letra="${letraDe(chaveDe(S, m))}"><button class="corpo" data-a="toca:${m.id}">
    ${i != null ? `<span class="num">${on && S.tocando ? barrinhas : i + 1}</span>` : img(m.album)}
    <span class="txt"><b>${m.titulo}</b><small>${m.album.artista}</small></span><span class="col">${m.album.nome}</span></button>
    ${i == null && on ? (S.tocando ? barrinhas : '') : ''}<span class="fav">${S.fav.has(m.id) ? IC.heartFill : ''}</span><span class="dur">${tempo(m.seg)}</span>${b('mais', `Opções de ${m.titulo}`, `menu:${m.id}`)}</div>`;
};
const cartao = (al, titulo, sub, a) => `<button class="cartao" data-letra="${letraDe(titulo)}" data-a="${a}"><span class="foto">${al.length > 1 ? `<span class="mosaico">${al.slice(0, 4).map((x) => img(x)).join('')}</span>` : img(al[0])}</span><b>${titulo}</b><small>${sub}</small></button>`;
const itemLargo = (al, titulo, sub, a) => `<div class="linha" data-letra="${letraDe(titulo)}"><button class="corpo" data-a="${a}">${img(al)}<span class="txt"><b>${titulo}</b><small>${sub}</small></span></button><span class="seta">${IC.chevronRight}</span></div>`;
const ABAS = [['musicas', 'Músicas'], ['albuns', 'Álbuns'], ['artistas', 'Artistas'], ['pastas', 'Pastas'], ['favoritas', 'Favoritas'], ['playlists', 'Playlists']];
const ORDENS = ['titulo', 'artista', 'album'];
const NOME_ORDEM = { titulo: 'Nome', artista: 'Artista', album: 'Álbum' };
export const ordenadas = (S, ms = MUSICAS) => [...ms].sort((x, y) => {
  const k = (m) => S.ordem === 'titulo' ? m.titulo : S.ordem === 'artista' ? m.album.artista + m.titulo : m.album.nome + m.n;
  return k(x).localeCompare(k(y), 'pt');
});
export const capasDe = (ids) => [...new Set(ids.map((i) => MUSICAS[i].album))];
const cartoesPl = (S) => S.pls.map((p, i) => cartao(capasPl(p), esc(p.nome), `${p.ids.length} músicas`, `abre:pl:${i}`)).join('');

function biblioteca(S) {
  const t = S.tab;
  let corpo;
  if (t === 'albuns') corpo = `<div class="grade">${[...ALBUNS].sort((x, y) => x.nome.localeCompare(y.nome, 'pt')).map((a) => cartao([a], a.nome, a.artista, `abre:al:${a.id}`)).join('')}</div>`;
  else if (t === 'playlists') corpo = `<div class="acoes"><button class="pilula leve" data-a="nova">${IC.plus}Nova playlist</button></div><div class="grade">${cartoesPl(S)}</div>`;
  else if (t === 'artistas') corpo = ARTISTAS.map((n, i) => { const al = ALBUNS.filter((a) => a.artista === n), ms = MUSICAS.filter((m) => m.album.artista === n); return itemLargo(al[0], n, `${al.length === 1 ? '1 álbum' : `${al.length} álbuns`}, ${ms.length} músicas`, `abre:ar:${i}`); }).join('');
  else if (t === 'pastas') corpo = PASTAS.map((p, i) => [p, i]).sort(([x], [y]) => x.nome.localeCompare(y.nome, 'pt')).map(([p, i]) => itemLargo(p.album, p.nome, p.caminho, `abre:pa:${i}`)).join('');
  else {
    const ms = ordenadas(S, t === 'favoritas' ? MUSICAS.filter((m) => S.fav.has(m.id)) : MUSICAS);
    corpo = ms.length ? `<div class="acoes"><button class="pilula" data-a="todas">${IC.play}Tocar</button><button class="pilula leve" data-a="todas:mix">${IC.shuffle}Aleatório</button>
      <button class="ordem" data-a="ordem" title="Mudar a ordem">${IC.ordem}${NOME_ORDEM[S.ordem]}</button></div>${ms.map((m) => linha(S, m)).join('')}`
      : vazio('heart', 'Nenhuma favorita ainda', 'Toque no coração de uma música para guardá-la aqui.');
  }
  return `<header class="titulo"><h1>Sua Biblioteca</h1></header>
    <div class="abas" role="tablist" data-rol="abas">${ABAS.map(([k, n]) => `<button role="tab" aria-selected="${t === k}" class="${t === k ? 'on' : ''}" data-a="tab:${k}">${n}</button>`).join('')}</div>${corpo}`;
}
const campo = (S) => `<label class="campo">${IC.search}<input data-foco="busca" data-busca placeholder="Músicas, artistas, álbuns" value="${esc(S.busca)}" aria-label="Buscar" autocomplete="off">${S.busca ? b('x', 'Limpar', 'limpa') : ''}</label>`;
export const simples = (s) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
export const achadas = (S) => { const q = simples(S.busca.trim()); return MUSICAS.filter((m) => simples(`${m.titulo} ${m.album.artista} ${m.album.nome}`).includes(q)); };
function buscar(S, comCampo) {
  const q = S.busca.trim();
  const al = q ? ALBUNS.filter((a) => simples(`${a.nome} ${a.artista}`).includes(simples(q))) : [];
  const ms = q ? achadas(S) : [];
  return `<header class="titulo"><h1>Buscar</h1></header>${comCampo ? campo(S) : ''}${q ? (ms.length || al.length ? `${al.length ? `<h2>Álbuns</h2><div class="grade">${al.map((a) => cartao([a], a.nome, a.artista, `abre:al:${a.id}`)).join('')}</div>` : ''}${ms.length ? `<h2>Músicas</h2>${ms.map((m) => linha(S, m)).join('')}` : ''}`
    : vazio('search', 'Nada encontrado', `Tente só uma parte do nome. Acentos não importam.`))
    : `<h2>Buscas recentes</h2>${S.recentes.map((r, i) => `<div class="linha"><button class="corpo" data-a="usa:${i}"><span class="bolha">${IC.history}</span><span class="txt"><b>${esc(r)}</b></span></button>${b('x', 'Remover busca', `esquece:${i}`)}</div>`).join('') || '<p class="nota">Nenhuma busca recente.</p>'}`}`;
}
const seg = (nome, ops, v, a) => `<div class="seg" role="radiogroup" aria-label="${nome}">${ops.map(([k, n]) => `<button role="radio" aria-checked="${v === k}" class="${v === k ? 'on' : ''}" data-a="${a}:${k}">${n}</button>`).join('')}</div>`;
const ajuste = (icone, nome, sub, fim = '') => `<div class="ajuste"><span class="bolha">${IC[icone]}</span><div><b>${nome}</b><small>${sub}</small></div>${fim}</div>`;
const ajustes = (S) => `<header class="titulo"><h1>Ajustes</h1></header>
  <h2>Reprodução</h2><section class="grupo">
    ${ajuste('relogio', 'Temporizador para dormir', S.dormir ? `Para em ${S.dormir} minutos, baixando o volume` : 'Desligado', seg('Temporizador', [[0, 'Não'], [15, '15'], [30, '30'], [60, '60']], S.dormir, 'dormir'))}
    ${ajuste('zap', 'Velocidade', 'Vale até você mudar de novo', seg('Velocidade', [[0.75, '0,75×'], [1, '1×'], [1.25, '1,25×'], [1.5, '1,5×'], ...(S.disp === 'windows' ? [[2, '2×']] : [])], S.vel, 'vel'))}
    ${ajuste('eq', 'Equalizador', S.eqNome, `<button class="pilula leve" data-a="abreeq">Abrir</button>`)}</section>
  <h2>Biblioteca</h2><section class="grupo">
    ${ajuste('folder', 'Pastas de música', `${PASTAS.length} pastas, ${MUSICAS.length} músicas`, '<button class="pilula leve" data-a="exemplo">Gerenciar</button>')}
    ${ajuste('globo', 'Recursos Online', 'Letras e capas que faltam no aparelho', '<button class="pilula leve" data-a="aba:online">Abrir</button>')}</section>
  <h2>Aparência</h2><section class="grupo">
    ${ajuste('palette', 'Tema', 'As cores acompanham a capa', seg('Tema', [['auto', 'Automático'], ['claro', 'Claro'], ['escuro', 'Escuro']], S.tema, 'tema'))}
    </section>
  <h2>Interface</h2><div class="visuais" role="radiogroup" aria-label="Interface">${[...VISUAIS, ...(S.disp === 'windows' ? SO_PC : [])].map(([k, n, d]) => `<button role="radio" aria-checked="${vis(S) === k}" class="amostra a-${k} ${vis(S) === k ? 'on' : ''}" data-a="visual:${k}"><span class="desenho" aria-hidden="true">${img(atual(S).album)}<i></i><i></i><u></u></span><b>${n}</b><small>${d}</small></button>`).join('')}</div>
  ${S.disp === 'windows' ? `<h2>Windows</h2><section class="grupo">${ajuste('teclado', 'Atalhos do teclado', 'Teclas de mídia, atalhos da janela e globais', '<button class="pilula leve" data-a="atalhos">Ver e mudar</button>')}${ajuste('audio', 'Abrir músicas com o Prelude', 'Escolha o Prelude para cada formato: os arquivos ganham o ícone dele no Explorador', '<button class="pilula leve" data-a="exemplo:formatos">Escolher</button>')}${ajuste('layers', 'Barra de tarefas com o Windhawk', S.windhawk ? 'Ligado: o Prelude aparece ao lado do relógio' : 'Capa, ondas e controles na barra de tarefas. Precisa do Windhawk instalado', S.windhawk ? `<button class="pilula leve" data-a="minimo">Ver</button>${interruptor(true, 'windhawk', 'Windhawk')}` : interruptor(false, 'windhawk', 'Windhawk'))}</section>` : ''}
  <div class="sobre"><img src="${ICONE_G}" alt=""><div><b>Prelude Player 1.1.2</b><small>Suas músicas, no seu aparelho</small></div></div>`;
// Recursos Online: nasce desligado. O que está no aparelho vem sempre primeiro.
const online = (S) => { const pc = S.disp === 'windows' ? 'computador' : 'aparelho'; return `<header class="titulo"><h1>Recursos Online</h1></header>
  <p class="nota larga">O que está no seu ${pc} vem sempre primeiro. O que chega da internet fica guardado no Prelude e funciona depois sem conexão. Seus arquivos de música não são alterados.</p>
  <h2>Letras</h2><section class="grupo">${ajuste('lyrics', 'Buscar a letra que falta', S.netLetra ? 'Ligado: procura quando a música toca e não tem letra' : `Desligado: só as letras do seu ${pc}`, interruptor(S.netLetra, 'netletra', 'Buscar a letra que falta'))}</section>
  <h2>Capas de álbuns</h2><section class="grupo">${ajuste('disc', S.semCapa ? `${S.semCapa} álbuns sem capa` : 'Nenhum álbum sem capa', 'Procura pelo nome do álbum e do artista gravados nas músicas', S.semCapa ? '<button class="pilula" data-a="baixacapas">Baixar capas</button>' : '')}
    ${ajuste('history', 'Baixar sozinho', 'Quando aparecer um álbum novo sem capa', interruptor(S.netCapa, 'netcapa', 'Baixar capas sozinho'))}</section>
  <h2>De onde vem</h2><section class="grupo">${ajuste('globo', 'LRCLIB', 'Letras, muitas delas no tempo da música. Acervo aberto, sem cadastro')}${ajuste('globo', 'MusicBrainz e Cover Art Archive', 'Dados e capas de álbuns, mantidos por voluntários e pelo Internet Archive')}${ajuste('info', `O que sai do ${pc}`, 'Só o nome da música, do artista e do álbum. Nada sobre você, e nada enquanto estiver tudo desligado')}</section>`; };
export const conteudo = (S, comCampo = true) => S.aba === 'buscar' && !S.edita ? buscar(S, comCampo) : S.edita ? editor(S) : S.aba === 'online' ? online(S) : S.aba === 'ajustes' ? (S.atalhos ? atalhos(S) : ajustes(S)) : S.aberto ? detalhe(S) : biblioteca(S);

// ---------- Peças flutuantes ----------
const NAV = [['biblioteca', 'library', 'Biblioteca'], ['buscar', 'search', 'Buscar'], ['online', 'globo', 'Recursos Online'], ['ajustes', 'settings', 'Ajustes']];
// Na barra do celular cabem três; os Recursos Online ficam dentro de Ajustes. O trilho do tablet mostra os quatro.
const nav = (S, todos) => NAV.filter(([k]) => todos || k !== 'online').map(([k, i, n]) => { const on = S.aba === k || (!todos && k === 'ajustes' && S.aba === 'online'); return `<button class="nav ${on ? 'on' : ''}" data-a="aba:${k}" ${on ? 'aria-current="page"' : ''}><span>${IC[i]}</span>${k === 'online' && !S.trilho ? 'Online' : n}</button>`; }).join('');
const mini = (S) => { const m = atual(S); return `<div class="mini vidro tinta" data-a="abreplayer"><button class="abre" data-a="abreplayer" aria-label="Abrir o player: ${m.titulo}">${img(m.album)}<span class="txt"><b>${m.titulo}</b><small>${m.album.artista}</small></span></button>
  ${b('plus', 'Adicionar a uma playlist', `menu:${m.id}:pl`)}${b('prev', 'Anterior', 'ant', { cls: 'forte' })}${tocar(S)}${b('next', 'Próxima', 'prox', { cls: 'forte' })}${andamento}</div>`; };
function menu(S) {
  if (!S.menu) return '';
  const m = MUSICAS[S.menu.id];
  const op = (i, n, a) => `<button data-a="${a}">${IC[i]}<span>${n}</span></button>`;
  return `<div class="fundo-menu" data-a="fechamenu"></div><div class="menu vidro ${S._menu ? 'surge' : ''}" role="dialog" aria-label="Opções de ${m.titulo}" style="--x:${S.menu.x}px;--y:${S.menu.y}px">
    <header>${img(m.album)}<span class="txt"><b>${m.titulo}</b><small>${S.menu.pl ? 'Adicionar à playlist' : m.album.artista}</small></span></header>
    ${S.menu.pl ? S.pls.map((p, i) => op(p.ids.includes(m.id) ? 'check' : 'queue', p.nome, `poe:${i}`)).join('') + op('plus', 'Nova playlist', 'nova')
    : op('arrowDownDouble', 'Tocar a seguir', `seguir:${m.id}`) + op('plus', 'Adicionar à playlist', `menu:${m.id}:pl`) + op(S.fav.has(m.id) ? 'heartFill' : 'heart', S.fav.has(m.id) ? 'Tirar das favoritas' : 'Favoritar', `fav:${m.id}`) + op('disc', 'Ir para o álbum', `abre:al:${m.album.id}`) + (S.aberto?.[0] === 'pl' ? op('x', 'Tirar desta playlist', `tirapl:${m.id}`) : '')}</div>`;
}
const aviso = (S) => S.aviso ? `<div class="aviso vidro" role="status">${S.aviso}${S.volta ? '<button data-a="desfaz">Desfazer</button>' : ''}</div>` : '';
const status = '<div class="status" aria-hidden="true"><span>10:10</span><i></i></div>';
// Lateral alfabética: tocar ou deslizar o dedo. A gota mostra só a letra.
const AZ = [...'#ABCDEFGHIJKLMNOPQRSTUVWXYZ'];
const letras = (S) => S.aba === 'biblioteca' && !S.aberto && !S.edita && S.tab !== 'playlists'
  ? `<nav class="az" data-az aria-label="Ir para a letra">${AZ.map((l) => `<button data-a="letra:${l}" data-l="${l}">${l}</button>`).join('')}<div class="bolha-az" aria-hidden="true"><b></b></div></nav>` : '';

// Busca no celular e no tablet: o campo fica embaixo e sobe junto com o teclado
const teclas = [[...'qwertyuiop'], [...'asdfghjklç'], [...'zxcvbnm', '⌫'], ['ocultar', 'espaço', 'buscar']];
const teclado = (S) => S.tecl ? `<div class="teclado ${S._tecl ? 'sobe-tecl' : ''}" aria-hidden="true">${teclas.map((l) => `<div>${l.map((t) => `<button tabindex="-1" class="${t.length > 1 ? 'larga' : ''} ${t === 'espaço' ? 'espaco' : ''}" data-a="tecla:${t}">${t}</button>`).join('')}</div>`).join('')}</div>` : '';
const barraBusca = (S) => `<div class="buscabaixo">${b('arrowLeft', 'Voltar', 'aba:biblioteca', { cls: 'vidro neutro bolha-voltar' })}<div class="vidro neutro">${campo(S)}</div></div>`;
const mainMovel = (S) => `<main data-rol="main-${S.aba}-${S.tab}-${S.aberto || ''}">${conteudo(S, false)}</main>${letras(S)}`;

// Tela Tocando: a capa sozinha; com fila, letra ou equalizador, a face toma o lugar dela.
// Em tela larga cabem as duas coisas lado a lado.
const tocandoAgora = (S, largo, pe) => largo && S.face !== 'capa'
  ? `<div class="dois"><div class="lado">${palco(S, 'capa')}${pe}</div><div class="lado outro">${palco(S)}</div></div>`
  : `<div class="dois um"><div class="lado">${palco(S)}${pe}</div></div>`;
const telaCheia = (S, largo) => `<section class="cheio ${S.cheio ? 'aberto' : ''} ${S._sobe || ''}" ${S.cheio ? '' : 'inert'}>${ambiente(S, true)}${status}${topoPlayer(S)}${tocandoAgora(S, largo, deck(S))}</section>`;

// ---------- Celular ----------
export const celular = (S) => `<div class="tela fone v-${vis(S)} ${S.tecl ? 'com-tecl' : ''}">${ambiente(S)}${status}${mainMovel(S)}
  <div class="flutua">${mini(S)}${S.aba === 'buscar' ? barraBusca(S) : `<nav class="barra vidro neutro">${nav(S)}</nav>`}</div>
  ${telaCheia(S)}${teclado(S)}${menu(S)}${aviso(S)}</div>`;

// ---------- Tablet ----------
export function tablet(S) {
  const pe = S.orient === 'pe', busca = S.aba === 'buscar';
  const noPl = (i) => S.aba === 'biblioteca' && S.aberto?.[0] === 'pl' && S.aberto[1] === i;
  // O trilho abre para mostrar os nomes; fechado, mostra só ícones e capas
  const trilho = `<div class="trilho vidro neutro ${S.trilho ? 'largo' : ''}"><button class="bt" data-a="trilho" aria-expanded="${S.trilho}" aria-label="${S.trilho ? 'Recolher o menu' : 'Expandir o menu'}" title="${S.trilho ? 'Recolher' : 'Expandir'}">${IC.menu}</button><nav>${nav(S, true)}</nav>
    <h2>Playlists</h2><div class="atalhos" data-rol="atalhos">${S.pls.map((p, i) => `<button class="atalho ${noPl(i) ? 'on' : ''}" data-a="abre:pl:${i}" aria-label="Playlist ${p.nome}">${img(p.ids.length ? MUSICAS[p.ids[0]].album : ALBUNS[0])}<span class="txt"><b>${esc(p.nome)}</b><small>${p.ids.length} músicas</small></span></button>`).join('')}</div></div>`;
  const painel = `<aside class="painel vidro">${ambiente(S, true)}<header class="topo-player"><div><small>Tocando de</small><b>${atual(S).album.nome}</b></div>${botEq(S)}${b('ampliar', 'Abrir em tela cheia', 'abreplayer')}</header>${palco(S)}${deck(S)}</aside>`;
  const corpo = pe ? `${mainMovel(S)}${busca ? `<div class="flutua">${mini(S)}${barraBusca(S)}</div>` : `<div class="doca vidro neutro"><nav>${nav(S)}</nav>${mini(S)}</div>`}`
    : `${trilho}${mainMovel(S)}${painel}${busca ? `<div class="flutua">${barraBusca(S)}</div>` : ''}`;
  return `<div class="tela tab ${pe ? 'pe' : 'deitado'} v-${vis(S)} ${S.trilho && !pe ? 'trilho-largo' : ''} ${S.tecl ? 'com-tecl' : ''}">${ambiente(S)}${status}${corpo}${telaCheia(S, !pe)}${teclado(S)}${menu(S)}${aviso(S)}</div>`;
}

// ---------- Windows ----------
// O tamanho da janela decide o que cabe: quadrada (só capa e controles), estreita, média ou inteira
export const tamanho = (S) => S.jan[0] < 520 || S.jan[1] < 440 ? 'quadrada' : S.jan[0] < 760 ? 'estreita' : S.jan[0] < 1000 ? 'media' : 'inteira';
export const blocoPC = (S) => S.disp === 'windows' && vis(S) === 'expressivo' && ['media', 'inteira'].includes(tamanho(S));
const MARCA = 'Prelude', ICONE = `<img class="icone-app" src="${ICONE_P}" alt="">`;
const metaGrande = (S) => `<div class="meta grande"><b>${atual(S).titulo}</b><span>${atual(S).album.artista} · ${atual(S).album.nome}</span></div>`;
const janela = `<div class="ctl"><button aria-label="Minimizar" tabindex="-1">${IC.min}</button><button aria-label="Maximizar" data-a="jan:g" tabindex="-1">${IC.max}</button><button class="x" aria-label="Fechar" tabindex="-1">${IC.closeWin}</button></div>`;
const puxador = '<div class="puxa" data-puxa title="Puxe para mudar o tamanho da janela" aria-hidden="true"></div>';
const facePC = (S, f, i, n) => S.cheio ? face(S, f, i, n) : b(i, S.painel === f ? 'Fechar painel' : n, `painel:${f}`, { on: S.painel === f });
const botMudo = (S) => b(S.mudo ? 'mudo' : 'volume', S.mudo ? 'Ligar o som' : 'Silenciar', 'mudo');
const botMini = b('miniMode', 'Modo mini', 'minimo');
const ladoDireito = (S) => `<div class="direita">${facePC(S, 'letra', 'lyrics', 'Letra')}${facePC(S, 'eq', 'eq', 'Equalizador')}${facePC(S, 'fila', 'queue', 'Fila')}${botMudo(S)}${volume(S)}${botMini}</div>`;
const transporte = (S) => `<footer class="transporte vidro">${S.cheio ? `<div class="esq"><button class="pilula leve" data-a="fecha" aria-label="Voltar à biblioteca">${IC.chevronDown}<span>Biblioteca</span></button></div>` : `<div class="esq"><button class="agora-mini" data-a="abreplayer" title="Abrir a tela Tocando">${img(atual(S).album)}<span class="txt"><b>${atual(S).titulo}</b><small>${atual(S).album.artista}</small></span></button>${mais(S)}${coracao(S, atual(S))}</div>`}
  <div class="centro"><div class="tempo-linha"><span data-t>${tempo(S.p * atual(S).seg)}</span>${gota()}<span>${tempo(atual(S).seg)}</span></div>${controles(S)}</div>${ladoDireito(S)}</footer>`;
const modoMini = (S) => `<div class="mesa"><div class="janela-mini vidro ${S.visual === 'classico' ? 'polida' : ''}">${img(atual(S).album)}<div class="mm"><div class="mm-topo"><span class="txt"><b>${atual(S).titulo}</b><small>${atual(S).album.artista}</small></span>${b('prev', 'Anterior', 'ant', { cls: 'forte' })}${tocar(S)}${b('next', 'Próxima', 'prox', { cls: 'forte' })}${b('ampliar', 'Voltar à janela inteira', 'minimo')}</div>${andamento}</div></div><p>Fica por cima das outras janelas. O botão da ponta volta ao tamanho normal.</p></div>${S.windhawk ? barraTarefas(S) : ''}`;
// Janela pequena: só a capa, os controles e o modo mini. O nome da música vai para o título da janela.
const quadrada = (S) => `<div class="tela win quadrada v-${S.visual} ${S.visual === 'classico' ? 'classico' : ''}">${ambiente({ ...S, face: 'capa' }, true)}<div class="titulo-jan"><span>${ICONE}${atual(S).titulo} · ${atual(S).album.artista}</span>${janela}</div>
  <div class="palco">${conteudoFace(S, 'capa')}</div>${gota()}<div class="controles">${botMudo(S)}${b('prev', 'Anterior', 'ant', { cls: 'forte' })}${tocar(S)}${b('next', 'Próxima', 'prox', { cls: 'forte' })}${botMini}</div>${puxador}</div>`;

export function windows(S) {
  if (S.minimo) return `<div class="tela win sem v-${S.visual}">${ambiente(S, true)}${modoMini(S)}</div>`;
  if (tamanho(S) === 'quadrada') return quadrada(S);
  if (S.visual === 'classico') return classico(S);
  const bloco = blocoPC(S), curto = tamanho(S) !== 'inteira', rec = S.recolhe || curto;
  const item = (on, i, n, a) => `<button class="item ${on ? 'on' : ''}" data-a="${a}" title="${n}">${IC[i]}<span>${n}</span></button>`;
  const lateral = `<aside class="lateral vidro">${curto ? `<div class="item">${IC.audio}</div>` : `<button class="item" data-a="recolhe" title="${rec ? 'Abrir menu' : 'Recolher menu'}">${IC.menu}<span class="marca">${MARCA}</span></button>`}
      ${bloco ? '' : item(S.cheio, 'disc', 'Tocando', 'abreplayer')}${NAV.map(([k, i, n]) => k === 'ajustes' || k === 'online' ? '' : item(!S.cheio && S.aba === k, i, n, `aba:${k}`)).join('')}
      <h2>Playlists</h2><div class="pls">${S.pls.map((p, i) => item(!S.cheio && S.aba === 'biblioteca' && S.aberto?.[0] === 'pl' && S.aberto[1] === i, 'queue', p.nome, `abre:pl:${i}`)).join('')}</div>${item(!S.cheio && S.aba === 'online', 'globo', 'Recursos Online', 'aba:online')}${item(!S.cheio && S.aba === 'ajustes', 'settings', 'Ajustes', 'aba:ajustes')}</aside>`;
  const player = `<aside class="bloco-player">${ambiente(S, true)}<header class="topo-player"><div><small>Tocando de</small><b>${atual(S).album.nome}</b></div>${botEq(S)}</header>${palco(S)}${deck(S)}<div class="pe-player">${botMudo(S)}${volume(S)}${botMini}</div></aside>`;
  return `<div class="tela win v-${S.visual} ${tamanho(S)} ${rec ? 'recolhido' : ''} ${bloco ? 'com-bloco' : ''}">${ambiente(S, S.cheio)}<div class="titulo-jan"><span>${ICONE}${MARCA}</span>${janela}</div>${lateral}
    ${S.cheio ? `<main class="tocando">${tocandoAgora(S, !curto, metaLinha(S, metaGrande(S)))}</main>` : `<main data-rol="main-${S.aba}-${S.tab}-${S.aberto || ''}">${conteudo(S)}</main>`}
    ${bloco ? player : `${S.painel && !S.cheio ? `<aside class="painel-pc vidro ${S._painel ? 'desliza' : ''}">${b('x', 'Fechar painel', `painel:${S.painel}`, { cls: 'fecha-painel' })}${palco(S, S.painel)}</aside>` : ''}${transporte(S)}`}${puxador}${menu(S)}${aviso(S)}</div>`;
}

// ---------- Windows, visual clássico: janela de vidro, lista agrupada com colunas ----------
function classico(S) {
  const grupos = S.aba === 'buscar' && S.busca.trim() ? achadas(S) : S.aberto ? itensDe(S) : S.tab === 'favoritas' ? MUSICAS.filter((m) => S.fav.has(m.id)) : MUSICAS;
  const albuns = [...new Set(grupos.map((m) => m.album))];
  const caminho = ['Música', S.aba === 'online' ? 'Recursos Online' : S.aba === 'ajustes' ? 'Ajustes' : S.aba === 'buscar' && S.busca.trim() ? 'Resultados' : S.aberto ? (S.aberto[0] === 'al' ? ALBUNS[S.aberto[1]].nome : S.aberto[0] === 'ar' ? ARTISTAS[S.aberto[1]] : S.aberto[0] === 'pa' ? PASTAS[S.aberto[1]].nome : S.pls[S.aberto[1]].nome) : S.tab === 'favoritas' ? 'Favoritas' : S.tab === 'albuns' ? 'Álbuns' : 'Todas as músicas'];
  const no = (n, a, on, nivel = 1, i) => `<button class="no n${nivel} ${on ? 'on' : ''}" data-a="${a}">${IC[i]}${n}</button>`;
  const bib = !S.cheio && S.aba === 'biblioteca';
  const tabela = S.tab === 'albuns' && bib && !S.aberto ? `<div class="grade">${ALBUNS.map((a) => cartao([a], a.nome, a.artista, `abre:al:${a.id}`)).join('')}</div>`
    : `<div class="cab"><span>Álbum</span><span></span><span>Título</span><span>Duração</span><span class="c-art">Artista</span><span></span></div>${albuns.map((al) => `<section class="grupo-c"><button class="ficha-al" data-a="abre:al:${al.id}">${img(al)}<span><b>${al.nome}</b><small>${al.artista}</small><small>${al.ano}</small></span></button><div>${grupos.filter((m) => m.album === al).map((m) => `<div class="faixa ${m.id === atual(S).id ? 'atual' : ''}"><button data-a="toca:${m.id}"><span class="num">${m.n}</span><span>${m.titulo}</span><span>${tempo(m.seg)}</span><span class="tenue">${m.album.artista}</span></button>${coracao(S, m)}</div>`).join('')}</div></section>`).join('') || vazio('search', 'Nada por aqui', 'Tente outra busca ou outra lista.')}`;
  const aba = (n, a, on) => `<button class="${on ? 'on' : ''}" data-a="${a}">${n}</button>`;
  return `<div class="tela win classico ${tamanho(S)}">${ambiente(S, true)}<div class="c-topo"><b>${ICONE}${MARCA}</b><nav>${aba('Tocando', 'abreplayer', S.cheio)}${aba('Biblioteca', 'aba:biblioteca', !S.cheio && S.aba !== 'ajustes')}${aba('Ajustes', 'aba:ajustes', !S.cheio && S.aba === 'ajustes')}</nav>${janela}</div>
    <div class="c-corpo ${S.painel && !S.cheio ? 'com-lista' : ''}">
    ${S.cheio ? `<main class="tocando">${tocandoAgora(S, tamanho(S) === 'inteira', metaLinha(S, metaGrande(S)))}</main>`
    : `<div class="c-barra">${b('arrowLeft', 'Voltar', 'volta', { extra: S.aberto ? '' : 'disabled' })}<span>${caminho.map(esc).join(' › ')}</span>${campo(S)}</div><nav class="arvore" data-rol="arvore">${no('Biblioteca', 'tab:musicas', false, 0, 'library')}${no('Todas as músicas', 'tab:musicas', bib && !S.aberto && S.tab === 'musicas', 1, 'audio')}${no('Álbuns', 'tab:albuns', bib && !S.aberto && S.tab === 'albuns', 1, 'disc')}${no('Favoritas', 'tab:favoritas', bib && !S.aberto && S.tab === 'favoritas', 1, 'heart')}
      ${no('Playlists', 'tab:musicas', false, 0, 'queue')}${S.pls.map((p, i) => no(p.nome, `abre:pl:${i}`, bib && S.aberto?.[0] === 'pl' && +S.aberto[1] === i, 1, 'queue')).join('')}</nav>
      <main data-rol="c-${S.tab}-${S.aberto || ''}-${S.aba}">${S.edita || S.aba === 'ajustes' || S.aba === 'online' || (S.aberto && S.aba === 'biblioteca') ? conteudo(S) : tabela}</main>${S.painel ? `<aside class="c-lista">${palco(S, S.painel)}</aside>` : ''}`}</div>
    <footer class="c-deck"><div class="c-ctl">${b('prev', 'Anterior', 'ant', { cls: 'forte' })}${tocar(S)}${b('next', 'Próxima', 'prox', { cls: 'forte' })}</div>
      <div class="c-meio"><div class="c-nome"><b>${atual(S).titulo}</b> <span>${atual(S).album.artista}</span></div><div class="tempo-linha"><span data-t>${tempo(S.p * atual(S).seg)}</span>${gota()}<span>${tempo(atual(S).seg)}</span></div></div>
      <div class="direita">${b('shuffle', 'Aleatório', 'mistura', { on: S.mistura })}${rep(S)}${mais(S)}${facePC(S, 'letra', 'lyrics', 'Letra')}${facePC(S, 'eq', 'eq', 'Equalizador')}${facePC(S, 'fila', 'queue', 'Fila')}${b(S.mudo ? 'mudo' : 'volume', 'Silenciar', 'mudo')}${volume(S)}${b('miniMode', 'Modo mini', 'minimo')}</div></footer>${puxador}${menu(S)}${aviso(S)}</div>`;
}
