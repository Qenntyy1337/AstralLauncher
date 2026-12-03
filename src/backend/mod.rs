pub mod config;
pub mod downloader;
pub mod install;
pub mod java;
pub mod launch;
pub mod manifest;
pub mod mods;
pub mod paths;
mod x9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Preparing,
    Downloading,
    Extracting,
    Java,
    Launching,
    Running,
    Done,
    Failed,
    Cancelled,
}

impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Phase::Idle => "Ожидание",
            Phase::Preparing => "Подготовка",
            Phase::Downloading => "Загрузка",
            Phase::Extracting => "Распаковка",
            Phase::Java => "Проверка Java",
            Phase::Launching => "Запуск",
            Phase::Running => "Игра запущена",
            Phase::Done => "Готово",
            Phase::Failed => "Ошибка",
            Phase::Cancelled => "Отменено",
        }
    }

    pub fn busy(self) -> bool {
        matches!(
            self,
            Phase::Preparing
                | Phase::Downloading
                | Phase::Extracting
                | Phase::Java
                | Phase::Launching
        )
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    Phase(Phase),
    Log(String),
    Error(String),
    Launched(u32),
    ProcessExited(Option<i32>),
    Versions(Vec<String>, String, String),
    ModsChanged,
    ClientImported { as_mod: bool },
    CloseWindow,
}
