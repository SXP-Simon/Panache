//! Fixed-input, fixed-seed actual-render evidence for formula handwriting changes.
//! Usage: formula_handwriting_evidence FONT_DIR OUTPUT_DIR VERSION [PROFILE] [SCENE]
use handwriting_core::{
    Cancellation, FontBook, LayoutStyle, Limits, MathWritingStyle, Parameters, RenderRequest,
    export, render,
    text::{self, Node},
};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, env, fs, path::PathBuf};

const SCENES: &[(&str, &str)] = &[
    (
        "radicals",
        "数学推导：分式与根式\n1. 短根号：√(2) + √(x) + ∛(8)\n2. 长根号：√(a²+b²+c²+d²+e²+f²)\n3. 嵌套根号：√(1+√(1+x²))\n4. 根号含分式：t=√((2s)/(a))\n5. 二次方程：x=(-b±√(b²-4ac))/(2a)\n6. 连分式：q=(1)/(1+(1)/(1+(1)/(2)))\n7. 分子分母均复杂：((a+b)/(c+d))/(√(x²+y²))\n8. 高次根：³√(x₁²+x₂²)，¹²√(a+b)\n9. 紧邻结构：√(x)√(y)+(1)/(2)(3)/(4)\n10. 作用范围：m/s^{2}，(m/s)^{2}，x_{n+1}^{2}\n11. 小脚标：x^{(a)/(b)}+y_{√(2)}\n结论：保留分式、根式与上下标的层次。",
    ),
    (
        "matrices",
        "线性代数作业：括号与二维结构\n1. A=⟦ bmatrix: 1  2 ; 3  4 ⟧，det A=-2\n2. x=⟦ pmatrix: x₁ ; x₂ ; x₃ ⟧\n3. det B=⟦ vmatrix: a  b ; c  d ⟧=ad-bc\n4. 范数：⟦ Vmatrix: x₁ ; x₂ ⟧=√(x₁²+x₂²)\n5. 方程组：⟦ cases: x+y=3  \"\" ; x-y=1  \"\" ⟧\n6. 分段函数：f(x)=⟦ cases: x²  \"x≥0\" ; -x  \"x<0\" ⟧\n7. 组合数：⟦ pmatrix: n ; k ⟧=(n!)/(k!(n-k)!)\n8. 高单元格：⟦ bmatrix: (a)/(b)  √(x²+1) ; x_{i}^{2}  (1)/(1+x) ⟧\n9. 分块矩阵：⟦ bmatrix: ⟦ pmatrix: a  0 ; 0  b ⟧  0 ; 0  I ⟧\n结论：括号应包围完整内容，组合数不出现分数线。",
    ),
    (
        "derivation",
        "理工科笔记：振动、概率与极限\n1. 振子方程：ẍ+2ζω₀ẋ+ω₀²x=0\nω₀=√((k)/(m))，T=(2π)/(ω₀)，v=(dx)/(dt)\n2. 能量守恒：E=(1)/(2)mv²+(1)/(2)kx²\n⟦ box: v=√((2E-kx²)/(m)) ⟧\n3. 向量关系：(AB)⃗+(BC)⃗=(AC)⃗，(xy)̂，x̄\n4. 均值：x̄=(1)/(n) ⟦ stack: ∑ ; above=n ; below=i=1 ⟧ xᵢ\n5. 定积分：⟦ stack: ∫ ; above=1 ; below=0 ⟧ x² dx=(1)/(3)\n6. 极限：⟦ stack: lim ; below=x→0 ⟧ (sin x)/(x)=1\n7. 条件转化：A ⟦ arrow: <=> ; above=可逆 ; below=同解 ⟧ B\n8. 概率：P(X=k)=⟦ pmatrix: n ; k ⟧ pᵏ(1-p)^{n-k}\n⟦ box[dashed]: 0≤P(X=k)≤1 ⟧\n⟦ box[double]: ⟦ stack: ∑ ; above=n ; below=k=0 ⟧ P(X=k)=1 ⟧\n检查：脚标、标注、边框与正文互不遮盖。",
    ),
];

