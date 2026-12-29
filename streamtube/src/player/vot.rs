use std::{fs, io::Write, path::PathBuf, process::{Command, Stdio}};

const EMBEDDED_BRIDGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/streamtube-vot.mjs"));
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
    Pending(u64),
    On {
        audio: Audio,
        original: String,
        track: Option<String>,
    },
}

pub(super) struct Audio {
    directory: PathBuf,
}

impl Audio {
    pub(super) fn path(&self) -> PathBuf {
        self.directory.join("dub.audio")
    }

    pub(super) fn translate(video_id: &str, duration: u64, token: Option<Vec<u8>>) -> Result<Self, &'static str> {
        let exe = std::env::current_exe().map_err(|_| "VOT module is missing")?;
        let directory = std::env::temp_dir().join(format!("streamtube-vot-{:032x}", rand::random::<u128>()));
        fs::create_dir(&directory).map_err(|_| "Could not save VOT audio")?;
        let audio = Self { directory };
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
            .stdin(if token.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::null()).stderr(Stdio::null());
        if token.is_some() {
            command.arg("live");
        }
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
        let status = child.wait().map_err(|_| "VOT could not translate this video")?;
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
