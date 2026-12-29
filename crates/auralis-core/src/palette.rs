//! A paleta que muda junto com a faixa: extrai duas cores vivas da capa.

use crate::model::{Accent, Rgb};

/// Cores da marca, usadas sem música, sem capa ou com capa em preto e branco.
pub const BRAND: Accent = Accent { main: Rgb(0x2F, 0xE9, 0xCF), second: Rgb(0xB8, 0x5C, 0xFF) };

/// Extrai a paleta de pixels RGB (3 bytes) ou RGBA (4 bytes).
/// Devolve `None` para capas em preto e branco.
pub fn extract(pixels: &[u8], channels: usize) -> Option<Accent> {
    if channels < 3 {
        return None;
    }
    const BINS: usize = 24;
    let mut bins = [(0.0f32, [0.0f32; 3]); BINS];
    let mut count = 0.0f32;
    for px in pixels.chunks_exact(channels) {
        let rgb = [px[0], px[1], px[2]].map(|c| f32::from(c) / 255.0);
        let (h, s, v) = to_hsv(rgb);
        count += 1.0;
        // Cor viva pesa mais do que cor lavada ou escura.
        let weight = s * s * v;
        let bin = &mut bins[(h * BINS as f32) as usize % BINS];
        bin.0 += weight;
        for (sum, c) in bin.1.iter_mut().zip(rgb) {
            *sum += c * weight;
        }
    }
    let best = (0..BINS).max_by(|a, b| bins[*a].0.total_cmp(&bins[*b].0))?;
    if count == 0.0 || bins[best].0 / count < 0.004 {
        return None;
    }
    let distance = |a: usize, b: usize| a.abs_diff(b).min(BINS - a.abs_diff(b));
    let second = (0..BINS)
        .filter(|b| distance(*b, best) >= 2 && bins[*b].0 > bins[best].0 * 0.12)
        .max_by(|a, b| bins[*a].0.total_cmp(&bins[*b].0));

    let hsv = |i: usize| to_hsv(bins[i].1.map(|c| c / bins[i].0));
    let (h, s, _) = hsv(best);
    let main = readable(h, s);
    let second = match second {
        Some(i) => readable(hsv(i).0, hsv(i).1),
        None => readable((h + 0.07) % 1.0, s * 0.9),
    };
    Some(Accent { main, second })
}

/// Até 4 tons da capa, para as ondas da barra de tempo. Capa com poucas cores é
/// completada com versões mais claras e vizinhas das que existem. `None`: capa em
/// preto e branco (use `tones_from(BRAND)`). Mesma conta de `design-v4/tons.js`.
pub fn tones(pixels: &[u8], channels: usize) -> Option<[Rgb; 4]> {
    const BINS: usize = 24;
    if channels < 3 {
        return None;
    }
    let mut bins = [(0.0f32, [0.0f32; 3]); BINS];
    let mut count = 0.0f32;
    for px in pixels.chunks_exact(channels) {
        let rgb = [px[0], px[1], px[2]].map(|c| f32::from(c) / 255.0);
        let (h, s, v) = to_hsv(rgb);
        count += 1.0;
        let weight = s * s * v;
        let bin = &mut bins[(h * BINS as f32) as usize % BINS];
        bin.0 += weight;
        for (sum, c) in bin.1.iter_mut().zip(rgb) {
            *sum += c * weight;
        }
    }
    let mut order: [usize; BINS] = std::array::from_fn(|i| i);
    order.sort_by(|a, b| bins[*b].0.total_cmp(&bins[*a].0));
    let best = bins[order[0]].0;
    if count == 0.0 || best / count < 0.004 {
        return None;
    }
    let distance = |a: usize, b: usize| a.abs_diff(b).min(BINS - a.abs_diff(b));
    let mut chosen: Vec<usize> = Vec::with_capacity(4);
    for i in order {
        if chosen.len() < 4 && bins[i].0 > best * 0.05 && chosen.iter().all(|j| distance(i, *j) >= 2) {
            chosen.push(i);
        }
    }
    let colors: Vec<Rgb> = chosen
        .into_iter()
        .map(|i| {
            let (h, s, _) = to_hsv(bins[i].1.map(|c| c / bins[i].0));
            readable(h, s)
        })
        .collect();
    Some(complete(&colors))
}

