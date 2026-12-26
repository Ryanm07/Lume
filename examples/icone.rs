//! Desenha o ícone do Lume em arte/lume.png e arte/lume.ico.
use image::{Rgba, RgbaImage, imageops};
fn main() {
    let n = 1024f32;
    let rounded = |x: f32, y: f32, l: f32, t: f32, w: f32, h: f32, k: f32| {
        let dx = (l + k - x).max(x - (l + w - k)).max(0.);
        let dy = (t + k - y).max(y - (t + h - k)).max(0.);
        x >= l && x <= l + w && y >= t && y <= t + h && dx * dx + dy * dy <= k * k
    };
    let im = RgbaImage::from_fn(1024, 1024, |px, py| {
        let (x, y) = (px as f32, py as f32);
        if !rounded(x, y, 32., 32., n - 64., n - 64., 220.) {
            return Rgba([0; 4]);
        }
        for (i, h) in [0.42f32, 0.78, 1., 0.62, 0.34].iter().enumerate() {
            let hh = 600. * h;
            if rounded(x, y, 197. + i as f32 * 135., 512. - hh / 2., 90., hh, 45.) {
                let t = (y - 212.) / 600.;
                return Rgba([255, (206. - 74. * t) as u8, (128. - 74. * t) as u8, 255]);
            }
        }
        let d = ((x - 512.).powi(2) + (y - 420.).powi(2)).sqrt() / 620.;
        let k = (1. - d).max(0.);
        Rgba([(20. + 62. * k) as u8, (17. + 30. * k) as u8, (20. + 12. * k) as u8, 255])
    });
    let big = imageops::resize(&im, 256, 256, imageops::FilterType::Lanczos3);
    big.save("arte/lume.png").unwrap();
    // ICO com PNGs dentro, aceito desde o Windows Vista.
    let sizes = [16u32, 24, 32, 48, 64, 256];
    let pngs: Vec<Vec<u8>> = sizes
        .iter()
        .map(|s| {
            let mut c = std::io::Cursor::new(vec![]);
            imageops::resize(&im, *s, *s, imageops::FilterType::Lanczos3).write_to(&mut c, image::ImageFormat::Png).unwrap();
            c.into_inner()
        })
        .collect();
    let mut out = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut at = 6 + 16 * sizes.len() as u32;
    for (s, p) in sizes.iter().zip(&pngs) {
        let b = if *s == 256 { 0 } else { *s as u8 };
        out.extend([b, b, 0, 0, 1, 0, 32, 0]);
        out.extend((p.len() as u32).to_le_bytes());
        out.extend(at.to_le_bytes());
        at += p.len() as u32
    }
    out.extend(pngs.concat());
    std::fs::write("arte/lume.ico", out).unwrap();
}
