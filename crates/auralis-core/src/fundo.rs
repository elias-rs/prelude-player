//! O fundo vivo: as ondas da barra de tempo, enormes e desfocadas, atrás da capa.
//!
//! Pinta uma imagem minúscula (48 x 72). Quem mostra amplia com suavização, e a
//! ampliação já é o desfoque: não precisa de efeito na placa de vídeo.
//! Mesma conta de `design-v3/ondas.js`.

use std::f32::consts::TAU;

pub const WIDTH: usize = 48;
pub const HEIGHT: usize = 72;

type Rgb = [f32; 3];

struct Band {
    y: f32,
    amp: f32,
    turns: f32,
    /// Negativa: a onda anda da esquerda para a direita, como na barra de tempo.
    speed: f32,
    phase: f32,
    /// 0 = primeira cor da capa, 1 = segunda.
    color: usize,
    strength: f32,
    tail: f32,
}

#[allow(clippy::too_many_arguments)]
const fn band(y: f32, amp: f32, turns: f32, speed: f32, phase: f32, color: usize, strength: f32, tail: f32) -> Band {
    Band { y, amp, turns, speed, phase, color, strength, tail }
}

const DARK: [Band; 4] = [
    band(0.20, 0.070, 0.80, -0.030, 0.0, 1, 0.60, 0.30),
    band(0.34, 0.090, 0.62, -0.022, 1.7, 0, 0.68, 0.26),
    band(0.50, 0.075, 0.95, -0.036, 3.1, 1, 0.50, 0.20),
    band(0.63, 0.060, 0.70, -0.026, 4.6, 0, 0.46, 0.22),
];
const LIGHT: [Band; 4] = [
    band(0.16, 0.060, 0.70, -0.024, 0.6, 0, 0.62, 0.34),
    band(0.33, 0.085, 0.55, -0.018, 2.3, 1, 0.52, 0.30),
    band(0.50, 0.070, 0.85, -0.028, 3.9, 0, 0.44, 0.24),
    band(0.66, 0.055, 0.62, -0.022, 5.2, 1, 0.34, 0.20),
];

fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

fn mix3(a: Rgb, b: Rgb, k: f32) -> Rgb {
    [mix(a[0], b[0], k), mix(a[1], b[1], k), mix(a[2], b[2], k)]
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Pinta RGBA em `px`. `seconds` só anda enquanto a música toca. As cores já
/// chegam misturadas entre uma faixa e outra, para a troca ser suave.
/// Não faz nada se `px` não tiver exatamente `WIDTH * HEIGHT * 4` bytes.
pub fn paint(px: &mut [u8], seconds: f32, c1: [u8; 3], c2: [u8; 3], dark: bool) {
    if px.len() != WIDTH * HEIGHT * 4 || !seconds.is_finite() {
        return;
    }
    let c1 = c1.map(f32::from);
    let c2 = c2.map(f32::from);
    let base: Rgb = if dark { [26.0, 28.0, 33.0] } else { [241.0, 242.0, 245.0] };
    let top = mix3(base, c1, if dark { 0.20 } else { 0.24 });
    // No escuro a onda é luz sobre o escuro; no claro é tinta diluída em branco.
    let (toward, by) = if dark { ([20.0; 3], 0.30) } else { ([255.0; 3], 0.34) };
    let colors = [mix3(c1, toward, by), mix3(c2, toward, by)];
    let bands = if dark { &DARK } else { &LIGHT };

    for x in 0..WIDTH {
        let u = x as f32 / (WIDTH - 1) as f32;
        let crest = [0, 1, 2, 3].map(|k| {
            let b: &Band = &bands[k];
            b.y + b.amp
                * ((TAU * (b.turns * u + b.speed * seconds) + b.phase).sin() * 0.62
                    + (TAU * (b.turns * 1.9 * u + b.speed * 1.7 * seconds) + b.phase * 1.7).sin() * 0.38)
        });
        for y in 0..HEIGHT {
            let v = y as f32 / (HEIGHT - 1) as f32;
            let mut c = mix3(top, base, v);
            for (b, &line) in bands.iter().zip(&crest) {
                // No escuro a cauda escorre para baixo da crista; no claro ela sobe, como névoa.
                let d = if dark { v - line } else { line - v };
                let fade = if d < 0.0 { (-(d / 0.035).powi(2)).exp() } else { (-d / b.tail * 1.9).exp() };
                c = mix3(c, colors[b.color], b.strength * fade * 0.62);
                // Fio de luz na crista.
                c = mix3(c, [255.0; 3], (-(d / 0.022).powi(2)).exp() * if dark { 0.10 } else { 0.42 });
            }
            // A parte de baixo se acalma para textos e botões ficarem legíveis.
            c = mix3(c, base, smooth(0.42, 0.74, v) * if dark { 0.86 } else { 0.72 });
            let i = (y * WIDTH + x) * 4;
            for (out, value) in px[i..i + 3].iter_mut().zip(c) {
                *out = value.round() as u8;
            }
            px[i + 3] = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COVERS: [([u8; 3], [u8; 3]); 5] = [
        ([255, 122, 89], [255, 179, 107]),
        ([76, 201, 240], [91, 124, 250]),
        ([251, 191, 36], [249, 115, 22]),
        ([255, 255, 255], [255, 255, 255]),
        ([0, 0, 0], [10, 10, 10]),
    ];

    fn light(c: [u8; 3]) -> f32 {
        let l = c.map(|v| {
            let v = f32::from(v) / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2]
    }

    fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Título, tempos e botões ficam do meio para baixo: o texto secundário
    /// precisa passar em 4,5:1 ali, com qualquer capa e em qualquer momento.
    #[test]
    fn text_stays_readable_over_any_cover() {
        let mut px = vec![0; WIDTH * HEIGHT * 4];
        for (c1, c2) in COVERS {
            for (dark, text) in [(true, [178, 183, 194]), (false, [83, 89, 102])] {
                for step in 0..60 {
                    paint(&mut px, step as f32 * 3.7, c1, c2, dark);
                    for p in px[WIDTH * 4 * (HEIGHT * 68 / 100)..].chunks(4) {
                        let c = contrast([p[0], p[1], p[2]], text);
                        assert!(c >= 4.5, "{c:.2} com {c1:?} escuro={dark}");
                    }
                }
            }
        }
    }

    #[test]
    fn moves_and_ignores_bad_input() {
        let (mut a, mut b) = (vec![0; WIDTH * HEIGHT * 4], vec![0; WIDTH * HEIGHT * 4]);
        paint(&mut a, 0.0, COVERS[0].0, COVERS[0].1, true);
        paint(&mut b, 5.0, COVERS[0].0, COVERS[0].1, true);
        assert_ne!(a, b);
        let mut small = vec![7; 10];
        paint(&mut small, 0.0, COVERS[0].0, COVERS[0].1, true);
        assert_eq!(small, vec![7; 10]);
        let before = a.clone();
        paint(&mut a, f32::NAN, COVERS[0].0, COVERS[0].1, true);
        assert_eq!(a, before);
    }
}
