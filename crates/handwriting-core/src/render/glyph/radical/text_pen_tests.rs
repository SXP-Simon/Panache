use super::*;
use crate::{FontBook, Parameters, fonts::LatinFont};
use std::path::PathBuf;

fn book(name: &str) -> FontBook {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../assets/font_assets/{name}.ttf"));
    FontBook::new(&std::fs::read(path).unwrap(), &[]).unwrap()
}

fn first_run(g: &Glyph, x: u32) -> f32 {
    (0..g.mask.height())
        .map(|y| f32::from(g.mask[(x, y)][0]) / 255.)
        .skip_while(|&ink| ink == 0.)
        .take_while(|&ink| ink > 0.)
        .sum()
}

// Width normal to the rightmost stroke, independently integrated from its
// rendered alpha area and the displacement of its centerline.
fn right_arm(g: &Glyph, from: u32, to: u32) -> f32 {
    let mut centers = Vec::new();
    let mut area = 0.;
    for y in from..=to {
        let right = (0..g.mask.width())
            .rfind(|&x| g.mask[(x, y)][0] > 8)
            .unwrap();
        let (width, moment) = (0..=right)
            .rev()
            .take_while(|&x| g.mask[(x, y)][0] > 0)
            .fold((0., 0.), |(s, m), x| {
                let alpha = f32::from(g.mask[(x, y)][0]) / 255.;
                (s + alpha, m + x as f32 * alpha)
            });
        centers.push(moment / width);
        area += width;
    }
    let dy = (to - from) as f32;
    let dx = centers.last().unwrap() - centers[0];
    area / centers.len() as f32 * dy / dy.hypot(dx)
}

#[test]
fn both_root_hands_use_local_text_weight_across_heights() {
    for name in ["李国夫手写体", "青叶手写体", "悠哉手写体", "霞鹜漫黑"] {
        let font = book(name);
        let mut gs = Glyphs::new(&font);
        for size in [18., 35., 46., 72.] {
            let nib = gs.root_pen(&[Node::Char('x')], size);
            if name == "李国夫手写体" && size >= 35. {
                let x = gs.glyph('x', size).unwrap();
                let h = x.mask.height();
                let text = right_arm(&x, h / 5, h / 3);
                assert!(
                    (nib.diameter - text).abs() < 0.22 * text + 0.12,
                    "{name}/{size}: x {text}, root {}",
                    nib.diameter
                );
            }
            for h in [size as i32, (size * 2.25) as i32] {
                let mut roofs = Vec::new();
                for variant in [None, Some(PenGesture::default())] {
                    gs.math_writing_style = if variant.is_none() {
                        MathWritingStyle::Neat
                    } else {
                        MathWritingStyle::Loose
                    };
                    let stem = gs.radical_stem(size, h, 100);
                    let root = gs
                        .radical_stroke(nib, 0, stem, -h..0, stem + 100, variant)
                        .unwrap();
                    let roof = first_run(&root, (stem + 70 - root.left) as u32);
                    let arm = right_arm(
                        &root,
                        (h / 5 - h - root.top) as u32,
                        (h * 2 / 5 - h - root.top) as u32,
                    );
                    assert!(
                        (roof - nib.diameter).abs() < 0.02 && (roof - arm).abs() < 0.15,
                        "{name}/{size}/{h}: arm {arm}, roof {roof}, text {}",
                        nib.diameter
                    );
                    roofs.push((roof, root.mask));
                }
                assert_eq!(roofs[0].0, roofs[1].0);
                assert_ne!(roofs[0].1, roofs[1].1);
            }
        }
    }
}

#[test]
fn root_pen_follows_the_face_and_scale_of_the_radicand() {
    let font = book("李国夫手写体");
    let size = 44.;
    for latin_digits in [false, true] {
        let settings = Parameters {
            latin_font: Some(LatinFont::ShadowsIntoLight),
            latin_font_scale: 145,
            latin_digits,
            ..Default::default()
        };
        let mut gs = Glyphs::with_parameters(&font, &settings).unwrap();
        let paper = super::super::circuit::text_pen_width(font.primary(), 96., 2.) * size / 96.;
        let latin = super::super::circuit::text_pen_width(
            settings.latin_font.unwrap().load().unwrap(),
            96.,
            2.,
        ) * (size * 1.45).round()
            / 96.;
        assert!((paper - latin).abs() > 0.1);
        for (body, expected) in [
            ("中", paper),
            ("x", latin),
            ("7", if latin_digits { latin } else { paper }),
            ("x+中", (paper + latin) * 0.5),
            ("⟦ matrix: x  y ; z  w ⟧", latin),
        ] {
            let root = Node::Radical(crate::text::parse(body), Vec::new());
            let g = gs.unit(&[root], size, 0).unwrap();
            let roof = first_run(&g, g.mask.width() * 2 / 3);
            assert!(
                (roof - expected).abs() < 0.02,
                "{body}: roof {roof}, text {expected}"
            );
        }
        let at_small_size = gs.root_pen(&crate::text::parse("x"), 22.).diameter;
        assert!((at_small_size / latin - 0.5).abs() < 0.02);
    }
}

#[test]
fn root_indices_keep_separate_ink_and_global_thickness_is_applied_after_composition() {
    use image::{GrayImage, Luma};
    use imageproc::region_labelling::{Connectivity, connected_components};
    let font = book("李国夫手写体");
    for style in [MathWritingStyle::Neat, MathWritingStyle::Loose] {
        let settings = Parameters {
            math_writing_style: style,
            ..Parameters::default()
        };
        let mut regular = Glyphs::with_parameters(&font, &settings).unwrap();
        let mut heavier = Glyphs::with_parameters(
            &font,
            &Parameters {
                ink_thickness: 0.5,
                ..settings
            },
        )
        .unwrap();
        for size in [18., 46.] {
            for sign in ['∛', '∜'] {
                let g = regular.unit(&[Node::Char(sign)], size, 0).unwrap();
                let mask = GrayImage::from_fn(g.mask.width(), g.mask.height(), |x, y| {
                    Luma([u8::from(g.mask[(x, y)][0] >= 96)])
                });
                let labels = connected_components(&mask, Connectivity::Eight, Luma([0]));
                assert!(
                    labels.iter().max().unwrap() >= &2,
                    "{style:?}/{sign}/{size}: index touched the root"
                );
            }
            let nested = crate::text::parse("∛(√((1)/(x)))");
            let a = regular.unit(&nested, size, 3).unwrap();
            let b = heavier.unit(&nested, size, 3).unwrap();
            assert_eq!(
                (a.top, a.left, a.advance, a.mask),
                (b.top, b.left, b.advance, b.mask)
            );
        }
    }
}
