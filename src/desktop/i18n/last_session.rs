//! Labs › Suggest the last session, Repeat the last send, and Arrow keys
//! pick a session.

#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Suggest the last session", ["Proponuj ostatnią sesję", "建议上次的会话", "前回のセッションを提案", "Letzte Sitzung vorschlagen", "Sugerir la última sesión", "Пропонувати останню сесію"]),
    ("Repeat the last send", ["Powtórz ostatnie wysłanie", "重复上次发送", "前回の送信を繰り返す", "Letztes Senden wiederholen", "Repetir el último envío", "Повторити останнє надсилання"]),
];

pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Suggest the last session", "Suggérer la dernière session"),
    ("Repeat the last send", "Répéter le dernier envoi"),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Suggest the last session", "Sugerir a última sessão"),
    ("Repeat the last send", "Repetir o último envio"),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Suggest the last session", "Предлагать последнюю сессию"),
    ("Repeat the last send", "Повторять последнюю отправку"),
];

pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Suggest the last session", "Az utolsó munkamenet javaslása"),
    ("Repeat the last send", "Az utolsó küldés ismétlése"),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Suggest the last session", "Son oturumu öner"),
    ("Repeat the last send", "Son gönderimi tekrarla"),
];