/// Tons a partir de duas cores já conhecidas, enquanto a capa não foi lida.
pub fn tones_from(accent: Accent) -> [Rgb; 4] {
    complete(&[accent.main, accent.second])
}

fn complete(colors: &[Rgb]) -> [Rgb; 4] {
    let unit = |Rgb(r, g, b): Rgb| [r, g, b].map(|c| f32::from(c) / 255.0);
    let lighter = |c: Rgb, q: f32| {
        let [r, g, b] = unit(c).map(|v| ((v + (1.0 - v) * q) * 255.0).round() as u8);
        Rgb(r, g, b)
    };
    let first = colors[0];
    let (h, s, _) = to_hsv(unit(first));
    let second = colors.get(1).copied().unwrap_or(first);
    let extra = [lighter(first, 0.45), readable((h + 0.07) % 1.0, s), lighter(second, 0.65)];
    let mut all = colors.iter().copied().chain(extra);
    std::array::from_fn(|_| all.next().unwrap_or(first))
}

/// Contorno da gota: a mesma cor dela, bem mais escura no tema claro e quase branca no
/// escuro. Gota verde-clara ganha contorno verde-escuro. A conta é em OKLCH, em que mudar a
/// claridade não muda o matiz. Mesma conta de `.aro` em `design-v4/estilo.css`.
pub fn rim(Rgb(r, g, b): Rgb, dark: bool) -> Rgb {
    let [r, g, b] = [r, g, b].map(|c| {
        let c = f32::from(c) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    });
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    let (light, mut keep) = if dark { (0.95, 0.32) } else { (0.47, 0.85) };
    loop {
        let (a, b) = (a * keep, b * keep);
        let l = (light + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let m = (light - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let s = (light - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        let rgb = [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ];
        // Fora do que a tela mostra: menos saturação, mesmo matiz.
        if keep < 0.02 || rgb.iter().all(|c| (-0.002..=1.002).contains(c)) {
            let [r, g, b] = rgb.map(|c| {
                let c = c.clamp(0.0, 1.0);
                let c = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
                (c * 255.0).round() as u8
            });
            return Rgb(r, g, b);
        }
        keep *= 0.94;
    }
}

/// A cor da capa como texto ou ícone: clareia (tema escuro) ou escurece (tema claro)
/// até passar no contraste de leitura, 4,5:1 com folga. Mesma conta de `legivel` em
/// `design-v4/app.js`.
pub fn legible(Rgb(r, g, b): Rgb, dark: bool) -> Rgb {
    let (behind, toward) = if dark { ([48.0, 48.0, 52.0], [255.0, 255.0, 255.0]) } else { ([236.0, 237.0, 241.0], [16.0, 18.0, 24.0]) };
    let mut c = [r, g, b].map(f32::from);
    for _ in 0..24 {
        if contrast(c, behind) >= 4.8 {
            break;
        }
        for (v, to) in c.iter_mut().zip(toward) {
            *v += (to - *v) * 0.08;
        }
    }
    let [r, g, b] = c.map(|v| v.round() as u8);
    Rgb(r, g, b)
}

fn contrast(a: [f32; 3], b: [f32; 3]) -> f32 {
    let [a, b] = [a, b].map(|c| luminance(c.map(|v| v / 255.0)) + 0.05);
    a.max(b) / a.min(b)
}

/// Clara o bastante para texto escuro por cima e para aparecer no fundo escuro.
fn readable(h: f32, s: f32) -> Rgb {
    let s = s.clamp(0.45, 0.78);
    let mut v = 0.95;
    let mut rgb = from_hsv(h, s, v);
    let mut sat = s;
    // Azul e roxo puros são escuros para o olho: clareia até ter luminância mínima.
    while luminance(rgb) < 0.30 && sat > 0.2 {
        sat -= 0.05;
        v = 1.0;
        rgb = from_hsv(h, sat, v);
    }
    let [r, g, b] = rgb.map(|c| (c * 255.0).round() as u8);
    Rgb(r, g, b)
}

fn luminance(rgb: [f32; 3]) -> f32 {
    let [r, g, b] = rgb.map(|c| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn to_hsv([r, g, b]: [f32; 3]) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    if d <= f32::EPSILON {
        return (0.0, 0.0, max);
    }
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, d / max, max)
}

fn from_hsv(h: f32, s: f32, v: f32) -> [f32; 3] {
    [5.0, 3.0, 1.0].map(|n| {
        let k = (n + h * 6.0) % 6.0;
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_vivid_color() {
        // capa quase toda preta com um pouco de laranja
        let mut px = vec![10u8; 900];
        for _ in 0..60 {
            px.extend([240, 110, 40]);
        }
        let Rgb(r, g, b) = extract(&px, 3).unwrap().main;
        assert!(r > g && g > b, "{r} {g} {b}");
    }

    #[test]
    fn grayscale_has_no_palette() {
        assert_eq!(extract(&[128; 300], 3), None);
        assert_eq!(extract(&[], 4), None);
    }

    #[test]
    fn dark_blue_becomes_readable() {
        let px: Vec<u8> = [0, 0, 120, 255].repeat(100);
        let Rgb(r, g, b) = extract(&px, 4).unwrap().main;
        assert!(luminance([r, g, b].map(|c| f32::from(c) / 255.0)) >= 0.29);
    }

    #[test]
    fn four_tones_from_a_colorful_cover() {
        // laranja, azul, verde e rosa em partes iguais
        let px: Vec<u8> = [[240u8, 110, 40], [40, 90, 230], [40, 200, 90], [230, 60, 160]].iter().flat_map(|c| c.repeat(50)).collect();
        let t = tones(&px, 3).unwrap();
        for (i, a) in t.iter().enumerate() {
            assert!(t[i + 1..].iter().all(|b| a != b), "{t:?}");
        }
    }

    #[test]
    fn single_color_cover_still_has_four_tones() {
        let t = tones(&[200u8, 40, 40].repeat(80), 3).unwrap();
        assert!(t[0] != t[1] && t[1] != t[2]);
        assert_eq!(tones(&[128; 300], 3), None);
        assert_eq!(tones(&[], 4), None);
    }

    #[test]
    fn cover_color_is_always_legible_as_text() {
        let steps = [0u8, 51, 102, 153, 204, 255];
        for r in steps {
            for g in steps {
                for b in steps {
                    for (dark, behind) in [(true, [48.0, 48.0, 52.0]), (false, [236.0, 237.0, 241.0])] {
                        let Rgb(x, y, z) = legible(Rgb(r, g, b), dark);
                        let ratio = contrast([x, y, z].map(f32::from), behind);
                        assert!(ratio >= 4.5, "{r} {g} {b} escuro={dark}: {ratio}");
                    }
                }
            }
        }
        // Cor que já se lê bem não muda.
        assert_eq!(legible(BRAND.main, true), BRAND.main);
    }

    #[test]
    fn hsv_roundtrip() {
        for c in [[1.0, 0.5, 0.2], [0.1, 0.9, 0.4], [0.3, 0.2, 0.8]] {
            let (h, s, v) = to_hsv(c);
            for (a, b) in from_hsv(h, s, v).iter().zip(c) {
                assert!((a - b).abs() < 0.01);
            }
        }
    }

    #[test]
    fn rim_keeps_the_hue_and_stands_out() {
        for c in [Rgb(52, 211, 153), Rgb(255, 122, 89), Rgb(77, 200, 242), Rgb(251, 191, 36), Rgb(167, 139, 250), Rgb(244, 114, 182)] {
            let unit = |Rgb(r, g, b): Rgb| [r, g, b].map(|c| f32::from(c) / 255.0);
            let (light, dark) = (rim(c, false), rim(c, true));
            let turn = (to_hsv(unit(c)).0 - to_hsv(unit(light)).0).abs();
            assert!(turn.min(1.0 - turn) < 0.06, "{c:?} -> {light:?}");
            assert!((luminance(unit(c)) + 0.05) / (luminance(unit(light)) + 0.05) > 2.0, "{c:?} -> {light:?}");
            assert!(luminance(unit(light)) > 0.03, "não pode virar preto: {light:?}");
            assert!(luminance(unit(dark)) > 0.75, "{c:?} -> {dark:?}");
        }
    }
}
