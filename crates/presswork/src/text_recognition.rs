use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::Task;
use presswork_ocr::{DETECTION_MODEL, ModelFile, Ocrs, RECOGNITION_MODEL};
use presswork_toolchain::Client;

use crate::toolchain_panel::user_agent;

const FOLDER: &str = "text-recognition";
const MODELS: [&ModelFile; 2] = [&DETECTION_MODEL, &RECOGNITION_MODEL];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Result<Arc<Ocrs>, String>),
}

#[derive(Debug, Default)]
pub(crate) struct TextRecognition {
    folder: Option<PathBuf>,
    engine: Option<Arc<Ocrs>>,
    is_loading: bool,
}

impl TextRecognition {
    pub(crate) fn set_data_folder(&mut self, data: Option<&Path>) {
        self.folder = data.map(|data| data.join(FOLDER));
    }

    pub(crate) fn engine(&self) -> Option<Arc<Ocrs>> {
        self.engine.clone()
    }

    pub(crate) fn has_files(&self) -> bool {
        self.folder
            .as_ref()
            .is_some_and(|folder| MODELS.iter().all(|model| folder.join(model.name).is_file()))
    }

    pub(crate) fn load(&mut self) -> Task<Message> {
        if self.is_loading || self.engine.is_some() {
            return Task::none();
        }
        let Some(folder) = self.folder.clone() else {
            return Task::done(Message::Loaded(Err("no data folder".to_owned())));
        };
        self.is_loading = true;
        Task::perform(
            async move {
                for model in MODELS {
                    fetch(&folder, model, model.url).await?;
                }
                tokio::task::spawn_blocking(move || Ocrs::from_folder(&folder))
                    .await
                    .map_err(|error| error.to_string())?
                    .map(Arc::new)
                    .map_err(|error| error.to_string())
            },
            Message::Loaded,
        )
    }

    pub(crate) fn finish(&mut self, engine: Option<Arc<Ocrs>>) {
        self.is_loading = false;
        self.engine = engine;
    }
}

async fn fetch(folder: &Path, model: &ModelFile, url: &str) -> Result<(), String> {
    let target = folder.join(model.name);
    if std::fs::read(&target).is_ok_and(|data| model.matches(&data)) {
        return Ok(());
    }
    tracing::info!(file = model.name, "Download of a text recognition file");
    let client = Client::new(&user_agent()).map_err(|error| error.to_string())?;
    let data = client
        .bytes(url, model.size)
        .await
        .map_err(|error| error.to_string())?;
    if !model.matches(&data) {
        return Err(format!("the digest of {} is not correct", model.name));
    }
    let part = target.with_extension("part");
    std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::write(&part, &data))
        .and_then(|()| std::fs::rename(&part, &target))
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Route, serve};

    const SMALL: ModelFile = ModelFile {
        name: "small.onnx",
        url: "",
        size: 4,
        sha256: "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
    };

    fn fetched(folder: &Path, url: &str) -> Result<(), String> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(fetch(folder, &SMALL, url))
    }

    #[test]
    fn a_model_file_downloads_one_time_with_its_digest() {
        let folder = tempfile::tempdir().unwrap();
        let models = folder.path().join("models");
        let server = serve(vec![
            Route::new("GET /good", "test"),
            Route::new("GET /wrong", "tost"),
        ]);

        let wrong = fetched(&models, &format!("{server}/wrong")).unwrap_err();
        assert!(wrong.contains("digest"), "{wrong}");
        assert!(!models.join(SMALL.name).exists());
        assert_eq!(fetched(&models, &format!("{server}/good")), Ok(()));
        assert_eq!(std::fs::read(models.join(SMALL.name)).unwrap(), b"test");

        assert_eq!(fetched(&models, "http://127.0.0.1:9/nothing"), Ok(()));
    }

    #[test]
    fn without_a_folder_or_with_wrong_files_there_is_no_engine() {
        let mut recognition = TextRecognition::default();
        assert!(!recognition.has_files());
        let answer = crate::testing::run_task(recognition.load());
        assert!(matches!(answer.as_slice(), [Message::Loaded(Err(_))]));

        let data = tempfile::tempdir().unwrap();
        recognition.set_data_folder(Some(data.path()));
        let models = data.path().join(FOLDER);
        std::fs::create_dir_all(&models).unwrap();
        for model in MODELS {
            std::fs::write(models.join(model.name), "other data").unwrap();
        }
        assert!(recognition.has_files());
        let _ = recognition.load();
        assert!(recognition.is_loading);
        assert!(crate::testing::run_task(recognition.load()).is_empty());
        recognition.finish(None);
        assert!(!recognition.is_loading && recognition.engine().is_none());
    }
}
