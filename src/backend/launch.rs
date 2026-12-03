use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc::Sender;

use anyhow::{Context, Result};
use md5::{Digest, Md5};

use super::manifest::{rules_allowed, ArgEntry, VanillaVersion};
use super::paths::Paths;
use super::Event;

pub const LAUNCHER_NAME: &str = "AstralLauncher";
pub const LAUNCHER_VERSION: &str = "1.0.0";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct LaunchSpec {
    pub java: PathBuf,
    pub args: Vec<String>,
    pub working_dir: PathBuf,
}

pub struct BuildArgsInput<'a> {
    pub vanilla: &'a VanillaVersion,
    pub main_class: &'a str,
    pub version_id: &'a str,
    pub username: &'a str,
    pub ram_mb: u32,
    pub window_width: u32,
    pub window_height: u32,
    pub jvm_extra: &'a str,
    pub paths: &'a Paths,
    pub classpath: &'a [PathBuf],
    pub natives_dir: &'a Path,
    pub log_config: Option<&'a Path>,
    pub log_argument: Option<&'a str>,
}

pub fn current_os_name() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

pub fn offline_uuid(username: &str) -> String {
    let mut digest: [u8; 16] = [0; 16];
    let hash = Md5::digest(format!("OfflinePlayer:{username}").as_bytes());
    digest.copy_from_slice(&hash);
    digest[6] = (digest[6] & 0x0f) | 0x30;
    digest[8] = (digest[8] & 0x3f) | 0x80;
    let hexed: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hexed[0..8],
        &hexed[8..12],
        &hexed[12..16],
        &hexed[16..20],
        &hexed[20..32]
    )
}

fn substitute(text: &str, subs: &HashMap<String, String>) -> String {
    let mut result = text.to_string();
    for (key, value) in subs {
        let needle = format!("${{{key}}}");
        if result.contains(&needle) {
            result = result.replace(&needle, value);
        }
    }
    result
}

