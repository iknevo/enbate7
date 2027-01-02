//! Annotate Auto-send rules and redesigned finished-capsule strings, kept
//! beside [`super::TRANSLATIONS`] and the French, Portuguese, Russian, and
//! Hungarian tables so those stay under the source cap.
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Auto-send rules", ["Reguły automatycznego wysyłania", "自动发送规则", "自動送信ルール", "Regeln zum automatischen Senden", "Reglas de envío automático", "Правила автонадсилання"]),
    ("Send matching annotations automatically", ["Wysyłaj pasujące adnotacje automatycznie", "自动发送匹配的标注", "一致する注釈を自動で送信", "Passende Annotationen automatisch senden", "Enviar anotaciones coincidentes automáticamente", "Надсилати відповідні анотації автоматично"]),
    ("App", ["Aplikacja", "应用", "アプリ", "App", "App", "Програма"]),
    ("Address", ["Adres", "地址", "アドレス", "Adresse", "Dirección", "Адреса"]),
    ("queued", ["w kolejce", "已排队", "送信待ち", "in Warteschlange", "en cola", "у черзі"]),
    ("No annotations yet.", ["Brak adnotacji.", "暂无标注。", "まだ注釈はありません。", "Noch keine Annotationen.", "Aún no hay anotaciones.", "Анотацій ще немає."]),
    ("Annotations from the last 30 days show here.", ["Tutaj pojawiają się adnotacje z ostatnich 30 dni.", "最近 30 天的标注会显示在这里。", "過去 30 日間の注釈がここに表示されます。", "Annotationen der letzten 30 Tage werden hier angezeigt.", "Las anotaciones de los últimos 30 días aparecen aquí.", "Тут відображаються анотації за останні 30 днів."]),
    ("No annotations match.", ["Brak pasujących adnotacji.", "没有匹配的标注。", "一致する注釈はありません。", "Keine passenden Annotationen.", "Ninguna anotación coincide.", "Немає відповідних анотацій."]),
    ("Search annotations", ["Szukaj adnotacji", "搜索标注", "注釈を検索", "Annotationen durchsuchen", "Buscar anotaciones", "Пошук анотацій"]),
    ("Stop annotating", ["Zatrzymaj adnotowanie", "停止标注", "注釈を停止", "Annotieren stoppen", "Detener anotación", "Зупинити анотування"]),
];

#[rustfmt::skip]
pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Auto-send rules", "Règles d’envoi automatique"),
    ("Send matching annotations automatically", "Envoyer automatiquement les annotations correspondantes"),
    ("App", "App"),
    ("Address", "Adresse"),
    ("queued", "en file"),
    ("No annotations yet.", "Aucune annotation pour le moment."),
    ("Annotations from the last 30 days show here.", "Les annotations des 30 derniers jours apparaissent ici."),
    ("No annotations match.", "Aucune annotation ne correspond."),
    ("Search annotations", "Rechercher dans les annotations"),
    ("Stop annotating", "Arrêter l’annotation"),
];

#[rustfmt::skip]
pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Auto-send rules", "Regras de envio automático"),
    ("Send matching annotations automatically", "Enviar anotações correspondentes automaticamente"),
    ("App", "App"),
    ("Address", "Endereço"),
    ("queued", "na fila"),
    ("No annotations yet.", "Nenhuma anotação ainda."),
    ("Annotations from the last 30 days show here.", "Anotações dos últimos 30 dias aparecem aqui."),
    ("No annotations match.", "Nenhuma anotação corresponde."),
    ("Search annotations", "Pesquisar anotações"),
    ("Stop annotating", "Parar de anotar"),
];

#[rustfmt::skip]
pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Auto-send rules", "Правила автоотправки"),
    ("Send matching annotations automatically", "Автоматически отправлять подходящие аннотации"),
    ("App", "Приложение"),
    ("Address", "Адрес"),
    ("queued", "в очереди"),
    ("No annotations yet.", "Аннотаций пока нет."),
    ("Annotations from the last 30 days show here.", "Здесь отображаются аннотации за последние 30 дней."),
    ("No annotations match.", "Подходящих аннотаций нет."),
    ("Search annotations", "Поиск аннотаций"),
    ("Stop annotating", "Остановить аннотирование"),
];

/// Hungarian, for the strings above.
#[rustfmt::skip]
pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Auto-send rules", "Automatikus küldési szabályok"),
    ("Send matching annotations automatically", "Az illeszkedő jegyzetek automatikus küldése"),
    ("App", "Alkalmazás"),
    ("Address", "Cím"),
    ("queued", "sorban"),
    ("No annotations yet.", "Még nincsenek jegyzetek."),
    ("Annotations from the last 30 days show here.", "Az elmúlt 30 nap jegyzetei itt jelennek meg."),
    ("No annotations match.", "Nincs egyező jegyzet."),
    ("Search annotations", "Keresés a jegyzetek között"),
    ("Stop annotating", "Annotálás leállítása"),
];

#[rustfmt::skip]
pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Auto-send rules", "Otomatik gönderme kuralları"),
    ("Send matching annotations automatically", "Eşleşen notları otomatik gönder"),
    ("App", "Uygulama"),
    ("Address", "Adres"),
    ("queued", "sırada"),
    ("No annotations yet.", "Henüz not yok."),
    ("Annotations from the last 30 days show here.", "Son 30 günün notları burada görünür."),
    ("No annotations match.", "Eşleşen not yok."),
    ("Search annotations", "Notlarda ara"),
    ("Stop annotating", "Not eklemeyi durdur"),
];
