// Estado, cliques, arraste e relógio do protótipo.
import { MUSICAS, ALBUNS, ARTISTAS } from './dados.js';
import { gotaPath, fioPath, cabecaX, tempoEm, FIO } from './gota.js';
import { tons, completa } from './tons.js';
import { pintaFundo, LARG, ALT } from './ondas.js';
import { itensDe, widgets, ATALHOS, padraoTeclas } from './extras.js';
import { celular, tablet, windows, atual, vis, tamanho, blocoPC, versos, tempo, ordenadas, PRONTOS } from './telas.js';

const S = {
  disp: 'celular', orient: 'deitado', visual: 'vidro', tema: 'escuro',
  aba: 'biblioteca', tab: 'musicas', aberto: null, ordem: 'titulo', busca: '', recentes: ['Trio Botânica', 'Domingo', 'Cassette'],
  fila: MUSICAS.map((m) => m.id), pos: 0, tocando: true, p: 0.38, mistura: false, repete: 1, fav: new Set([0, 4, 7, 11, 17]),
  volume: 0.7, mudo: false, eq: [...PRONTOS.Plano], eqNome: 'Plano', dormir: 0, vel: 1,
  edita: null, atalhos: false, teclas: padraoTeclas(), grava: null, globais: false, windhawk: true, netLetra: false, netCapa: false, semCapa: 2,
  jan: [1180, 740], trilho: false, tecl: false,
  cheio: false, face: 'capa', painel: null, recolhe: false, minimo: false, menu: null, aviso: '', volta: null,
  pls: [{ nome: 'Fim de tarde', ids: [0, 7, 14, 17] }, { nome: 'Foco', ids: [4, 5, 9] }, { nome: 'Estrada', ids: [1, 11, 18, 8, 2] }],
};
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => r.querySelectorAll(s);
const palcoEl = $('#aparelho'), escuroSO = matchMedia('(prefers-color-scheme: dark)'), calmo = matchMedia('(prefers-reduced-motion: reduce)');

