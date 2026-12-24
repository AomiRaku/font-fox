// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 依据字形覆盖判断字体支持的语言。

use ttf_parser::cmap::Subtable;
use ttf_parser::Face;

/// 一种语言的判定条件：`variants` 中任一组必需字符全部被 cmap 覆盖即算支持。
struct Lang {
    name: &'static str,
    variants: &'static [&'static str],
}

/// 表里顺序即展示顺序：先 CJK，再西欧，再其他。
const LANGS: &[Lang] = &[
    Lang {
        name: "中文",
        // 简体与繁体各给一组高频字：覆盖任一组即视为中文字体，避免纯繁体字体被误判为英语
        variants: &[
            "的一是不了在人有我他这个们中来上大为和国地到以说时要就出会可也你对生能而子那得于着下自之年过发后作里用道行所然家种事成方多经去法学如都同现当",
            "的一是不了在人有我他這個們中來上大為和國地到以說時要就出會可也你對生能而子那得於著下自之年過發後作裡用道行所然家種事成方多經去法學如都同現當",
        ],
    },
    Lang {
        name: "日文",
        variants: &["あいうえおかきくけこアイウエオ日本語"],
    },
    Lang {
        name: "韩文",
        variants: &["가나다라마바사아자차카타파하한국어"],
    },
    Lang { name: "英语", variants: &["AEIOUaeiou"] },
    Lang { name: "德语", variants: &["äöüßÄÖÜ"] },
    Lang { name: "法语", variants: &["àâçéèêëîïôùûüœ"] },
    Lang { name: "西班牙语", variants: &["ñáéíóúü¿¡"] },
    Lang { name: "葡萄牙语", variants: &["ãõáâêôçà"] },
    Lang { name: "意大利语", variants: &["àèéìîòóù"] },
    Lang { name: "荷兰语", variants: &["ĳĲéë"] },
    Lang { name: "瑞典语", variants: &["åäöÅÄÖ"] },
    Lang { name: "挪威语", variants: &["åæøÅÆØ"] },
    Lang { name: "丹麦语", variants: &["æøåÆØÅ"] },
    Lang { name: "芬兰语", variants: &["äöÄÖ"] },
    Lang { name: "波兰语", variants: &["ąćęłńóśźżĄĆĘŁŃÓŚŹŻ"] },
    Lang {
        name: "捷克语",
        variants: &["ěščřžýáíéůúňťďĚŠČŘŽÝÁÍÉ"],
    },
    Lang {
        name: "匈牙利语",
        variants: &["áéíóöőúüűÁÉÍÓÖŐÚÜŰ"],
    },
    Lang {
        name: "罗马尼亚语",
        variants: &["ăâîșțĂÂÎȘȚ"],
    },
    Lang {
        name: "土耳其语",
        variants: &["çğıöşüÇĞİÖŞÜ"],
    },
    Lang {
        name: "越南语",
        variants: &["ăâđêôơưáàảãạấầẩẫậắằẳẵặéèẻẽẹếềểễệ"],
    },
    Lang {
        name: "俄语",
        variants: &["абвгдеёжзийклмнопрстуфхцчшщъыьэюя"],
    },
    Lang { name: "乌克兰语", variants: &["іїєґІЇЄҐ"] },
    Lang {
        name: "希腊语",
        variants: &["αβγδεζηθικλμνξοπρστυφχψω"],
    },
    Lang {
        name: "希伯来语",
        variants: &["אבגדהוזחטיכלמנסעפצקרשת"],
    },
    Lang {
        name: "阿拉伯语",
        variants: &["ابتثجحخدذرزسشصضطظعغفقكلمنهوي"],
    },
    Lang { name: "波斯语", variants: &["پچژگ"] },
    Lang {
        name: "印地语",
        variants: &["अआइईउऊएऐओऔकखगघङ"],
    },
    Lang {
        name: "泰语",
        variants: &["กขคงจฉชซญดตถทธนบปผพฟภมยรลวศสหอฮ"],
    },
];

/// 返回字体覆盖到的语言（按 `LANGS` 顺序）。没有 cmap 时返回空。
pub fn detect(face: &Face) -> Vec<&'static str> {
    let Some(cmap) = face.tables().cmap else {
        return Vec::new();
    };
    let subtables: Vec<Subtable> = cmap
        .subtables
        .into_iter()
        .filter(|table| table.is_unicode())
        .collect();
    if subtables.is_empty() {
        return Vec::new();
    }
    let has = |c: char| {
        subtables
            .iter()
            .any(|table| table.glyph_index(c as u32).is_some())
    };

    LANGS
        .iter()
        .filter(|lang| {
            lang.variants.iter().any(|chars| {
                let mut needed: Vec<char> = chars.chars().collect();
                needed.sort_unstable();
                needed.dedup();
                needed.iter().all(|c| has(*c))
            })
        })
        .map(|lang| lang.name)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_sane() {
        assert!(LANGS.len() >= 20, "语言表太小");
        for lang in LANGS {
            assert!(!lang.variants.is_empty(), "{} 没有必需字符集", lang.name);
            for chars in lang.variants {
                assert!(!chars.is_empty(), "{} 包含空字符集", lang.name);
            }
        }
    }

    #[test]
    fn detects_real_system_font() {
        let path = std::path::Path::new(r"C:\Windows\Fonts\segoeui.ttf");
        if !path.exists() {
            return;
        }
        let data = std::fs::read(path).unwrap();
        let face = Face::parse(&data, 0).unwrap();
        let langs = detect(&face);
        assert!(
            langs.contains(&"英语"),
            "Segoe UI 应支持英语，实际 {langs:?}"
        );
        assert!(
            langs.contains(&"德语"),
            "Segoe UI 应支持德语，实际 {langs:?}"
        );
        assert!(
            !langs.contains(&"泰语"),
            "Segoe UI 不含泰文，实际 {langs:?}"
        );
    }
}