pub fn build_launch_args(input: &BuildArgsInput) -> Result<Vec<String>> {
    let paths = input.paths;
    let os = current_os_name();
    let features: HashMap<&str, bool> = HashMap::from([
        ("is_demo_user", false),
        (
            "has_custom_resolution",
            input.window_width > 0 && input.window_height > 0,
        ),
    ]);

    let separator = if cfg!(windows) { ";" } else { ":" };
    let classpath = input
        .classpath
        .iter()
        .map(|path| path.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(separator);

    let assets_index_name = input
        .vanilla
        .asset_index
        .as_ref()
        .map(|index| index.id.clone())
        .or_else(|| input.vanilla.assets.clone())
        .unwrap_or_else(|| "legacy".to_string());

    let mut subs: HashMap<String, String> = HashMap::new();
    subs.insert("auth_player_name".into(), input.username.to_string());
    subs.insert("auth_uuid".into(), offline_uuid(input.username));
    subs.insert("auth_access_token".into(), "0".into());
    subs.insert("auth_xuid".into(), "0".into());
    subs.insert("clientid".into(), "0".into());
    subs.insert("user_type".into(), "offline".into());
    subs.insert("version_name".into(), input.version_id.to_string());
    subs.insert("version_type".into(), LAUNCHER_NAME.into());
    subs.insert(
        "game_directory".into(),
        paths.base.to_string_lossy().to_string(),
    );
    subs.insert(
        "assets_root".into(),
        paths.assets.to_string_lossy().to_string(),
    );
    subs.insert("assets_index_name".into(), assets_index_name);
    subs.insert(
        "natives_directory".into(),
        input.natives_dir.to_string_lossy().to_string(),
    );
    subs.insert("launcher_name".into(), LAUNCHER_NAME.into());
    subs.insert("launcher_version".into(), LAUNCHER_VERSION.into());
    subs.insert("classpath".into(), classpath.clone());
    subs.insert(
        "library_directory".into(),
        paths.libraries.to_string_lossy().to_string(),
    );
    subs.insert("classpath_separator".into(), separator.into());
    subs.insert("resolution_width".into(), input.window_width.to_string());
    subs.insert("resolution_height".into(), input.window_height.to_string());
    subs.insert(
        "path".into(),
        input
            .log_config
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_default(),
    );

    let xms = (input.ram_mb / 2).max(512);
    let mut args: Vec<String> = vec![format!("-Xmx{}M", input.ram_mb), format!("-Xms{xms}M")];
    let mut classpath_flag_seen = false;
    let mut library_path_seen = false;

    if let Some(arguments) = input.vanilla.arguments.as_ref() {
        for entry in &arguments.jvm {
            match entry {
                ArgEntry::Text(text) => {
                    let substituted = substitute(text, &subs);
                    note_flag(
                        &substituted,
                        &mut classpath_flag_seen,
                        &mut library_path_seen,
                    );
                    args.push(substituted);
                }
                ArgEntry::Ruled { rules, value } => {
                    if rules_allowed(rules, os, &features) {
                        for item in value.to_strings() {
                            let substituted = substitute(&item, &subs);
                            note_flag(
                                &substituted,
                                &mut classpath_flag_seen,
                                &mut library_path_seen,
                            );
                            args.push(substituted);
                        }
                    }
                }
            }
        }
    }

    if !library_path_seen {
        args.push(format!(
            "-Djava.library.path={}",
            input.natives_dir.to_string_lossy()
        ));
    }

    for line in input.jvm_extra.lines() {
        for flag in line.split_whitespace() {
            args.push(substitute(flag, &subs));
        }
    }

    if let Some(argument) = input.log_argument {
        let configured = args
            .iter()
            .any(|arg| arg.contains("log4j.configurationFile"));
        if !configured {
            args.push(substitute(argument, &subs));
        }
    }

    if !classpath_flag_seen {
        args.push("-cp".into());
        args.push(classpath);
    }
    args.push(input.main_class.to_string());

    if let Some(arguments) = input.vanilla.arguments.as_ref() {
        for entry in &arguments.game {
            match entry {
                ArgEntry::Text(text) => args.push(substitute(text, &subs)),
                ArgEntry::Ruled { rules, value } => {
                    if rules_allowed(rules, os, &features) {
                        for item in value.to_strings() {
                            args.push(substitute(&item, &subs));
                        }
                    }
                }
            }
        }
    } else if let Some(legacy) = input.vanilla.minecraft_arguments.as_ref() {
        for token in legacy.split_whitespace() {
            args.push(substitute(token, &subs));
        }
    }

    Ok(args)
}

fn note_flag(arg: &str, classpath_seen: &mut bool, library_path_seen: &mut bool) {
    if arg == "-cp" || arg == "-classpath" {
        *classpath_seen = true;
    }
    if arg.starts_with("-Djava.library.path") {
        *library_path_seen = true;
    }
}

pub fn spawn_game(spec: &LaunchSpec, events: Sender<Event>) -> Result<u32> {
    let mut command = std::process::Command::new(&spec.java);
    command
        .args(&spec.args)
        .current_dir(&spec.working_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command
        .spawn()
        .with_context(|| format!("Не удалось запустить {}", spec.java.display()))?;
    let pid = child.id();
    if let Some(stdout) = child.stdout.take() {
        let events = events.clone();
        std::thread::spawn(move || pipe_log(stdout, events));
    }
    if let Some(stderr) = child.stderr.take() {
        let events = events.clone();
        std::thread::spawn(move || pipe_log(stderr, events));
    }
    let events_for_wait = events.clone();
    std::thread::spawn(move || match child.wait() {
        Ok(status) => {
            let _ =
                events_for_wait.send(Event::Log(format!("Процесс Minecraft завершён: {status}")));
            let _ = events_for_wait.send(Event::ProcessExited(status.code()));
        }
        Err(err) => {
            let _ = events_for_wait.send(Event::Error(format!("Ошибка ожидания процесса: {err}")));
        }
    });
    Ok(pid)
}

fn pipe_log<R: std::io::Read + Send>(stream: R, events: Sender<Event>) {
    let reader = std::io::BufReader::new(stream);
    for line in std::io::BufRead::lines(reader).map_while(Result::ok) {
        if events
            .send(Event::Log(format!("[Minecraft] {line}")))
            .is_err()
        {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_uuid_matches_java_name_uuid() {
        assert_eq!(
            offline_uuid("Steve"),
            "5627dd98-e6be-3c21-b8a8-e92344183641"
        );
        let uuid = offline_uuid("AstralPlayer");
        assert_eq!(uuid.len(), 36);
        assert_eq!(&uuid[14..15], "3");
    }

    #[test]
    fn substitute_replaces_placeholders() {
        let mut subs = HashMap::new();
        subs.insert("auth_player_name".to_string(), "Astral".to_string());
        let text = "--username ${auth_player_name} --version ${version_name}";
        assert_eq!(
            substitute(text, &subs),
            "--username Astral --version ${version_name}"
        );
    }

    #[test]
    fn classpath_flags_are_tracked() {
        let mut cp_seen = false;
        let mut lib_seen = false;
        note_flag("-cp", &mut cp_seen, &mut lib_seen);
        note_flag("-Djava.library.path=/tmp", &mut cp_seen, &mut lib_seen);
        assert!(cp_seen);
        assert!(lib_seen);
    }
}
