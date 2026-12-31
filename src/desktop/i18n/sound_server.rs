//! The Linux microphone note shown when ALSA's default device goes to a
//! sound card directly instead of the sound server (#3970).
//!
//! Not yet reviewed by native speakers, like their neighbouring tables.

const NOTE: &str = "Enbate7 is recording from another sound card, not this microphone. Install pipewire-alsa, then restart Enbate7.";

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    (NOTE, [
        "Enbate7 nagrywa z innej karty dźwiękowej, a nie z tego mikrofonu. Zainstaluj pipewire-alsa, a potem uruchom Enbate7 ponownie.",
        "Enbate7 正在从另一块声卡录音，而不是这个麦克风。请安装 pipewire-alsa，然后重新启动 Enbate7。",
        "Enbate7 はこのマイクではなく、別のサウンドカードから録音しています。pipewire-alsa をインストールしてから Enbate7 を再起動してください。",
        "Enbate7 nimmt von einer anderen Soundkarte auf, nicht von diesem Mikrofon. Installiere pipewire-alsa und starte Enbate7 dann neu.",
        "Enbate7 está grabando desde otra tarjeta de sonido, no desde este micrófono. Instala pipewire-alsa y luego reinicia Enbate7.",
        "Enbate7 записує з іншої звукової карти, а не з цього мікрофона. Установіть pipewire-alsa, а потім перезапустіть Enbate7.",
    ]),
];

#[rustfmt::skip]
pub(super) const FRENCH: &[(&str, &str)] = &[(
    NOTE,
    "Enbate7 enregistre depuis une autre carte son, pas depuis ce micro. Installez pipewire-alsa, puis redémarrez Enbate7.",
)];

#[rustfmt::skip]
pub(super) const PORTUGUESE: &[(&str, &str)] = &[(
    NOTE,
    "O Enbate7 está gravando de outra placa de som, não deste microfone. Instale o pipewire-alsa e reinicie o Enbate7.",
)];

#[rustfmt::skip]
pub(super) const RUSSIAN: &[(&str, &str)] = &[(
    NOTE,
    "Enbate7 записывает с другой звуковой карты, а не с этого микрофона. Установите pipewire-alsa и перезапустите Enbate7.",
)];

#[rustfmt::skip]
pub(super) const HUNGARIAN: &[(&str, &str)] = &[(
    NOTE,
    "Az Enbate7 egy másik hangkártyáról rögzít, nem erről a mikrofonról. Telepítsd a pipewire-alsa csomagot, majd indítsd újra az Oolhát.",
)];

#[rustfmt::skip]
pub(super) const TURKISH: &[(&str, &str)] = &[(
    NOTE,
    "Enbate7 bu mikrofondan değil, başka bir ses kartından kaydediyor. pipewire-alsa paketini kurun, ardından Enbate7'yi yeniden başlatın.",
)];