fn node_counts(nodes: &[Node], counts: &mut BTreeMap<String, usize>) {
    for node in nodes {
        let key = match node {
            Node::Fraction(a, b) => {
                node_counts(a, counts);
                node_counts(b, counts);
                "fraction"
            }
            Node::Radical(a, b) => {
                node_counts(a, counts);
                node_counts(b, counts);
                "radical"
            }
            Node::Scripts { upper, lower } => {
                node_counts(upper, counts);
                node_counts(lower, counts);
                "scripts"
            }
            Node::Accent(body, _) => {
                node_counts(body, counts);
                "accent"
            }
            Node::Table(table) => {
                for row in &table.rows {
                    for cell in row {
                        node_counts(cell, counts);
                    }
                }
                *counts.entry(format!("table_{:?}", table.kind)).or_default() += 1;
                "table"
            }
            Node::Boxed { body, .. } => {
                node_counts(body, counts);
                "box"
            }
            Node::Cancel { body, .. } => {
                node_counts(body, counts);
                "cancel"
            }
            Node::Stack { base, above, below } => {
                node_counts(base, counts);
                node_counts(above, counts);
                node_counts(below, counts);
                "stack"
            }
            Node::Prescript { base, above, below } => {
                node_counts(base, counts);
                node_counts(above, counts);
                node_counts(below, counts);
                "prescript"
            }
            Node::HorizontalBrace { body, label, .. } => {
                node_counts(body, counts);
                node_counts(label, counts);
                "brace"
            }
            Node::Arrow(arrow) => {
                node_counts(&arrow.above, counts);
                node_counts(&arrow.below, counts);
                "arrow"
            }
            Node::Char('⟦' | '⟧') => {
                panic!("a structured formula fell back to literal protocol text")
            }
            _ => continue,
        };
        *counts.entry(key.into()).or_default() += 1;
    }
}

