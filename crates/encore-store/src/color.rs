use std::path::Path;

pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn linear_to_srgb(c: f32) -> f32 {
    let c = c.max(0.0);
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

pub fn srgb_to_oklab(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let lr = srgb_to_linear(r);
    let lg = srgb_to_linear(g);
    let lb = srgb_to_linear(b);

    let l = 0.412_221_46 * lr + 0.536_332_55 * lg + 0.051_445_995 * lb;
    let m = 0.211_903_5 * lr + 0.680_699_5 * lg + 0.107_396_96 * lb;
    let s = 0.088_302_46 * lr + 0.281_718_85 * lg + 0.629_978_7 * lb;

    let l_ = l.cbrt();
    let m_ = m.cbrt();
    let s_ = s.cbrt();

    let l_out = 0.210_454_26 * l_ + 0.793_617_8 * m_ - 0.004_072_047 * s_;
    let a_out = 1.977_998_5 * l_ - 2.428_592_2 * m_ + 0.450_593_7 * s_;
    let b_out = 0.025_904_037 * l_ + 0.782_771_77 * m_ - 0.808_675_77 * s_;

    (l_out, a_out, b_out)
}

pub fn oklab_to_srgb(l: f32, a: f32, b: f32) -> (f32, f32, f32) {
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;

    let l_cubed = l_ * l_ * l_;
    let m_cubed = m_ * m_ * m_;
    let s_cubed = s_ * s_ * s_;

    let lr = 4.076_741_7 * l_cubed - 3.307_711_6 * m_cubed + 0.230_969_94 * s_cubed;
    let lg = -1.268_438 * l_cubed + 2.609_757_4 * m_cubed - 0.341_319_38 * s_cubed;
    let lb = -0.0041960863 * l_cubed - 0.703_418_6 * m_cubed + 1.707_614_7 * s_cubed;

    let r = linear_to_srgb(lr).clamp(0.0, 1.0);
    let g = linear_to_srgb(lg).clamp(0.0, 1.0);
    let b = linear_to_srgb(lb).clamp(0.0, 1.0);

    (r, g, b)
}

pub fn relative_luminance(r: f32, g: f32, b: f32) -> f32 {
    0.2126 * srgb_to_linear(r) + 0.7152 * srgb_to_linear(g) + 0.0722 * srgb_to_linear(b)
}

pub fn srgb_to_hex(r: f32, g: f32, b: f32) -> String {
    let ir = (r * 255.0).round().clamp(0.0, 255.0) as u8;
    let ig = (g * 255.0).round().clamp(0.0, 255.0) as u8;
    let ib = (b * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", ir, ig, ib)
}

#[derive(Clone, Copy, Debug)]
struct Cluster {
    l: f32,
    a: f32,
    b: f32,
    count: usize,
}

/// Compute the screen color from an image cover.
pub fn extract_screen_color_from_file(cover_path: &Path) -> Option<String> {
    let img = image::open(cover_path).ok()?;
    let resized = img.resize_exact(32, 32, image::imageops::FilterType::Triangle);
    let rgb = resized.to_rgb8();

    let total_pixels = 32 * 32;
    let mut pixels_oklab = Vec::with_capacity(total_pixels);
    let mut sum_l = 0.0;
    let mut sum_chroma = 0.0;
    let mut sum_a = 0.0;
    let mut sum_b = 0.0;

    for p in rgb.pixels() {
        let r = p[0] as f32 / 255.0;
        let g = p[1] as f32 / 255.0;
        let b = p[2] as f32 / 255.0;
        let (l, a, b_val) = srgb_to_oklab(r, g, b);
        let chroma = (a * a + b_val * b_val).sqrt();
        sum_l += l;
        sum_chroma += chroma;
        sum_a += a;
        sum_b += b_val;
        pixels_oklab.push((l, a, b_val));
    }

    if pixels_oklab.is_empty() {
        return None;
    }

    let avg_l = sum_l / total_pixels as f32;
    let avg_chroma = sum_chroma / total_pixels as f32;
    let avg_a = sum_a / total_pixels as f32;
    let avg_b = sum_b / total_pixels as f32;

    // K-means clustering with K=6
    const K: usize = 6;
    let mut centroids: [Cluster; K] = [Cluster {
        l: 0.0,
        a: 0.0,
        b: 0.0,
        count: 0,
    }; K];

    // Pick 6 initial centroids spread across pixel indices
    for (i, centroid) in centroids.iter_mut().enumerate() {
        let idx = (i * total_pixels) / K;
        let (l, a, b) = pixels_oklab[idx];
        *centroid = Cluster { l, a, b, count: 0 };
    }

    let mut assignments = vec![0usize; total_pixels];

    // 10 k-means iterations
    for _ in 0..10 {
        for c in &mut centroids {
            c.count = 0;
            c.l = 0.0;
            c.a = 0.0;
            c.b = 0.0;
        }

        for (idx, &(l, a, b)) in pixels_oklab.iter().enumerate() {
            let mut best_dist = f32::MAX;
            let mut best_c = 0;
            for (ci, c) in centroids.iter().enumerate() {
                let dl = l - c.l;
                let da = a - c.a;
                let db = b - c.b;
                let dist = dl * dl + da * da + db * db;
                if dist < best_dist {
                    best_dist = dist;
                    best_c = ci;
                }
            }
            assignments[idx] = best_c;
        }

        // Recompute centroids
        let mut sums = [(0.0f32, 0.0f32, 0.0f32, 0usize); K];
        for (idx, &(l, a, b)) in pixels_oklab.iter().enumerate() {
            let c = assignments[idx];
            sums[c].0 += l;
            sums[c].1 += a;
            sums[c].2 += b;
            sums[c].3 += 1;
        }

        for i in 0..K {
            let (sl, sa, sb, count) = sums[i];
            if count > 0 {
                centroids[i] = Cluster {
                    l: sl / count as f32,
                    a: sa / count as f32,
                    b: sb / count as f32,
                    count,
                };
            }
        }
    }

    // Step 2: Keep clusters with chroma >= 0.028, share >= 4%, lightness from 0.18 to 0.92
    let mut qualifying = Vec::new();
    for c in &centroids {
        if c.count == 0 {
            continue;
        }
        let share = c.count as f32 / total_pixels as f32;
        let chroma = (c.a * c.a + c.b * c.b).sqrt();
        if chroma >= 0.028 && share >= 0.04 && c.l >= 0.18 && c.l <= 0.92 {
            let score = share.powf(0.7) * chroma;
            qualifying.push((*c, chroma, score));
        }
    }

    if !qualifying.is_empty() {
        // Step 3: Pick highest score
        qualifying.sort_by(|x, y| y.2.partial_cmp(&x.2).unwrap_or(std::cmp::Ordering::Equal));
        let (best_cluster, chroma, _) = qualifying[0];

        // Step 4: Keep cluster's hue. Raise chroma only up to 0.07 and at most x1.6.
        let hue = best_cluster.b.atan2(best_cluster.a);
        let raised_chroma = (chroma * 1.6).min(0.07).max(chroma);
        let mut target_l = best_cluster.l.clamp(0.34, 0.56);

        // Lower target_l until text at 80% white reaches at least 4.6:1 contrast ratio
        // Text at 80% white: sRGB 0.8 luminance is ~0.6038
        let y_text = 0.6038;
        loop {
            let a_val = raised_chroma * hue.cos();
            let b_val = raised_chroma * hue.sin();
            let (r, g, b) = oklab_to_srgb(target_l, a_val, b_val);
            let y_bg = relative_luminance(r, g, b);
            let contrast = (y_text + 0.05) / (y_bg + 0.05);
            if contrast >= 4.6 || target_l <= 0.18 {
                return Some(srgb_to_hex(r, g, b));
            }
            target_l -= 0.01;
        }
    } else {
        // Step 5: Covers with no qualifying cluster (black-and-white or near gray)
        // Lightness 0.72 x average, clamped to 0.30-0.42, chroma at most 0.018.
        let target_l = (0.72 * avg_l).clamp(0.30, 0.42);
        let target_chroma = avg_chroma.min(0.018);
        let hue = avg_b.atan2(avg_a);
        let a_val = target_chroma * hue.cos();
        let b_val = target_chroma * hue.sin();
        let (r, g, b) = oklab_to_srgb(target_l, a_val, b_val);
        Some(srgb_to_hex(r, g, b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_oklab_roundtrip() {
        let (r, g, b) = (0.8, 0.2, 0.4);
        let (l, a, b_val) = srgb_to_oklab(r, g, b);
        let (r2, g2, b2) = oklab_to_srgb(l, a, b_val);
        assert!((r - r2).abs() < 0.01);
        assert!((g - g2).abs() < 0.01);
        assert!((b - b2).abs() < 0.01);
    }

    #[test]
    fn test_screen_color_colored_bw_and_none() {
        let dir = tempfile::tempdir().unwrap();

        // 1. Colored cover (vivid red) gives its own reddish hue
        let red_path = dir.path().join("red.png");
        let red_img = image::RgbImage::from_pixel(32, 32, image::Rgb([220, 20, 20]));
        red_img.save(&red_path).unwrap();

        let red_hex = extract_screen_color_from_file(&red_path).expect("red screen color");
        assert!(red_hex.starts_with('#'));
        let r = u8::from_str_radix(&red_hex[1..3], 16).unwrap();
        let g = u8::from_str_radix(&red_hex[3..5], 16).unwrap();
        let b = u8::from_str_radix(&red_hex[5..7], 16).unwrap();
        assert!(
            r > g && r > b,
            "Red cover must give reddish hue, got {}",
            red_hex
        );

        // 2. Colored cover (vivid blue) gives its own bluish hue
        let blue_path = dir.path().join("blue.png");
        let blue_img = image::RgbImage::from_pixel(32, 32, image::Rgb([20, 50, 220]));
        blue_img.save(&blue_path).unwrap();

        let blue_hex = extract_screen_color_from_file(&blue_path).expect("blue screen color");
        let r = u8::from_str_radix(&blue_hex[1..3], 16).unwrap();
        let g = u8::from_str_radix(&blue_hex[3..5], 16).unwrap();
        let b = u8::from_str_radix(&blue_hex[5..7], 16).unwrap();
        assert!(
            b > r && b > g,
            "Blue cover must give bluish hue, got {}",
            blue_hex
        );

        // 3. Black-and-white / grayscale cover gives neutral charcoal
        let bw_path = dir.path().join("bw.png");
        let bw_img = image::RgbImage::from_pixel(32, 32, image::Rgb([128, 128, 128]));
        bw_img.save(&bw_path).unwrap();

        let bw_hex = extract_screen_color_from_file(&bw_path).expect("bw screen color");
        let r = u8::from_str_radix(&bw_hex[1..3], 16).unwrap() as i32;
        let g = u8::from_str_radix(&bw_hex[3..5], 16).unwrap() as i32;
        let b = u8::from_str_radix(&bw_hex[5..7], 16).unwrap() as i32;
        assert!(
            (r - g).abs() <= 5 && (g - b).abs() <= 5,
            "B&W cover must yield neutral charcoal, got {}",
            bw_hex
        );

        // 4. Song without a cover gives None
        let missing_path = Path::new("/path/that/does/not/exist/cover.png");
        assert_eq!(extract_screen_color_from_file(missing_path), None);
    }
}
