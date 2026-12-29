use std::{fs, io::Write, path::PathBuf, process::{Command, Stdio}};

const EMBEDDED_BRIDGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/streamtube-vot.mjs"));

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Language {
    pub code: &'static str,
    pub name: &'static str,
}

const RU: Language = Language { code: "ru", name: "Russian" };
const EN: Language = Language { code: "en", name: "English" };
pub(super) const AUTO: Language = Language { code: "auto", name: "Auto" };
pub(super) const SOURCES: &[Language] = &[
    AUTO, EN, RU,
    Language { code: "ar", name: "Arabic" },
    Language { code: "es", name: "Spanish" },
    Language { code: "it", name: "Italian" },
    Language { code: "zh", name: "Chinese" },
    Language { code: "ko", name: "Korean" },
    Language { code: "de", name: "German" },
    Language { code: "fr", name: "French" },
    Language { code: "ja", name: "Japanese" },
];
pub(super) const TARGETS: &[Language] = &[RU, EN, Language { code: "kk", name: "Kazakh" }];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Languages {
    pub source: Language,
    pub target: Language,
}

impl Languages {
    pub fn load() -> Self {
        let saved = crate::store::kv_get("vot_target_language");
        Self::from_saved(saved.as_deref())
    }

    fn from_saved(saved: Option<&str>) -> Self {
        let target = TARGETS.iter().copied().find(|l| Some(l.code) == saved).unwrap_or(RU);
        Self { source: AUTO, target }
    }

    pub fn supports_live(self) -> bool {
        self.target == RU
    }

    pub fn select(&mut self, language: Language, target: bool) {
        if target && TARGETS.contains(&language) {
            self.target = language;
            if self.source == language {
                self.source = AUTO;
            }
        } else if !target && SOURCES.contains(&language) && language != self.target {
            self.source = language;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_and_live_voice_rules() {
        assert_eq!(Languages::from_saved(None).target, RU);
        assert_eq!(Languages::from_saved(Some("invalid")).target, RU);
        for &target in TARGETS {
            let mut pair = Languages::from_saved(Some(target.code));
            assert_eq!(pair.target, target);
            assert_eq!(pair.source, AUTO);
            for &source in SOURCES {
                if source == target { continue; }
                pair.select(source, false);
                assert_eq!(pair.source, source);
                assert_eq!(pair.supports_live(), target == RU);
            }
        }
    }

    #[test]
    fn changing_target_cannot_force_identical_languages() {
        let mut pair = Languages::from_saved(None);
        pair.select(EN, false);
        pair.select(EN, true);
        assert_eq!(pair, Languages { source: AUTO, target: EN });
        pair.select(EN, false);
        assert_eq!(pair.source, AUTO);
    }
}

#[derive(Clone, Copy)]
pub(super) enum MixChannel {
    Original,
    Voice,
}

impl MixChannel {
    fn key(self) -> &'static str {
        match self {
            Self::Original => "vot_original_volume",
            Self::Voice => "vot_voice_volume",
        }
    }

    pub(super) fn volume(self) -> u8 {
        let default = match self {
            Self::Original => 20,
            Self::Voice => 100,
        };
        crate::store::kv_get(self.key()).and_then(|v| v.parse::<u8>().ok()).unwrap_or(default).min(100)
    }

    pub(super) fn save(self, percent: u8) {
        crate::store::kv_set(self.key(), &percent.min(100).to_string());
    }
}

pub(super) fn mix_audio(mpv: &super::mpv::Mpv, original: &str, dub: &str, original_volume: u8, voice_volume: u8) -> bool {
    let Ok(dub) = dub.parse::<u32>() else {
        return false;
    };
    let voice_gain = f32::from(voice_volume.min(100)) / 100.0;
    let graph = match original.parse::<u32>() {
        Ok(original) if original != dub => {
            let original_gain = f32::from(original_volume.min(100)) / 100.0;
            format!("[aid{original}]volume={original_gain}[source];[aid{dub}]volume={voice_gain}[voice];[source][voice]amix=inputs=2:duration=first:normalize=0,alimiter=limit=0.98:level=0:latency=1[ao]")
        }
        _ => format!("[aid{dub}]volume={voice_gain}[ao]"),
    };
    mpv.command_sync(&["set", "lavfi-complex", &graph]).is_ok()
}

#[derive(Default)]
pub(super) enum Dub {
    #[default]
    Off,
    Pending(std::sync::Arc<()>),
    On {
        audio: Audio,
        original: String,
        track: Option<String>,
    },
}

pub(super) struct Audio {
    directory: PathBuf,
    pub target: Language,
}

impl Audio {
    pub(super) fn path(&self) -> PathBuf {
        self.directory.join("dub.audio")
    }

    pub(super) fn translate(
        video_id: &str, duration: u64, languages: Languages, token: Option<Vec<u8>>,
        request: std::sync::Weak<()>,
    ) -> Result<Self, &'static str> {
        let exe = std::env::current_exe().map_err(|_| "VOT module is missing")?;
        let directory = std::env::temp_dir().join(format!("streamtube-vot-{:032x}", rand::random::<u128>()));
        fs::create_dir(&directory).map_err(|_| "Could not save VOT audio")?;
        let audio = Self { directory, target: languages.target };
        let bridge = if EMBEDDED_BRIDGE.is_empty() {
            let bridge = exe.with_file_name("streamtube-vot.mjs");
            if !bridge.is_file() {
                return Err("VOT module is missing");
            }
            bridge
        } else {
            let bridge = audio.directory.join("streamtube-vot.mjs");
            fs::write(&bridge, EMBEDDED_BRIDGE).map_err(|_| "Could not prepare VOT module")?;
            bridge
        };
        let local_node = exe.with_file_name(if cfg!(windows) { "node.exe" } else { "node" });
        let mut command = Command::new(if local_node.is_file() { local_node } else { "node".into() });
        command.arg(bridge).arg(video_id).arg(duration.to_string()).arg(audio.path())
            .arg(if token.is_some() { "live" } else { "standard" })
            .arg(languages.source.code).arg(languages.target.code)
            .stdin(if token.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = command.spawn().map_err(|_| "VOT requires Node.js 22.19 or newer")?;
        if let Some(mut token) = token {
            let result = child.stdin.take().expect("piped stdin").write_all(&token);
            token.fill(0);
            if result.is_err() {
                let _ = child.kill();
                let _ = child.wait();
                return Err("VOT could not translate this video");
            }
        }
        // The player owns the only strong reference while this language pair is pending.
        // Stop the previous worker on a language change, cancellation or video switch.
        let status = loop {
            if request.strong_count() == 0 {
                let _ = child.kill();
                let _ = child.wait();
                return Err("VOT could not translate this video");
            }
            if let Some(status) = child.try_wait().map_err(|_| "VOT could not translate this video")? {
                break status;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        match status.code() {
            Some(0) if audio.path().metadata().is_ok_and(|m| m.len() > 0) => Ok(audio),
            Some(2) => Err("VOT requires an audio upload for this video"),
            Some(3) => Err("VOT is still preparing the translation. Try again later."),
            Some(4) => Err("Sign in to Yandex again"),
            _ => Err("VOT could not translate this video"),
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.path());
        let _ = fs::remove_file(self.directory.join("streamtube-vot.mjs"));
        let _ = fs::remove_dir(&self.directory);
    }
}
