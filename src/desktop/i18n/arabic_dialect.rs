//! TinyASR Arabic's Dialect row and its dialects, kept beside
//! [`super::TRANSLATIONS`] so the main tables stay under the source cap.
//!
//! Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.

#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Dialect", ["Dialekt", "方言", "方言", "Dialekt", "Dialecto", "Діалект"]),
    ("Egyptian", ["Egipski", "埃及", "エジプト", "Ägyptisch", "Egipcio", "Єгипетський"]),
    ("Standard Arabic", ["Standardowy arabski", "标准阿拉伯语", "標準アラビア語", "Hocharabisch", "Árabe estándar", "Літературна арабська"]),
    ("Levantine", ["Lewantyński", "黎凡特", "レバント", "Levantinisch", "Levantino", "Левантійський"]),
    ("Gulf", ["Zatoki Perskiej", "海湾", "湾岸", "Golfarabisch", "Del Golfo", "Затоки"]),
    ("Iraqi", ["Iracki", "伊拉克", "イラク", "Irakisch", "Iraquí", "Іракський"]),
    ("Moroccan", ["Marokański", "摩洛哥", "モロッコ", "Marokkanisch", "Marroquí", "Марокканський"]),
    ("Algerian", ["Algierski", "阿尔及利亚", "アルジェリア", "Algerisch", "Argelino", "Алжирський"]),
    ("Tunisian", ["Tunezyjski", "突尼斯", "チュニジア", "Tunesisch", "Tunecino", "Туніський"]),
    ("Libyan", ["Libijski", "利比亚", "リビア", "Libysch", "Libio", "Лівійський"]),
    ("Sudanese", ["Sudański", "苏丹", "スーダン", "Sudanesisch", "Sudanés", "Суданський"]),
    ("Yemeni", ["Jemeński", "也门", "イエメン", "Jemenitisch", "Yemení", "Єменський"]),
    ("Mauritanian", ["Mauretański", "毛里塔尼亚", "モーリタニア", "Mauretanisch", "Mauritano", "Мавританський"]),
    ("The Arabic dialect TinyASR Arabic listens for", ["Dialekt arabski, którego nasłuchuje TinyASR Arabic", "TinyASR Arabic 识别的阿拉伯语方言", "TinyASR Arabic が聞き取るアラビア語の方言", "Der arabische Dialekt, den TinyASR Arabic erwartet", "El dialecto árabe que espera TinyASR Arabic", "Арабський діалект, який розпізнає TinyASR Arabic"]),
];

pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Dialect", "Dialecte"),
    ("Egyptian", "Égyptien"),
    ("Standard Arabic", "Arabe standard"),
    ("Levantine", "Levantin"),
    ("Gulf", "Du Golfe"),
    ("Iraqi", "Irakien"),
    ("Moroccan", "Marocain"),
    ("Algerian", "Algérien"),
    ("Tunisian", "Tunisien"),
    ("Libyan", "Libyen"),
    ("Sudanese", "Soudanais"),
    ("Yemeni", "Yéménite"),
    ("Mauritanian", "Mauritanien"),
    (
        "The Arabic dialect TinyASR Arabic listens for",
        "Le dialecte arabe que TinyASR Arabic reconnaît",
    ),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Dialect", "Dialeto"),
    ("Egyptian", "Egípcio"),
    ("Standard Arabic", "Árabe padrão"),
    ("Levantine", "Levantino"),
    ("Gulf", "Do Golfo"),
    ("Iraqi", "Iraquiano"),
    ("Moroccan", "Marroquino"),
    ("Algerian", "Argelino"),
    ("Tunisian", "Tunisiano"),
    ("Libyan", "Líbio"),
    ("Sudanese", "Sudanês"),
    ("Yemeni", "Iemenita"),
    ("Mauritanian", "Mauritano"),
    (
        "The Arabic dialect TinyASR Arabic listens for",
        "O dialeto árabe que o TinyASR Arabic reconhece",
    ),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Dialect", "Диалект"),
    ("Egyptian", "Египетский"),
    ("Standard Arabic", "Литературный арабский"),
    ("Levantine", "Левантийский"),
    ("Gulf", "Персидского залива"),
    ("Iraqi", "Иракский"),
    ("Moroccan", "Марокканский"),
    ("Algerian", "Алжирский"),
    ("Tunisian", "Тунисский"),
    ("Libyan", "Ливийский"),
    ("Sudanese", "Суданский"),
    ("Yemeni", "Йеменский"),
    ("Mauritanian", "Мавританский"),
    (
        "The Arabic dialect TinyASR Arabic listens for",
        "Арабский диалект, который распознаёт TinyASR Arabic",
    ),
];

pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Dialect", "Nyelvjárás"),
    ("Egyptian", "Egyiptomi"),
    ("Standard Arabic", "Irodalmi arab"),
    ("Levantine", "Levantei"),
    ("Gulf", "Öböl menti"),
    ("Iraqi", "Iraki"),
    ("Moroccan", "Marokkói"),
    ("Algerian", "Algériai"),
    ("Tunisian", "Tunéziai"),
    ("Libyan", "Líbiai"),
    ("Sudanese", "Szudáni"),
    ("Yemeni", "Jemeni"),
    ("Mauritanian", "Mauritániai"),
    (
        "The Arabic dialect TinyASR Arabic listens for",
        "Az arab nyelvjárás, amelyet a TinyASR Arabic felismer",
    ),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Dialect", "Lehçe"),
    ("Egyptian", "Mısır"),
    ("Standard Arabic", "Standart Arapça"),
    ("Levantine", "Levant"),
    ("Gulf", "Körfez"),
    ("Iraqi", "Irak"),
    ("Moroccan", "Fas"),
    ("Algerian", "Cezayir"),
    ("Tunisian", "Tunus"),
    ("Libyan", "Libya"),
    ("Sudanese", "Sudan"),
    ("Yemeni", "Yemen"),
    ("Mauritanian", "Moritanya"),
    (
        "The Arabic dialect TinyASR Arabic listens for",
        "TinyASR Arabic'in dinlediği Arapça lehçesi",
    ),
];
