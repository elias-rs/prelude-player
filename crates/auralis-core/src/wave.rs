//! A barra de progresso: UMA gota deitada, reta, com a cabeça à direita.
//!
//! A cabeça marca o tempo atual e tudo o que já tocou é a cauda dela. Atrás da
//! cauda correm até quatro ondas: colinas longas e macias que nascem à esquerda,
//! viajam para a direita, cada uma no seu passo, e crescem, como se empurrassem a
//! gota. Quanto mais a música avança, mais ondas aparecem. Um contorno envolve a
//! cabeça e se desfaz na cauda. Mesma conta de `design-v4/gota.js`.

use std::f32::consts::PI;
use std::fmt::Write;

/// Raio da cabeça em relação à altura da barra.
const HEAD: f32 = 0.29;
/// Espessura do contorno em relação à altura da barra.
const RIM: f32 = 0.06;
/// Comprimento do afunilamento, em raios.
const NECK: f32 = 6.0;
const STEPS: usize = 64;

type P = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Contorno: a mesma gota, um pouco maior. Desenhe atrás de `Core`.
    Rim,
    /// A gota inteira: cauda + cabeça.
    Core,
    /// Ondas translúcidas, na ordem em que surgem ao longo da música.
    First,
    Second,
    Third,
    Fourth,
}

struct Ripple {
    length: f32,
    /// Pixels por segundo, para a direita.
    speed: f32,
    height: f32,
    phase: f32,
    /// Trecho da música em que a camada surge aos poucos.
    from: f32,
    to: f32,
}

