//! A small, self-contained set of pen-down polylines. No file references.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_BYTES: usize = 512 * 1024;
pub type Form = Vec<Vec<[u16; 2]>>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HandSamples {
    pub version: u8,
    pub name: String,
    pub license: String,
    pub glyphs: BTreeMap<char, Vec<Form>>,
}

impl HandSamples {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_BYTES {
            return Err(Error::new("upload_limit", "hand_samples"));
        }
        let pack: Self = serde_json::from_slice(bytes)
            .map_err(|_| Error::new("invalid_parameter", "hand_samples"))?;
        pack.validate()?;
        Ok(pack)
    }

    pub fn validate(&self) -> Result<()> {
        let invalid = || Error::new("invalid_parameter", "hand_samples");
        let mut points = 0;
        if self.version != 1
            || !(1..=300).contains(&self.glyphs.len())
            || [&self.name, &self.license].iter().any(|s| {
                s.trim().is_empty() || s.chars().count() > 96 || s.chars().any(char::is_control)
            })
        {
            return Err(invalid());
        }
        for (&c, forms) in &self.glyphs {
            if !matches!(c, '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{20000}'..='\u{323af}')
                || !(1..=8).contains(&forms.len())
            {
                return Err(invalid());
            }
            for form in forms {
                if !(1..=40).contains(&form.len()) {
                    return Err(invalid());
                }
                let mut count = 0;
                let mut length = 0u32;
                for stroke in form {
                    count += stroke.len();
                    if count > 512 || stroke.len() < 2 || stroke.iter().flatten().any(|v| *v > 1000)
                    {
                        return Err(invalid());
                    }
                    for pair in stroke.windows(2) {
                        length += u32::from(
                            pair[0][0].abs_diff(pair[1][0]) + pair[0][1].abs_diff(pair[1][1]),
                        );
                    }
                }
                points += count;
                if points > 32768 || !(60..=40000).contains(&length) {
                    return Err(invalid());
                }
            }
        }
        Ok(())
    }
}
#[test]
fn check_limits_before_drawing() {
    let mut pack = HandSamples {
        version: 1,
        name: "Demo".into(),
        license: "private".into(),
        glyphs: BTreeMap::from([('一', vec![vec![vec![[0, 0], [1000, 0]]]])]),
    };
    pack.validate().unwrap();
    for p in [
        vec![],
        vec![[1, 1]; 513],
        vec![[0, 0], [1001, 0]],
        vec![[0, 0], [1, 1]],
        vec![[0, 0], [1000, 1000]].repeat(40),
    ] {
        pack.glyphs.insert('一', vec![vec![p]]);
        assert!(pack.validate().is_err());
    }
    pack.glyphs.clear();
    pack.glyphs.insert('A', vec![vec![vec![[0, 0], [0, 200]]]]);
    assert!(pack.validate().is_err());
    assert!(HandSamples::parse(&vec![b' '; MAX_BYTES + 1]).is_err());
}