// ---------- Cores: o destaque vem da capa e é ajustado até passar no contraste de texto ----------
const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const luz = (c) => c.map((v) => (v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4).reduce((s, v, i) => s + v * [0.2126, 0.7152, 0.0722][i], 0);
const contraste = (a, b) => { const [x, y] = [luz(a), luz(b)].sort((m, n) => n - m); return (x + 0.05) / (y + 0.05); };
function legivel(hex, fundo, rumo) {
  let c = rgb(hex);
  for (let i = 0; i < 24 && contraste(c, fundo) < 4.8; i++) c = c.map((v, k) => v + (rumo[k] - v) * 0.08);
  return `rgb(${c.map(Math.round)})`;
}
function cores() {
  const { c1, c2 } = atual(S).album, r = document.documentElement;
  const escuro = S.tema === 'escuro' || (S.tema === 'auto' && escuroSO.matches);
  r.dataset.tema = escuro ? 'escuro' : 'claro';
  const noEscuro = escuro;
  r.style.setProperty('--c1', c1); r.style.setProperty('--c2', c2);
  const al = atual(S).album; al.tons ||= completa([c1, c2].map((c) => rgb(c).map((v) => v / 255)));
  al.tons.forEach((t, i) => r.style.setProperty(`--t${i + 1}`, t));
  r.style.setProperty('--ct', noEscuro ? legivel(c1, [48, 48, 52], [255, 255, 255]) : legivel(c1, [236, 237, 241], [16, 18, 24]));
}

// ---------- Desenho ----------
const DIM = { celular: [384, 800], tablet: [1180, 800], tabletpe: [800, 1100], windows: [1180, 740], widget: [412, 892] };
const TAM = { g: [1180, 740], m: [860, 620], e: [620, 640], q: [330, 410] };
const toque = matchMedia('(pointer: coarse)');
function desenha() {
  if (blocoPC(S)) { S.cheio = false; S.painel = null; } // no Expressivo o player já está na tela
  if (S.aba !== 'buscar' || S.disp === 'windows') S.tecl = false;
  cores();
  const rol = {}; $$('[data-rol]', palcoEl).forEach((e) => { rol[e.dataset.rol] = [e.scrollTop, e.scrollLeft]; });
  const foco = palcoEl.contains(document.activeElement) && !S._semfoco ? document.activeElement : null;
  const chave = foco?.dataset.foco ? `[data-foco="${foco.dataset.foco}"]` : foco?.dataset.a ? `[data-a="${CSS.escape(foco.dataset.a)}"]` : null;
  const cursor = foco?.selectionStart;
  palcoEl.innerHTML = S.disp === 'celular' ? celular(S) : S.disp === 'tablet' ? tablet(S) : S.disp === 'widget' ? widgets(S) : windows(S);
  palcoEl.classList.toggle('tocando-agora', S.tocando);
  $$('[data-rol]', palcoEl).forEach((e) => { if (rol[e.dataset.rol]) [e.scrollTop, e.scrollLeft] = rol[e.dataset.rol]; });
  if (S._topo) { const m = $('main', palcoEl); if (m) m.scrollTop = 0; }
  if (S._vira || S._painel || S._sobe || S._antes || !desenha.ja) { desenha.ja = 1; $$('.fila', palcoEl).forEach((f) => { const l = $('.atual', f); if (l) f.scrollTop = Math.max(0, l.offsetTop - l.offsetHeight * 1.2); }); }
  if (chave) { const n = $(chave, palcoEl); n?.focus({ preventScroll: true }); if (cursor != null && n?.setSelectionRange) n.setSelectionRange(cursor, cursor); }
  if (S._foca) { S._foca = false; $('[data-busca]', palcoEl)?.focus({ preventScroll: true }); }
  for (const k of ['_vira', '_antes', '_menu', '_sobe', '_painel', '_pulsa', '_tecl', '_semfoco', '_topo']) S[k] = null;
  $$('#barra [data-a]').forEach((e) => { const [k, v] = e.dataset.a.split(':'); e.classList.toggle('on', S[k] === v); });
  $('#orient').hidden = S.disp !== 'tablet'; $('#tam').hidden = S.disp !== 'windows'; $('#visual').hidden = S.disp === 'widget';
  $$('#tam [data-a]').forEach((e) => e.classList.toggle('on', String(TAM[e.dataset.a.split(':')[1]]) === String(S.jan)));
  $$('#visual [data-a]').forEach((e) => { const k = e.dataset.a.split(':')[1]; e.hidden = S.disp !== 'windows' && (k === 'fluent' || k === 'classico'); e.classList.toggle('on', vis(S) === k); });
  encaixa(); gotas(); fundo(true);
}
// ---------- Fundo vivo: só pinta o que está à vista, e a cor desliza de uma capa para a outra ----------
let corF = null, relogioF = 6, ultimoF = 0;
const dadosF = new ImageData(LARG, ALT);
function fundo(ja) {
  const telas = [...$$('.ondas', palcoEl)].filter((c) => !c.closest('[inert]')); if (!telas.length) return;
  const alvo = [rgb(atual(S).album.c1), rgb(atual(S).album.c2)];
  corF = corF && !calmo.matches ? corF.map((c, i) => c.map((v, k) => v + (alvo[i][k] - v) * (ja ? 0 : .06))) : alvo;
  const escuro = getComputedStyle(telas[0]).colorScheme === 'dark';
  pintaFundo(dadosF.data, LARG, ALT, relogioF, corF[0], corF[1], escuro);
  telas.forEach((c) => { if (c.width !== LARG) { c.width = LARG; c.height = ALT; } c.getContext('2d').putImageData(dadosF, 0, 0); });
}
let escala = 1;
const altoFora = () => $('#barra').offsetHeight + $('#apresenta').offsetHeight;
function encaixa() {
  const [w, h] = DIM[S.disp + (S.disp === 'tablet' && S.orient === 'pe' ? 'pe' : '')];
  const area = $('#area'), estreito = innerWidth < 560 && (S.disp === 'celular' || S.disp === 'widget'), win = S.disp === 'windows';
  const W = estreito ? innerWidth : win ? S.jan[0] : w, H = estreito ? Math.max(620, innerHeight - altoFora()) : win ? S.jan[1] : h;
  escala = estreito ? 1 : Math.min(1, (innerWidth - 32) / w, Math.max(460, innerHeight - altoFora() - 32) / h);
  palcoEl.style.setProperty('--janh', H + 'px'); Object.assign(palcoEl.style, { width: W + 'px', height: H + 'px', transform: `scale(${escala})` });
  palcoEl.className = `${S.disp} ${estreito ? 'solto' : ''} ${S.tocando ? 'tocando-agora' : ''}`;
  area.style.width = (win ? w : W) * escala + 'px'; area.style.height = (win ? h : H) * escala + 'px';
  $('#dica').hidden = !win || S.jan[0] > 900;
}

// ---------- Gota ----------
let fase = 8, vida = 1, pega = 0, arr = null;
function gotas() {
  const p = arr?.tipo === 'tempo' ? arr.v : S.p;
  $$('.gota', palcoEl).forEach((el) => {
    if (el.closest('[inert]')) return;
    const w = el.clientWidth, h = el.clientHeight; if (!w) return;
    const fio = el.classList.contains('so-ver'), [l, o4, o3, o2, o1, ...resto] = el.firstElementChild.children, g = resto.at(-1), x = cabecaX(w, h, p), meu = arr?.el === el;
    [o1, o2, o3, o4].forEach((o, i) => o.setAttribute('d', gotaPath(w, h, p, fase, vida, i + 1, 0, fio)));
    el.setAttribute('aria-valuenow', Math.round(p * 100)); el.setAttribute('aria-valuetext', tempo(p * atual(S).seg));
    if (fio) { trilho(l, p * w + 6, w, h, h * FIO.altura); g.setAttribute('d', fioPath(w, h, p)); return; }
    trilho(l, x, w, h);
    const [luz, aro] = resto; aro.setAttribute('d', gotaPath(w, h, p, 0, 0, -1, meu ? pega : 0));
    luz.setAttribute('cx', x); luz.setAttribute('cy', h / 2); luz.setAttribute('r', h * (0.72 + 0.05 * Math.sin(fase * 1.6) * vida + (meu ? pega * 0.16 : 0)));
    g.setAttribute('d', gotaPath(w, h, p, 0, 0, 0, meu ? pega : 0));
    if (meu) el.lastElementChild.style.left = x + 'px';
  });
  $$('.vol', palcoEl).forEach((el) => {
    const w = el.clientWidth, h = el.clientHeight, v = S.mudo ? 0 : S.volume; if (!w) return;
    const [l, g] = el.firstElementChild.children; trilho(l, cabecaX(w, h, v), w, h);
    g.setAttribute('d', gotaPath(w, h, v, 0, 0, 0)); el.setAttribute('aria-valuenow', Math.round(v * 100));
  });
}
function trilho(l, x, w, h, y = h / 2) { l.setAttribute('x1', Math.min(x, w - 2)); l.setAttribute('x2', w - 2); l.setAttribute('y1', y); l.setAttribute('y2', y); }
let verso = -1;
function escreve(p = S.p) {
  const t = tempo(p * atual(S).seg); $$('[data-t]', palcoEl).forEach((e) => { e.textContent = t; });
  const i = Math.floor(p * 12);
  if (i !== verso) { verso = i; $$('.versos', palcoEl).forEach((e) => { e.innerHTML = versos({ ...S, p }); e.classList.remove('passa'); void e.offsetWidth; e.classList.add('passa'); }); }
  return t;
}
let antes = performance.now();
(function quadro(agora) {
  const dt = Math.min(0.25, ((agora || antes) - antes) / 1000); antes = agora || antes;
  const alvo = S.tocando ? 1 : 0;
  if (S.tocando && !arr) { S.p += dt * S.vel / atual(S).seg; if (S.p >= 1) { S.p = 0; if (S.repete !== 2) muda(1, true); } escreve(); }
  if (S.tocando || Math.abs(vida - alvo) > 0.005 || arr) {
    vida += (alvo - vida) * 0.08; pega += ((arr ? 1 : 0) - pega) * 0.25;
    if (S.tocando && !calmo.matches) fase += dt;
    gotas();
  }
  if (S.tocando && !calmo.matches) relogioF += dt;
  if (agora - ultimoF > 33) { ultimoF = agora; fundo(); }
  requestAnimationFrame(quadro);
})();

// ---------- Ações ----------
function muda(d, sozinha) {
  const fim = S.pos + d >= S.fila.length;
  if (sozinha && fim && !S.repete) { S.tocando = false; desenha(); return; }
  vaiPara((S.pos + d + S.fila.length) % S.fila.length);
}
function vaiPara(i) { S._antes = atual(S).album; S.pos = i; if (S._antes === atual(S).album) S._antes = null; S.p = 0; verso = -1; S.tocando = true; desenha(); }
let relAviso;
function topo() { S._topo = true; }
function avisa(t, volta) { S.aviso = t; S.volta = volta || null; clearTimeout(relAviso); relAviso = setTimeout(() => { S.aviso = ''; S.volta = null; desenha(); }, 4000); }
const embaralha = (v) => { v = [...v]; for (let i = v.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [v[i], v[j]] = [v[j], v[i]]; } return v; };
const visiveis = () => S.aberto ? itensDe(S) : ordenadas(S, S.tab === 'favoritas' ? MUSICAS.filter((m) => S.fav.has(m.id)) : MUSICAS);
const AC = {
  disp(v) { S.disp = v; S.menu = null; S.cheio = false; S.minimo = false; S.face = 'capa'; }, orient(v) { S.orient = v; }, visual(v) { S.visual = v; S.minimo = false; S.cheio = false; S.face = 'capa'; S.painel = null; S.edita = null; }, tema(v) { S.tema = v; },
  tocar() { S.tocando = !S.tocando; }, prox() { muda(1); }, ant() { if (S.p * atual(S).seg > 4) { S.p = 0; verso = -1; } else muda(-1); },
  mistura() { S.mistura = !S.mistura; const a = S.fila[S.pos], resto = S.fila.filter((x) => x !== a); S.fila = S.mistura ? [a, ...embaralha(resto)] : [...S.fila].sort((x, y) => x - y); S.pos = S.fila.indexOf(a); }, repete() { S.repete = [1, 2, 0][S.repete]; },
  fav(id) { id = +id; if (S.fav.has(id)) S.fav.delete(id); else { S.fav.add(id); S._pulsa = id; } S.menu = null; },
  jan(t) { S.jan = [...TAM[t]]; S.minimo = false; }, trilho() { S.trilho = !S.trilho; },
  tecla(t) { if (t === 'ocultar' || t === 'buscar') { S.tecl = false; S._semfoco = true; document.activeElement?.blur(); } else S.busca = t === '⌫' ? S.busca.slice(0, -1) : S.busca + (t === 'espaço' ? ' ' : t); },
  face(f) { S.face = S.face === f ? 'capa' : f; S._vira = true; },
  painel(f) { S._painel = !S.painel; S.painel = S.painel === f ? null : f; }, abreeq() { if (S.disp === 'windows' && !blocoPC(S)) S.painel = 'eq'; else { S.face = 'eq'; if (S.disp === 'celular' || (S.disp === 'tablet' && S.orient === 'pe')) AC.abreplayer(); } },
  abreplayer() { if (!S.cheio) S._sobe = 'sobe'; S.cheio = true; }, fecha() { S.cheio = false; S._sobe = 'desce'; },
  aba(v) { S.edita = null; S.atalhos = false; if (v !== 'buscar') S.busca = ''; S.aba = v; S.aberto = null; S.cheio = false; S._foca = v === 'buscar' && S.disp === 'windows'; }, tab(v) { S.edita = null; S.tab = v; S.aba = 'biblioteca'; S.aberto = null; }, volta() { S.aberto = null; },
  abre(t, i) { S.edita = null; topo(); S.aberto = [t, +i]; S.aba = 'biblioteca'; S.menu = null; S.cheio = false; }, ordem() { S.ordem = { titulo: 'artista', artista: 'album', album: 'titulo' }[S.ordem]; },
  toca(id) { const ms = S.aba === 'buscar' ? MUSICAS : visiveis(); if (ms.some((m) => m.id === +id)) S.fila = ms.map((m) => m.id); else S.fila = MUSICAS.map((m) => m.id); const a = atual(S)?.album; S.pos = S.fila.indexOf(+id); S.p = 0; verso = -1; S.tocando = true; if (a !== atual(S).album) S._antes = a; if (S.busca.trim() && S.aba === 'buscar') S.recentes = [S.busca.trim(), ...S.recentes.filter((r) => r !== S.busca.trim())].slice(0, 6); },
  todas(mix) { const v = visiveis().map((m) => m.id); if (!v.length) return; S.fila = mix ? embaralha(v) : v; S.mistura = !!mix; vaiPara(0); },
  pula(i) { vaiPara(+i); }, tira(i) { i = +i; const f = [...S.fila], p = S.pos; S.fila.splice(i, 1); if (i < S.pos) S.pos--; avisa('Tirada da fila', () => { S.fila = f; S.pos = p; }); },
  seguir(id) { S.fila.splice(S.pos + 1, 0, +id); S.menu = null; avisa('Toca a seguir'); },
  menu(id, pl, e) { const r = palcoEl.getBoundingClientRect(), a = S.menu; S._menu = !a; S.menu = { id: +id, pl: pl === 'pl', x: a ? a.x : (e.x - r.left) / escala, y: a ? a.y : (e.y - r.top) / escala }; }, fechamenu() { S.menu = null; },
  poe(i) { const p = S.pls[i], id = S.menu.id, ids = [...p.ids]; if (ids.includes(id)) { p.ids = ids.filter((x) => x !== id); avisa(`Tirada de ${p.nome}`, () => { p.ids = ids; }); } else { p.ids.push(id); avisa(`Adicionada a ${p.nome}`, () => { p.ids = ids; }); } S.menu = null; },
  nova() { S.edita = { i: null, nova: true, nome: `Playlist ${S.pls.length + 1}`, ids: S.menu ? [S.menu.id] : [], capa: null }; S.menu = null; S.aba = 'biblioteca'; S.cheio = false; S.minimo = false; topo(); },
  guardatudo() { S.edita = { i: null, nova: true, nome: S.aberto[0] === 'al' ? ALBUNS[S.aberto[1]].nome : S.aberto[0] === 'ar' ? ARTISTAS[S.aberto[1]] : `Playlist ${S.pls.length + 1}`, ids: itensDe(S).map((m) => m.id), capa: null }; topo(); },
  edita(i, mais) { const p = S.pls[i]; S.edita = { i: +i, nome: p.nome, ids: [...p.ids], capa: p.capa ?? null, mais: mais === 'mais' }; topo(); },
  edmais() { S.edita.mais = !S.edita.mais; S.edita.busca = ''; topo(); }, edpoe(id) { const e = S.edita; id = +id; e.ids = e.ids.includes(id) ? e.ids.filter((x) => x !== id) : [...e.ids, id]; },
  edtira(i) { S.edita.ids.splice(i, 1); }, edcapa(c) { S.edita.capa = c === 'auto' ? null : +c; }, edcancela() { S.edita = null; },
  edsalva() { const e = S.edita, nome = e.nome.trim() || 'Sem nome', capa = e.capa != null && e.ids.some((x) => MUSICAS[x].album.id === e.capa) ? e.capa : null, nova = { nome, ids: e.ids, capa }; S.edita = null; S.aba = 'biblioteca';
    if (e.nova) { S.pls.push(nova); S.tab = 'playlists'; S.aberto = ['pl', S.pls.length - 1]; avisa('Playlist criada'); } else { const antes = S.pls[e.i]; S.pls[e.i] = nova; avisa('Playlist salva', () => { S.pls[e.i] = antes; }); } topo(); },
  edapaga() { const { i } = S.edita, p = S.pls[i], ab = S.aberto; S.pls.splice(i, 1); S.edita = null; S.aberto = null; S.tab = 'playlists'; avisa(`${p.nome} apagada`, () => { S.pls.splice(i, 0, p); S.aberto = ab; }); },
  tirapl(id) { const p = S.pls[S.aberto[1]], ids = p.ids; p.ids = ids.filter((x) => x !== +id); S.menu = null; avisa(`Tirada de ${p.nome}`, () => { p.ids = ids; }); },
  atalhos() { S.atalhos = !S.atalhos; S.grava = null; S.aba = 'ajustes'; S.cheio = false; topo(); }, grava(id) { S.grava = S.grava === id ? null : id; }, tecpadrao() { S.teclas = padraoTeclas(); S.grava = null; avisa('Atalhos restaurados'); },
  globais() { S.globais = !S.globais; }, windhawk() { S.windhawk = !S.windhawk; },
  netletra() { S.netLetra = !S.netLetra; }, netcapa() { S.netCapa = !S.netCapa; }, baixacapas() { S.semCapa = 0; avisa('2 capas novas (exemplo)'); },
 desfaz() { S.volta?.(); S.aviso = ''; S.volta = null; },
  eq(n) { S.eq = [...PRONTOS[n]]; S.eqNome = n; }, dormir(v) { S.dormir = +v; }, vel(v) { S.vel = +v; }, mudo() { S.mudo = !S.mudo; }, recolhe() { S.recolhe = !S.recolhe; }, minimo() { S.minimo = !S.minimo; },
  limpa() { S.busca = ''; S._foca = true; }, usa(i) { S.busca = S.recentes[i]; }, esquece(i) { S.recentes.splice(i, 1); }, exemplo(f) { avisa(f === 'formatos' ? 'No app, abre as configurações do Windows' : f === 'foto' ? 'No app, abre a escolha de foto' : 'No app, abre a escolha de pastas'); },
  letra(l) { vaiLetra(l); return false; },
};
document.addEventListener('click', (e) => {
  const el = e.target.closest('[data-a]'); if (!el || el.disabled) return;
  const [a, x, y] = el.dataset.a.split(':');
  const r = el.getBoundingClientRect();
  if (AC[a](x, a === 'menu' ? y : y, { x: r.left, y: r.bottom }) !== false) desenha();
});
document.addEventListener('input', (e) => { if (e.target.matches('[data-ednome]')) { S.edita.nome = e.target.value; return; } if (e.target.matches('[data-edbusca]')) { S.edita.busca = e.target.value; desenha(); return; } if (e.target.matches('[data-busca]')) { S.busca = e.target.value; if (S.busca && S.aba !== 'buscar') { S.aba = 'buscar'; S.aberto = null; } desenha(); } });
function valor(e) {
  const r = arr.el.getBoundingClientRect();
  if (arr.tipo === 'eq') return Math.max(-12, Math.min(12, Math.round((0.5 - (e.clientY - r.top) / r.height) * 24)));
  return tempoEm((e.clientX - r.left) / escala, arr.el.clientWidth, arr.el.clientHeight);
}
function banda(el, v) { v = Math.max(-12, Math.min(12, v)); S.eq[el.dataset.i] = v; S.eqNome = 'Personalizado'; el.style.setProperty('--v', (v + 12) / 24); el.setAttribute('aria-valuenow', v); el.nextElementSibling.textContent = (v > 0 ? '+' : '') + v; $$('.prontos .on').forEach((b) => b.classList.remove('on')); }
function aplica(e) {
  const v = arr.v = valor(e);
  if (arr.tipo === 'tempo') arr.el.lastElementChild.textContent = escreve(v); else if (arr.tipo === 'volume') { S.volume = v; S.mudo = false; } else banda(arr.el, v);
  gotas();
}
// ---------- Lateral alfabética ----------
// Vai até a letra; se nenhuma música começa com ela, vai até a próxima que tem
function vaiLetra(l) {
  const m = $('main', palcoEl), itens = [...$$('main [data-letra]', palcoEl)], alvo = itens.find((i) => i.dataset.letra >= l) || itens.at(-1);
  if (!alvo) return 0;
  m.scrollTop += (alvo.getBoundingClientRect().top - m.getBoundingClientRect().top) / escala - 70;
  const iguais = itens.filter((i) => i.dataset.letra === l);
  itens.forEach((i) => i.classList.toggle('marcada', i.dataset.letra === l));
  return iguais.length;
}
let az = null, azL = '', azFim;
function deslizaAZ(e) {
  const bs = [...$$('button', az)], r0 = bs[0].getBoundingClientRect(), r1 = bs.at(-1).getBoundingClientRect();
  const i = Math.max(0, Math.min(bs.length - 1, Math.floor((e.clientY - r0.top) / (r1.bottom - r0.top) * bs.length)));
  const bolha = $('.bolha-az', az), topo = az.getBoundingClientRect().top;
  bolha.style.top = (Math.max(r0.top + 20 * escala, Math.min(r1.bottom - 20 * escala, e.clientY)) - topo) / escala + 'px';
  if (bs[i].dataset.l === azL) return;
  azL = bs[i].dataset.l; vaiLetra(azL);
  bs.forEach((x, k) => { x.classList.toggle('on', k === i); x.style.setProperty('--d', Math.max(0, 1 - Math.abs(k - i) / 4)); });
  $('b', bolha).textContent = azL;
  navigator.vibrate?.(6);
}
palcoEl.addEventListener('pointerdown', (e) => { const el = e.target.closest('[data-az]'); if (!el) return; clearTimeout(azFim); az = el; azL = ''; el.setPointerCapture(e.pointerId); el.classList.add('pegando'); deslizaAZ(e); });
document.addEventListener('pointermove', (e) => { if (az) deslizaAZ(e); });
for (const t of ['pointerup', 'pointercancel']) document.addEventListener(t, () => { if (!az) return; const el = az; az = null; azFim = setTimeout(() => { el.classList.remove('pegando'); $$('.marcada', palcoEl).forEach((i) => i.classList.remove('marcada')); }, 450); });
palcoEl.addEventListener('pointerdown', (e) => { const el = e.target.closest('[data-arrasta]'); if (!el || e.button) return; arr = { el, tipo: el.dataset.arrasta }; el.setPointerCapture(e.pointerId); el.classList.add('pega'); aplica(e); });
document.addEventListener('pointermove', (e) => { if (arr) aplica(e); });
const solta = (e) => { if (!arr) return; if (arr.tipo === 'tempo' && e.type === 'pointerup') S.p = arr.v; arr.el.classList.remove('pega'); arr = null; escreve(); gotas(); };
document.addEventListener('pointerup', solta); document.addEventListener('pointercancel', solta);
// ---------- Teclado: cada ação tem uma combinação, que a pessoa pode trocar ----------
const NOMES = { ' ': 'Espaço', ArrowRight: '→', ArrowLeft: '←', ArrowUp: '↑', ArrowDown: '↓', Escape: 'Esc' };
const combo = (e) => ['Control', 'Shift', 'Alt', 'Meta'].includes(e.key) ? '' : [e.ctrlKey || e.metaKey ? 'Ctrl' : '', e.altKey ? 'Alt' : '', e.shiftKey ? 'Shift' : '', NOMES[e.key] || (e.key.length === 1 ? e.key.toUpperCase() : e.key)].filter(Boolean).join('+');
const facePC = (n) => S.cheio || S.disp !== 'windows' || blocoPC(S) ? AC.face(n) : AC.painel(n);
const pulaSeg = (d) => { S.p = Math.max(0, Math.min(0.999, S.p + d / atual(S).seg)); escreve(); };
const som = (d) => { S.volume = Math.round(Math.max(0, Math.min(1, S.volume + d)) * 100) / 100; S.mudo = false; avisa(`Volume ${Math.round(S.volume * 100)}%`); };
const rapidez = (d) => { S.vel = Math.max(0.5, Math.min(2, S.vel + d)); avisa(`Velocidade ${String(S.vel).replace('.', ',')}×`); };
const FAZ = { tocar: () => AC.tocar(), prox: () => AC.prox(), ant: () => AC.ant(), mais5: () => pulaSeg(5), menos5: () => pulaSeg(-5), mais30: () => pulaSeg(30), menos30: () => pulaSeg(-30), inicio: () => { S.p = 0; escreve(); }, mistura: () => AC.mistura(), repete: () => AC.repete(), fav: () => AC.fav(atual(S).id),
  volmais: () => som(0.05), volmenos: () => som(-0.05), mudo: () => AC.mudo(), velmais: () => rapidez(0.25), velmenos: () => rapidez(-0.25),
  tocando: () => S.cheio ? AC.fecha() : AC.abreplayer(), busca: () => AC.aba('buscar'), letra: () => facePC('letra'), fila: () => facePC('fila'), eq: () => facePC('eq'), novapl: () => AC.nova(), mini: () => AC.minimo(), ajuda: () => AC.atalhos(),
  fechar: () => { if (S.menu) S.menu = null; else if (S.edita?.mais) AC.edmais(); else if (S.edita) S.edita = null; else if (S.minimo) S.minimo = false; else if (S.cheio) AC.fecha(); else if (S.painel) S.painel = null; else if (S.atalhos) S.atalhos = false; else S.aberto = null; } };
const NOME_AT = Object.fromEntries(ATALHOS.flatMap(([, l]) => l.map(([id, n]) => [id, n])));
document.addEventListener('keydown', (e) => {
  const c = combo(e);
  if (S.grava) {
    if (!c) return; e.preventDefault();
    if (c === 'Esc') S.grava = null; else if (c === 'Tab') return;
    else { const dono = Object.keys(S.teclas).find((k) => S.teclas[k] === c && k !== S.grava), antes = { ...S.teclas }; if (dono) S.teclas[dono] = ''; S.teclas[S.grava] = c; avisa(dono ? `${c} era de “${NOME_AT[dono]}”, que ficou sem atalho` : 'Atalho trocado', () => { S.teclas = antes; }); S.grava = null; }
    desenha(); return;
  }
  if (e.target.matches('input')) { if (e.target.matches('[data-busca]') ? (e.key === 'Escape' || (e.key === 'Enter' && S.tecl)) : e.key === 'Escape') { if (S.edita) FAZ.fechar(); else if (S.tecl) AC.tecla('ocultar'); else AC.limpa(); desenha(); } if (!e.ctrlKey || !/^(Ctrl\+[→←↑↓]|Ctrl\+[ACVXZ])$/.test(c)) { if (!e.ctrlKey) return; } else return; }
  const alca = e.target.closest?.('[data-alca]'), d = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[e.key];
  if (alca && (e.key === 'ArrowUp' || e.key === 'ArrowDown') && !e.ctrlKey) { e.preventDefault(); const i = +alca.dataset.alca, n = i - d; if (n >= 0 && n < S.edita.ids.length) { const v = S.edita.ids; [v[i], v[n]] = [v[n], v[i]]; desenha(); } return; }
  const el = e.target.closest?.('[data-arrasta]');
  if (el && d && !e.ctrlKey && !e.shiftKey) { e.preventDefault(); if (el.dataset.arrasta === 'eq') banda(el, S.eq[el.dataset.i] + d); else if (el.dataset.arrasta === 'volume') { S.volume = Math.max(0, Math.min(1, S.volume + d * 0.05)); S.mudo = false; } else pulaSeg(d * 5); gotas(); return; }
  if (e.target.matches('button') && (e.key === ' ' || e.key === 'Enter')) return;
  const id = Object.keys(S.teclas).find((k) => S.teclas[k] === c);
  if (id) { e.preventDefault(); FAZ[id](); desenha(); }
});
// ---------- Arrastar para mudar a ordem da playlist ----------
let mao = null;
palcoEl.addEventListener('pointerdown', (e) => { const el = e.target.closest('[data-alca]'); if (!el || e.button) return; e.preventDefault(); mao = +el.dataset.alca; S._pega = mao; desenha(); });
document.addEventListener('pointermove', (e) => {
  if (mao == null || !S.edita) return;
  const ls = [...$$('.lista-ed .linha', palcoEl)], r = ls[0].getBoundingClientRect(), n = Math.max(0, Math.min(ls.length - 1, Math.floor((e.clientY - r.top) / r.height)));
  const m = $('main', palcoEl), q = m.getBoundingClientRect(); if (e.clientY > q.bottom - 60) m.scrollTop += 10; else if (e.clientY < q.top + 60) m.scrollTop -= 10;
  if (n !== mao) { const v = S.edita.ids; v.splice(n, 0, v.splice(mao, 1)[0]); mao = S._pega = n; desenha(); }
});
for (const t of ['pointerup', 'pointercancel']) document.addEventListener(t, () => { if (mao == null) return; mao = null; S._pega = null; desenha(); });
// ---------- Teclado: só aparece quando a pessoa toca no campo de busca ----------
document.addEventListener('focusin', (e) => { if (e.target.matches('[data-busca]') && S.disp !== 'windows' && !S.tecl && !toque.matches) { S.tecl = S._tecl = true; desenha(); } });
document.addEventListener('pointerdown', (e) => { if (e.target.closest('.teclado')) e.preventDefault(); });
// ---------- Janela do Windows: puxe o canto ----------
let puxa = null;
palcoEl.addEventListener('pointerdown', (e) => { if (!e.target.closest('[data-puxa]')) return; e.preventDefault(); puxa = { x: e.clientX, y: e.clientY, j: [...S.jan] }; });
document.addEventListener('pointermove', (e) => {
  if (!puxa) return;
  const antes = tamanho(S);
  S.jan = [Math.round(Math.min(1180, Math.max(300, puxa.j[0] + (e.clientX - puxa.x) / escala))), Math.round(Math.min(740, Math.max(340, puxa.j[1] + (e.clientY - puxa.y) / escala)))];
  if (tamanho(S) !== antes) desenha(); else { encaixa(); gotas(); }
});
document.addEventListener('pointerup', () => { if (puxa) { puxa = null; desenha(); } });
addEventListener('resize', () => { encaixa(); gotas(); }); escuroSO.addEventListener('change', desenha);
if (location.hash) Object.assign(S, JSON.parse(decodeURIComponent(location.hash.slice(1))));
desenha();
// Lê até 4 tons de cada capa, em miniatura, uma vez só
ALBUNS.forEach((al) => { const im = new Image(); im.onload = () => { const c = document.createElement('canvas'); c.width = c.height = 64; const x = c.getContext('2d', { willReadFrequently: true }); x.drawImage(im, 0, 0, 64, 64); al.tons = tons(x.getImageData(0, 0, 64, 64).data) || al.tons; cores(); }; im.src = al.capa; });