impl Layer {
    fn ripple(self) -> Option<Ripple> {
        let r = |length, speed, height, phase, from, to| Some(Ripple { length, speed, height, phase, from, to });
        match self {
            Layer::Rim | Layer::Core => None,
            Layer::First => r(118.0, 40.0, 1.12, 0.0, 0.00, 0.06),
            Layer::Second => r(164.0, 29.0, 1.38, 1.9, 0.06, 0.28),
            Layer::Third => r(92.0, 52.0, 1.00, 3.7, 0.26, 0.52),
            Layer::Fourth => r(138.0, 21.0, 1.26, 5.1, 0.48, 0.78),
        }
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Espessura do contorno, em pixels. O brilho em volta da cabeça tem raio de `h * 0.72`.
pub fn rim(h: f32) -> f32 {
    (h * RIM).max(1.4)
}

/// Player minimizado: altura do fio dentro da barra e sua grossura.
const LINE_Y: f32 = 0.76;
const LINE: f32 = 3.0;

/// Centro vertical do desenho. No player minimizado o fio fica mais baixo e as ondas usam a altura toda.
pub fn center_y(h: f32, bare: bool) -> f32 {
    if bare { h * LINE_Y } else { h / 2.0 }
}

/// Centro horizontal da cabeça da gota.
pub fn head_x(w: f32, h: f32, progress: f32) -> f32 {
    let r = h * HEAD;
    r + progress.clamp(0.0, 1.0) * (w - 2.0 * r).max(0.0)
}

/// O inverso de `head_x`: posição do ponteiro para progresso de 0 a 1.
pub fn progress_at(x: f32, w: f32, h: f32) -> f32 {
    let r = h * HEAD;
    let span = w - 2.0 * r;
    if span > 0.0 && x.is_finite() { ((x - r) / span).clamp(0.0, 1.0) } else { 0.0 }
}

/// Escreve em `out` (reaproveitado entre quadros) o caminho SVG da camada.
/// `seconds` só anda com a música tocando. `amp`: 1 tocando, perto de 0 pausada.
/// `grab`: 0 solta, 1 segurada. `bare`: player minimizado, só ondas sobre um fio, sem
/// gota nem contorno, para não parecer um controle.
#[allow(clippy::too_many_arguments)]
pub fn path_into(out: &mut String, w: f32, h: f32, progress: f32, seconds: f32, amp: f32, grab: f32, layer: Layer, bare: bool) {
    out.clear();
    let r0 = h * HEAD;
    if !(h > 4.0 && w > 2.0 * r0) || !progress.is_finite() || !seconds.is_finite() {
        return;
    }
    let progress = progress.clamp(0.0, 1.0);
    let cy = center_y(h, bare);
    let c = if bare { (progress * w).max(0.01) } else { head_x(w, h, progress) };
    if bare && layer == Layer::Rim {
        return;
    }
    if bare && layer == Layer::Core {
        let r = (LINE / 2.0).min(c / 2.0);
        let (a, b, up, down) = (r, c - r, cy - r, cy + r);
        let _ = write!(out, "M {a:.1} {up:.1} L {b:.1} {up:.1} A {r:.1} {r:.1} 0 0 1 {b:.1} {down:.1} L {a:.1} {down:.1} A {r:.1} {r:.1} 0 0 1 {a:.1} {up:.1} Z");
        return;
    }

    let mut top = [(0.0f32, 0.0f32); STEPS + 1];
    let mut bot = top;
    let at = |i: usize, end: f32| end * i as f32 / STEPS as f32;
    let ripple = layer.ripple();
    let neck = if let Some(r) = &ripple {
        // Barras largas têm ondas mais longas.
        let wide = (w / 320.0).clamp(0.8, 1.5);
        let k = 2.0 * PI / (r.length * wide);
        let phase = k * r.speed * wide * seconds - r.phase;
        // Surge aos poucos, cresce ao longo da música e respira devagar.
        let breathe = 0.8 + 0.2 * (seconds * 0.9 + r.phase * 2.0).sin();
        let height = (cy - 1.5) * amp * r.height * smooth(r.from, r.to, progress) * (0.72 + 0.28 * progress) * breathe;
        let height = height.clamp(0.0, cy - 1.0);
        let end = if bare { (c * 0.35).min(60.0) } else { r0 * 4.0 };
        let echo = if bare { 0.0 } else { 0.42 };
        for i in 0..=STEPS {
            let x = at(i, c);
            let grow = 0.5 + 0.5 * (x / c); // menor ao nascer, cheia ao chegar perto da gota
            let edge = smooth(0.0, (c * 0.35).min(70.0), x) * smooth(0.0, end, c - x);
            let hill = |angle: f32| (0.5 + 0.5 * angle.sin()).powi(2); // macia: nunca faz bico
            let size = height * grow * edge;
            top[i] = (x, cy - 0.4 - hill(k * x - phase) * size);
            bot[i] = (x, cy + 0.4 + hill(k * x - phase - 2.1) * echo * size); // reflexo, atrasado
        }
        c
    } else {
        let neck = c - (r0 * NECK).min(c);
        for i in 0..=STEPS {
            let x = at(i, neck);
            // O contorno some atrás da cauda e só aparece em volta da cabeça.
            let thick = (0.5 + (r0 * 0.3 - 0.5) * (x / c)) * if layer == Layer::Rim { 0.6 } else { 1.0 };
            top[i] = (x, cy - thick);
            bot[i] = (x, cy + thick);
        }
        neck
    };

    // Escrever em String nunca falha, por isso o resultado é ignorado.
    let _ = write!(out, "M {:.1} {:.1}", top[0].0, top[0].1);
    for p in top.windows(2) {
        quad(out, p[0], p[1]);
    }
    let _ = write!(out, " L {:.1} {:.1}", top[STEPS].0, top[STEPS].1);
    if ripple.is_none() {
        let extra = if layer == Layer::Rim { rim(h) } else { 0.0 };
        head(out, (c, cy), r0 * (1.0 + 0.16 * grab.clamp(0.0, 1.0)) + extra, neck, top[STEPS], bot[STEPS]);
    }
    for p in bot.windows(2).rev() {
        quad(out, p[1], p[0]);
    }
    out.push_str(" Z");
}

/// Pescoço, volta da cabeça e pescoço de novo, sempre pela tangente (sem quinas).
fn head(out: &mut String, center: P, r: f32, neck: f32, from: P, to: P) {
    let (c, cy) = center;
    let len = c - neck;
    // Tangente de um ponto ao círculo; no início da música vira um círculo limpo.
    let open = 0.86 * (r / len.max(0.01)).min(1.0).acos();
    let (a0, a1) = (PI + open, 3.0 * PI - open);
    let pt = |a: f32| (c + r * a.cos(), cy + r * a.sin());
    let tg = |a: f32| (-a.sin(), a.cos());
    let k = len * 0.42;

    let (a, ta, b, tb) = (pt(a0), tg(a0), pt(a1), tg(a1));
    cubic(out, (neck + len * 0.3, from.1), (a.0 - ta.0 * k, a.1 - ta.1 * k), a);
    let step = (a1 - a0) / 4.0;
    let q = 4.0 / 3.0 * (step / 4.0).tan() * r;
    for i in 0..4 {
        let u = a0 + step * i as f32;
        let (p0, t0, p1, t1) = (pt(u), tg(u), pt(u + step), tg(u + step));
        cubic(out, (p0.0 + t0.0 * q, p0.1 + t0.1 * q), (p1.0 - t1.0 * q, p1.1 - t1.1 * q), p1);
    }
    cubic(out, (b.0 + tb.0 * k, b.1 + tb.1 * k), (neck + len * 0.3, to.1), to);
}

fn quad(out: &mut String, a: P, b: P) {
    let _ = write!(out, " Q {:.1} {:.1} {:.1} {:.1}", a.0, a.1, (a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
}

fn cubic(out: &mut String, a: P, b: P, c: P) {
    let _ = write!(out, " C {:.1} {:.1} {:.1} {:.1} {:.1} {:.1}", a.0, a.1, b.0, b.1, c.0, c.1);
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAYERS: [Layer; 6] = [Layer::Rim, Layer::Core, Layer::First, Layer::Second, Layer::Third, Layer::Fourth];

    fn numbers(s: &str) -> Vec<f32> {
        s.split(' ').filter_map(|t| t.parse().ok()).collect()
    }

    /// Maior distância da linha do meio: o tamanho da onda.
    fn height(progress: f32, layer: Layer) -> f32 {
        let mut s = String::new();
        path_into(&mut s, 320.0, 32.0, progress, 5.0, 1.0, 0.0, layer, false);
        numbers(&s).chunks(2).map(|p| (p[1] - 16.0).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn path_is_closed_and_stays_inside() {
        let mut s = String::new();
        for (w, h) in [(240.0, 24.0), (560.0, 32.0), (84.0, 22.0)] {
            for i in 0..=40 {
                for grab in [0.0, 1.0] {
                    for layer in LAYERS {
                        path_into(&mut s, w, h, i as f32 / 40.0, i as f32 * 0.7, 1.0, grab, layer, false);
                        assert!(s.starts_with('M') && s.ends_with('Z') && !s.contains("NaN"));
                        for xy in numbers(&s).chunks(2) {
                            assert!((-4.0..=w + 4.0).contains(&xy[0]) && (-4.0..=h + 4.0).contains(&xy[1]), "{w}x{h} {xy:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn more_waves_appear_as_the_song_advances() {
        let visible = |p| LAYERS[2..].iter().filter(|&&l| height(p, l) > 1.5).count();
        assert_eq!([visible(0.09), visible(0.26), visible(0.47), visible(0.9)], [1, 2, 3, 4]);
        assert!(height(0.9, Layer::Second) > height(0.2, Layer::Second));
    }

    #[test]
    fn waves_travel_to_the_right() {
        let crest = |t| {
            let mut s = String::new();
            path_into(&mut s, 320.0, 32.0, 1.0, t, 1.0, 0.0, Layer::First, false);
            let n = numbers(&s);
            // Crista mais alta perto do meio da barra.
            n.chunks(2).filter(|p| (110.0..220.0).contains(&p[0])).min_by(|a, b| a[1].total_cmp(&b[1])).unwrap()[0]
        };
        let (a, b) = (crest(1.0), crest(1.4));
        assert!(b > a && b - a < 30.0, "{a} -> {b}");
    }

    #[test]
    fn pointer_and_head_agree() {
        for p in [0.0, 0.25, 0.8, 1.0] {
            assert!((progress_at(head_x(300.0, 28.0, p), 300.0, 28.0) - p).abs() < 1e-4);
        }
        assert_eq!(progress_at(-50.0, 300.0, 28.0), 0.0);
        assert_eq!(progress_at(900.0, 300.0, 28.0), 1.0);
    }

    #[test]
    fn degenerate_sizes_draw_nothing() {
        let mut s = String::from("lixo");
        path_into(&mut s, 0.0, 28.0, 0.5, 0.0, 1.0, 0.0, Layer::Core, false);
        assert!(s.is_empty());
        path_into(&mut s, 200.0, 28.0, f32::NAN, 0.0, 1.0, 0.0, Layer::Core, false);
        assert!(s.is_empty());
    }

    #[test]
    fn minimized_bar_has_waves_but_no_drop() {
        let mut s = String::new();
        let mut draw = |p: f32, layer| {
            path_into(&mut s, 320.0, 22.0, p, 5.0, 1.0, 1.0, layer, true);
            numbers(&s)
        };
        assert!(draw(0.8, Layer::Rim).is_empty());
        for p in [0.0, 0.004, 0.3, 1.0] {
            // O fio tem altura constante: nada que pareça um botão.
            let line = draw(p, Layer::Core);
            assert!(!line.is_empty());
        }
        for layer in [Layer::First, Layer::Second, Layer::Third, Layer::Fourth] {
            for xy in draw(0.9, layer).chunks(2) {
                assert!((0.0..=288.1).contains(&xy[0]) && (0.0..=17.2).contains(&xy[1]), "{xy:?}");
            }
        }
    }
}