fn validate_scene(scene: &str, source: &str) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    node_counts(&text::parse(source), &mut counts);
    let minimum: &[(&str, usize)] = match scene {
        "radicals" => &[("fraction", 10), ("radical", 10), ("scripts", 10)],
        "matrices" => &[("table", 10), ("table_Cases", 2), ("table_Parentheses", 3)],
        "derivation" => &[
            ("stack", 4),
            ("box", 3),
            ("accent", 5),
            ("arrow", 1),
            ("table_Parentheses", 1),
        ],
        _ => unreachable!(),
    };
    for &(key, count) in minimum {
        assert!(
            counts.get(key).copied().unwrap_or(0) >= count,
            "{scene}: missing {key}, counts={counts:?}"
        );
    }
    counts
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    if !(3..=5).contains(&args.len()) {
        return Err(
            "usage: formula_handwriting_evidence FONT_DIR OUTPUT_DIR VERSION [PROFILE] [SCENE]"
                .into(),
        );
    }
    let font_dir = PathBuf::from(&args[0]);
    let output = PathBuf::from(&args[1]);
    fs::create_dir_all(&output)?;
    for &(scene, source) in SCENES {
        validate_scene(scene, source);
    }
    let profiles = [
        (
            "yunyan-neat-small",
            "云烟体.ttf",
            MathWritingStyle::Neat,
            32.,
        ),
        (
            "yunyan-loose-small",
            "云烟体.ttf",
            MathWritingStyle::Loose,
            32.,
        ),
        (
            "yunyan-neat-medium",
            "云烟体.ttf",
            MathWritingStyle::Neat,
            48.,
        ),
        (
            "yunyan-loose-medium",
            "云烟体.ttf",
            MathWritingStyle::Loose,
            48.,
        ),
        (
            "liguofu-neat-medium",
            "李国夫手写体.ttf",
            MathWritingStyle::Neat,
            48.,
        ),
        (
            "liguofu-loose-small",
            "李国夫手写体.ttf",
            MathWritingStyle::Loose,
            32.,
        ),
        (
            "wenkai-neat-small",
            "霞鹜文楷.ttf",
            MathWritingStyle::Neat,
            32.,
        ),
        (
            "wenkai-loose-medium",
            "霞鹜文楷.ttf",
            MathWritingStyle::Loose,
            48.,
        ),
    ];
    let mut records = Vec::new();
    for (profile, font, style, size) in profiles {
        if args.get(3).is_some_and(|filter| filter != profile) {
            continue;
        }
        let primary_bytes = fs::read(font_dir.join(font))?;
        let primary = FontBook::load(&primary_bytes)?;
        for &(scene, source) in SCENES {
            if args.get(4).is_some_and(|filter| filter != scene) {
                continue;
            }
            let directory = output.join(profile).join(scene);
            fs::create_dir_all(&directory)?;
            fs::write(directory.join("source.txt"), source)?;
            let mut fallbacks = Vec::new();
            let fonts = FontBook::with_text_fallbacks(primary.clone(), source, |name| {
                fallbacks.push(name.to_owned());
                let bytes = fs::read(font_dir.join(name))
                    .map_err(|e| handwriting_core::Error::new("font_read", e.to_string()))?;
                Ok(Some(FontBook::load(&bytes)?))
            })?;
            let params = Parameters {
                layout_style: LayoutStyle::Homework,
                math_writing_style: style,
                width: Some(1500),
                height: Some(2200),
                font_size: size,
                line_spacing: size * 2.6,
                word_spacing: 1.,
                left_margin: 65.,
                right_margin: 65.,
                top_margin: 45.,
                bottom_margin: 65.,
                underlined: false,
                font_size_sigma: 0.,
                word_spacing_sigma: 0.,
                line_spacing_sigma: 0.,
                perturb_x_sigma: 0.,
                perturb_y_sigma: 0.,
                perturb_theta_sigma: 0.,
                ink_depth_sigma: 0.,
                strikethrough_probability: 0.,
                preview: false,
                full_preview: true,
                seed: 20261210,
                ..Parameters::default()
            };
            let params_json = serde_json::to_value(&params)?;
            let request = RenderRequest {
                text: source.into(),
                params,
                fonts,
                background: None,
                extra_backgrounds: Vec::new(),
                limits: Limits::default(),
            };
            let mut pages = Vec::new();
            render(&request, &Cancellation::default(), |index, image| {
                let filename = format!("page-{}.png", index + 1);
                let png = export::png(&image)?;
                fs::write(directory.join(&filename), &png)
                    .map_err(|e| handwriting_core::Error::new("evidence_write", e.to_string()))?;
                let mut bounds = [image.width(), image.height(), 0, 0];
                let mut ink = 0usize;
                for (x, y, pixel) in image.enumerate_pixels() {
                    if pixel[0].min(pixel[1]).min(pixel[2]) < 128 {
                        bounds = [
                            bounds[0].min(x),
                            bounds[1].min(y),
                            bounds[2].max(x),
                            bounds[3].max(y),
                        ];
                        ink += 1;
                    }
                }
                pages.push(serde_json::json!({"file":filename,"sha256":format!("{:x}",Sha256::digest(&png)),"ink_pixels":ink,"ink_bounds":bounds}));
                Ok(())
            })?;
            let record = serde_json::json!({"profile":profile,"scene":scene,"version":args[2],
                "font":font,"font_sha256":format!("{:x}",Sha256::digest(&primary_bytes)),"fallbacks":fallbacks,
                "source_sha256":format!("{:x}",Sha256::digest(source.as_bytes())),"node_counts":validate_scene(scene,source),"parameters":params_json,"pages":pages});
            fs::write(
                directory.join("manifest.json"),
                serde_json::to_vec_pretty(&record)?,
            )?;
            println!("{profile}/{scene}: {} page(s)", pages.len());
            records.push(record);
        }
    }
    if records.is_empty() {
        return Err("no matching profile/scene".into());
    }
    fs::write(
        output.join("index.json"),
        serde_json::to_vec_pretty(&records)?,
    )?;
    Ok(())
}
