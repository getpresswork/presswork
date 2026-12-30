use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use presswork_ai::Models;
use serde::Deserialize;

use crate::backup::Schedule;
use crate::mail::{Hidden, Settings};
use crate::offsite::Offsite;

const LISTEN_VARIABLE: &str = "PRESSWORK_LISTEN";
const DATABASE_VARIABLE: &str = "PRESSWORK_DATABASE_URL";
const DATA_VARIABLE: &str = "PRESSWORK_DATA";
const TRUST_FORWARDED_VARIABLE: &str = "PRESSWORK_TRUST_FORWARDED";
const OCRMYPDF_VARIABLE: &str = "PRESSWORK_OCRMYPDF";
const OCR_LANGUAGES_VARIABLE: &str = "PRESSWORK_OCR_LANGUAGES";
const BACKUP_FOLDER_VARIABLE: &str = "PRESSWORK_BACKUP_FOLDER";
const BACKUP_TIME_VARIABLE: &str = "PRESSWORK_BACKUP_TIME";
const BACKUP_KEEP_VARIABLE: &str = "PRESSWORK_BACKUP_KEEP";
const S3_BUCKET_VARIABLE: &str = "PRESSWORK_BACKUP_S3_BUCKET";
const S3_ENDPOINT_VARIABLE: &str = "PRESSWORK_BACKUP_S3_ENDPOINT";
const S3_REGION_VARIABLE: &str = "PRESSWORK_BACKUP_S3_REGION";
const S3_PREFIX_VARIABLE: &str = "PRESSWORK_BACKUP_S3_PREFIX";
const ACCESS_KEY_ID_VARIABLE: &str = "AWS_ACCESS_KEY_ID";
const SECRET_ACCESS_KEY_VARIABLE: &str = "AWS_SECRET_ACCESS_KEY";
const SMTP_URL_VARIABLE: &str = "PRESSWORK_SMTP_URL";
const MAIL_FROM_VARIABLE: &str = "PRESSWORK_MAIL_FROM";
const PUBLIC_URL_VARIABLE: &str = "PRESSWORK_PUBLIC_URL";
const CLAUDE_KEY_VARIABLE: &str = "PRESSWORK_ANTHROPIC_API_KEY";
const CLAUDE_QUICK_VARIABLE: &str = "PRESSWORK_CLAUDE_QUICK_MODEL";
const CLAUDE_CAREFUL_VARIABLE: &str = "PRESSWORK_CLAUDE_CAREFUL_MODEL";
const DEFAULT_BACKUP_TIME: &str = "03:00";
const DEFAULT_BACKUP_KEEP: usize = 7;
const DEFAULT_S3_REGION: &str = "auto";
const DEFAULT_S3_PREFIX: &str = "presswork";
const DEFAULT_PORT: u16 = 8080;
const DEFAULT_DATA: &str = "data";
const DEFAULT_OCRMYPDF: &str = "ocrmypdf";
const DEFAULT_OCR_LANGUAGES: &str = "eng";

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("the configuration file is not valid: {0}")]
    File(String),
    #[error("the environment variable {name} does not contain a valid address: {value}")]
    Address { name: &'static str, value: String },
    #[error("the environment variable {name} must be true or false, not {value}")]
    Flag { name: &'static str, value: String },
    #[error("the backup time must be HH:MM in UTC, for example 03:00, not {0}")]
    Time(String),
    #[error("{name} must be a number of 1 or more, not {value}")]
    Count { name: &'static str, value: String },
    #[error("mail_from must be the email address of the sender when smtp_url is set: {0}")]
    Sender(String),
    #[error(
        "backup_s3_bucket needs the keys in the environment variables AWS_ACCESS_KEY_ID and AWS_SECRET_ACCESS_KEY"
    )]
    Keys,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub listen: SocketAddr,
    pub database_url: Option<String>,
    pub data: PathBuf,
    pub trust_forwarded: bool,
    pub ocrmypdf: String,
    pub ocr_languages: String,
    pub backup_folder: Option<PathBuf>,
    pub backup_time: String,
    pub backup_keep: usize,
    pub backup_s3_bucket: Option<String>,
    pub backup_s3_endpoint: Option<String>,
    pub backup_s3_region: String,
    pub backup_s3_prefix: String,
    #[serde(skip)]
    backup_s3_key_id: Option<Hidden>,
    #[serde(skip)]
    backup_s3_key: Option<Hidden>,
    pub smtp_url: Option<Hidden>,
    pub mail_from: Option<String>,
    pub public_url: Option<String>,
    #[serde(skip)]
    claude_key: Option<Hidden>,
    claude_quick_model: Option<String>,
    claude_careful_model: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            listen: SocketAddr::from((Ipv4Addr::LOCALHOST, DEFAULT_PORT)),
            database_url: None,
            data: PathBuf::from(DEFAULT_DATA),
            trust_forwarded: false,
            ocrmypdf: DEFAULT_OCRMYPDF.to_owned(),
            ocr_languages: DEFAULT_OCR_LANGUAGES.to_owned(),
            backup_folder: None,
            backup_time: DEFAULT_BACKUP_TIME.to_owned(),
            backup_keep: DEFAULT_BACKUP_KEEP,
            backup_s3_bucket: None,
            backup_s3_endpoint: None,
            backup_s3_region: DEFAULT_S3_REGION.to_owned(),
            backup_s3_prefix: DEFAULT_S3_PREFIX.to_owned(),
            backup_s3_key_id: None,
            backup_s3_key: None,
            smtp_url: None,
            mail_from: None,
            public_url: None,
            claude_key: None,
            claude_quick_model: None,
            claude_careful_model: None,
        }
    }
}

impl Config {
    pub fn parse(
        text: &str,
        variable: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ConfigError> {
        let mut config: Self =
            toml::from_str(text).map_err(|error| ConfigError::File(error.to_string()))?;
        if let Some(value) = variable(LISTEN_VARIABLE) {
            config.listen = value.parse().map_err(|_| ConfigError::Address {
                name: LISTEN_VARIABLE,
                value,
            })?;
        }
        if let Some(url) = variable(DATABASE_VARIABLE) {
            config.database_url = Some(url);
        }
        if let Some(data) = variable(DATA_VARIABLE) {
            config.data = PathBuf::from(data);
        }
        if let Some(value) = variable(TRUST_FORWARDED_VARIABLE) {
            config.trust_forwarded = value.parse().map_err(|_| ConfigError::Flag {
                name: TRUST_FORWARDED_VARIABLE,
                value,
            })?;
        }
        if let Some(program) = variable(OCRMYPDF_VARIABLE) {
            config.ocrmypdf = program;
        }
        if let Some(languages) = variable(OCR_LANGUAGES_VARIABLE) {
            config.ocr_languages = languages;
        }
        if let Some(folder) = variable(BACKUP_FOLDER_VARIABLE) {
            config.backup_folder = Some(folder)
                .filter(|folder| !folder.trim().is_empty())
                .map(PathBuf::from);
        }
        if let Some(time) = variable(BACKUP_TIME_VARIABLE) {
            config.backup_time = time;
        }
        if let Some(value) = variable(BACKUP_KEEP_VARIABLE) {
            config.backup_keep = value.parse().map_err(|_| ConfigError::Count {
                name: BACKUP_KEEP_VARIABLE,
                value,
            })?;
        }
        if let Some(bucket) = variable(S3_BUCKET_VARIABLE) {
            config.backup_s3_bucket = Some(bucket);
        }
        if let Some(endpoint) = variable(S3_ENDPOINT_VARIABLE) {
            config.backup_s3_endpoint = Some(endpoint);
        }
        if let Some(region) = variable(S3_REGION_VARIABLE) {
            config.backup_s3_region = region;
        }
        if let Some(prefix) = variable(S3_PREFIX_VARIABLE) {
            config.backup_s3_prefix = prefix;
        }
        config.backup_s3_key_id = variable(ACCESS_KEY_ID_VARIABLE)
            .as_deref()
            .and_then(filled)
            .map(Hidden);
        config.backup_s3_key = variable(SECRET_ACCESS_KEY_VARIABLE)
            .as_deref()
            .and_then(filled)
            .map(Hidden);
        config.read_claude(&variable);
        config.backup_s3_bucket = config.backup_s3_bucket.as_deref().and_then(filled);
        config.backup_s3_endpoint = config.backup_s3_endpoint.as_deref().and_then(filled);
        config.backup_s3_region =
            filled(&config.backup_s3_region).unwrap_or_else(|| DEFAULT_S3_REGION.to_owned());
        config.backup_s3_prefix = config.backup_s3_prefix.trim().trim_matches('/').to_owned();
        if config.backup_s3_bucket.is_some()
            && (config.backup_s3_key_id.is_none() || config.backup_s3_key.is_none())
        {
            return Err(ConfigError::Keys);
        }
        if let Some(url) = variable(SMTP_URL_VARIABLE) {
            config.smtp_url = Some(Hidden(url));
        }
        if let Some(from) = variable(MAIL_FROM_VARIABLE) {
            config.mail_from = Some(from);
        }
        if let Some(url) = variable(PUBLIC_URL_VARIABLE) {
            config.public_url = Some(url);
        }
        config.smtp_url = config.smtp_url.filter(|url| !url.0.trim().is_empty());
        config.public_url = config
            .public_url
            .map(|url| url.trim().to_owned())
            .filter(|url| !url.is_empty());
        if config.smtp_url.is_some() {
            let from = config.mail_from.as_deref().unwrap_or_default();
            from.parse::<lettre::message::Mailbox>()
                .map_err(|error| ConfigError::Sender(error.to_string()))?;
        }
        if parse_time(&config.backup_time).is_none() {
            return Err(ConfigError::Time(config.backup_time));
        }
        if config.backup_keep == 0 {
            return Err(ConfigError::Count {
                name: "backup_keep",
                value: "0".to_owned(),
            });
        }
        Ok(config)
    }

    fn read_claude(&mut self, variable: &impl Fn(&str) -> Option<String>) {
        let filled_variable = |name: &str| variable(name).as_deref().and_then(filled);
        self.claude_key = filled_variable(CLAUDE_KEY_VARIABLE).map(Hidden);
        if let Some(model) = filled_variable(CLAUDE_QUICK_VARIABLE) {
            self.claude_quick_model = Some(model);
        }
        if let Some(model) = filled_variable(CLAUDE_CAREFUL_VARIABLE) {
            self.claude_careful_model = Some(model);
        }
    }

    #[must_use]
    pub fn backup_schedule(&self) -> Option<Schedule> {
        let folder = self.backup_folder.clone()?;
        Some(Schedule {
            folder,
            at: parse_time(&self.backup_time)?,
            keep: self.backup_keep,
            offsite: self.offsite(),
        })
    }

    fn offsite(&self) -> Option<Offsite> {
        Some(Offsite {
            bucket: self.backup_s3_bucket.clone()?,
            endpoint: self.backup_s3_endpoint.clone(),
            region: self.backup_s3_region.clone(),
            prefix: self.backup_s3_prefix.clone(),
            access_key_id: self.backup_s3_key_id.clone()?,
            secret_access_key: self.backup_s3_key.clone()?,
        })
    }

    #[must_use]
    pub fn mail(&self) -> Option<Settings> {
        Some(Settings {
            smtp_url: self.smtp_url.clone()?.0,
            from: self.mail_from.as_deref()?.parse().ok()?,
            public_url: self.public_url.clone(),
        })
    }

    /// The key for the API of Claude. It comes only from the environment, not from the file.
    pub(crate) fn claude_key(&self) -> Option<&str> {
        self.claude_key.as_ref().map(|key| key.0.as_str())
    }

    pub(crate) fn claude_models(&self) -> Models {
        let model = |name: &Option<String>| name.as_deref().and_then(filled);
        let Models { quick, careful } = Models::default();
        Models {
            quick: model(&self.claude_quick_model).unwrap_or(quick),
            careful: model(&self.claude_careful_model).unwrap_or(careful),
        }
    }

    #[must_use]
    pub fn ocr_program(&self) -> Option<&str> {
        Some(self.ocrmypdf.trim()).filter(|program| !program.is_empty())
    }

    #[must_use]
    pub fn fallback_languages(&self) -> Vec<String> {
        self.ocr_languages
            .split('+')
            .map(str::trim)
            .filter(|language| !language.is_empty())
            .map(str::to_owned)
            .collect()
    }
}

fn filled(text: &str) -> Option<String> {
    Some(text.trim().to_owned()).filter(|text| !text.is_empty())
}

fn parse_time(text: &str) -> Option<jiff::civil::Time> {
    let (hour, minute) = text.trim().split_once(':')?;
    let hour: i8 = hour.parse().ok()?;
    let minute: i8 = minute.parse().ok()?;
    jiff::civil::Time::new(hour, minute, 0, 0).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn an_empty_file_gives_the_defaults() {
        let config = Config::parse("", none).unwrap();

        assert_eq!(config.listen, "127.0.0.1:8080".parse().unwrap());
        assert_eq!(config.database_url, None);
        assert_eq!(config.data, PathBuf::from("data"));
    }

    #[test]
    fn the_file_and_the_environment_set_the_data_folder() {
        let config = Config::parse("data = \"/srv/presswork\"\n", none).unwrap();
        assert_eq!(config.data, PathBuf::from("/srv/presswork"));

        let config = Config::parse("data = \"/srv/presswork\"\n", |name| {
            (name == "PRESSWORK_DATA").then(|| "/var/lib/presswork".to_owned())
        })
        .unwrap();
        assert_eq!(config.data, PathBuf::from("/var/lib/presswork"));
    }

    #[test]
    fn the_file_sets_the_listen_address_and_the_database() {
        let config = Config::parse(
            "listen = \"0.0.0.0:9000\"\ndatabase_url = \"postgres://db/presswork\"\n",
            none,
        )
        .unwrap();

        assert_eq!(config.listen, "0.0.0.0:9000".parse().unwrap());
        assert_eq!(
            config.database_url.as_deref(),
            Some("postgres://db/presswork")
        );
    }

    #[test]
    fn environment_variables_replace_the_file() {
        let variables = |name: &str| match name {
            "PRESSWORK_LISTEN" => Some("127.0.0.1:7000".to_owned()),
            "PRESSWORK_DATABASE_URL" => Some("postgres://other/presswork".to_owned()),
            _ => None,
        };

        let config = Config::parse("listen = \"0.0.0.0:9000\"\n", variables).unwrap();

        assert_eq!(config.listen, "127.0.0.1:7000".parse().unwrap());
        assert_eq!(
            config.database_url.as_deref(),
            Some("postgres://other/presswork")
        );
    }

    #[test]
    fn the_file_and_the_environment_set_trust_forwarded() {
        let trust = |value: &'static str| {
            move |name: &str| (name == "PRESSWORK_TRUST_FORWARDED").then(|| value.to_owned())
        };

        assert!(!Config::parse("", none).unwrap().trust_forwarded);
        assert!(
            Config::parse("trust_forwarded = true\n", none)
                .unwrap()
                .trust_forwarded
        );
        assert!(Config::parse("", trust("true")).unwrap().trust_forwarded);
        assert!(
            !Config::parse("trust_forwarded = true\n", trust("false"))
                .unwrap()
                .trust_forwarded
        );
        let error = Config::parse("", trust("yes")).unwrap_err();
        assert!(error.to_string().contains("PRESSWORK_TRUST_FORWARDED"));
    }

    #[test]
    fn the_file_and_the_environment_set_the_ocr_engine() {
        let defaults = Config::parse("", none).unwrap();
        assert_eq!(defaults.ocr_program(), Some("ocrmypdf"));
        assert_eq!(defaults.fallback_languages(), ["eng"]);

        let file = "ocrmypdf = \"/opt/ocrmypdf/bin/ocrmypdf\"\nocr_languages = \"eng + deu\"\n";
        let config = Config::parse(file, none).unwrap();
        assert_eq!(config.ocr_program(), Some("/opt/ocrmypdf/bin/ocrmypdf"));
        assert_eq!(config.fallback_languages(), ["eng", "deu"]);

        let config = Config::parse(file, |name| match name {
            "PRESSWORK_OCRMYPDF" => Some(" ".to_owned()),
            "PRESSWORK_OCR_LANGUAGES" => Some("lat".to_owned()),
            _ => None,
        })
        .unwrap();
        assert_eq!(config.ocr_program(), None);
        assert_eq!(config.fallback_languages(), ["lat"]);
    }

    #[test]
    fn the_key_for_claude_comes_only_from_the_environment() {
        let key = |value: &'static str| {
            move |name: &str| (name == "PRESSWORK_ANTHROPIC_API_KEY").then(|| value.to_owned())
        };

        let config = Config::parse("", key(" secret-key\n")).unwrap();

        assert_eq!(config.claude_key(), Some("secret-key"));
        assert!(!format!("{config:?}").contains("secret-key"));
        assert_eq!(Config::parse("", key(" ")).unwrap().claude_key(), None);
        assert!(Config::parse("claude_key = \"secret-key\"\n", none).is_err());
    }

    #[test]
    fn the_file_and_the_environment_set_the_models_of_claude() {
        let file = "claude_quick_model = \"one\"\nclaude_careful_model = \" \"\n";
        let models = |config: Config| config.claude_models();
        let usual = Models::default();

        assert_eq!(models(Config::parse("", none).unwrap()), usual);
        let read = models(Config::parse(file, none).unwrap());
        assert_eq!(
            (read.quick.as_str(), &read.careful),
            ("one", &usual.careful)
        );
        let from_variable =
            |name: &str| (name == "PRESSWORK_CLAUDE_CAREFUL_MODEL").then(|| "two".to_owned());
        let read = models(Config::parse(file, from_variable).unwrap());
        assert_eq!((read.quick.as_str(), read.careful.as_str()), ("one", "two"));
    }

    #[test]
    fn the_example_settings_file_is_valid() {
        let example = include_str!("../../../packaging/server/server.toml");

        let config = Config::parse(example, none).unwrap();

        assert_eq!(config.data, PathBuf::from("/var/lib/presswork"));
        assert!(config.database_url.is_some());
        assert_eq!(config.ocr_program(), Some("ocrmypdf"));
    }

    #[test]
    fn scheduled_backups_are_off_without_a_folder() {
        let config = Config::parse("", none).unwrap();
        assert_eq!(config.backup_schedule(), None);

        let config = Config::parse("backup_folder = \"/srv/backups\"\n", |name| {
            (name == "PRESSWORK_BACKUP_FOLDER").then(String::new)
        })
        .unwrap();
        assert_eq!(config.backup_schedule(), None);
    }

    #[test]
    fn the_file_and_the_environment_set_the_backup_schedule() {
        let file = "backup_folder = \"/srv/backups\"\nbackup_time = \"02:15\"\nbackup_keep = 14\n";

        let schedule = Config::parse(file, none)
            .unwrap()
            .backup_schedule()
            .unwrap();
        assert_eq!(schedule.folder, PathBuf::from("/srv/backups"));
        assert_eq!(schedule.at, jiff::civil::time(2, 15, 0, 0));
        assert_eq!(schedule.keep, 14);

        let schedule = Config::parse("", |name| match name {
            "PRESSWORK_BACKUP_FOLDER" => Some("/var/backups/presswork".to_owned()),
            "PRESSWORK_BACKUP_TIME" => Some("23:00".to_owned()),
            "PRESSWORK_BACKUP_KEEP" => Some("3".to_owned()),
            _ => None,
        })
        .unwrap()
        .backup_schedule()
        .unwrap();
        assert_eq!(schedule.folder, PathBuf::from("/var/backups/presswork"));
        assert_eq!(schedule.at, jiff::civil::time(23, 0, 0, 0));
        assert_eq!(schedule.keep, 3);

        let defaults = Config::parse("backup_folder = \"b\"\n", none)
            .unwrap()
            .backup_schedule()
            .unwrap();
        assert_eq!(defaults.at, jiff::civil::time(3, 0, 0, 0));
        assert_eq!(defaults.keep, 7);
    }

    #[test]
    fn off_site_copies_are_off_without_a_bucket() {
        let schedule = Config::parse("backup_folder = \"b\"\n", |name| {
            (name == "AWS_ACCESS_KEY_ID").then(|| "key".to_owned())
        })
        .unwrap()
        .backup_schedule()
        .unwrap();

        assert_eq!(schedule.offsite, None);
    }

    #[test]
    fn the_file_and_the_environment_set_the_off_site_copy() {
        let keys = |name: &str| match name {
            "AWS_ACCESS_KEY_ID" => Some("key-id".to_owned()),
            "AWS_SECRET_ACCESS_KEY" => Some("key-secret".to_owned()),
            _ => None,
        };
        let file = "backup_folder = \"b\"\nbackup_s3_bucket = \"press\"\n";

        let offsite = Config::parse(file, keys)
            .unwrap()
            .backup_schedule()
            .unwrap()
            .offsite
            .unwrap();
        assert_eq!(offsite.bucket, "press");
        assert_eq!(offsite.endpoint, None);
        assert_eq!(offsite.region, "auto");
        assert_eq!(offsite.prefix, "presswork");
        assert_eq!(offsite.access_key_id.0, "key-id");
        assert_eq!(offsite.secret_access_key.0, "key-secret");

        let offsite = Config::parse(file, |name| match name {
            "PRESSWORK_BACKUP_S3_BUCKET" => Some("other".to_owned()),
            "PRESSWORK_BACKUP_S3_ENDPOINT" => Some("https://fly.storage.tigris.dev".to_owned()),
            "PRESSWORK_BACKUP_S3_REGION" => Some("eu-west-1".to_owned()),
            "PRESSWORK_BACKUP_S3_PREFIX" => Some("/team/backups/".to_owned()),
            name => keys(name),
        })
        .unwrap()
        .backup_schedule()
        .unwrap()
        .offsite
        .unwrap();
        assert_eq!(offsite.bucket, "other");
        assert_eq!(
            offsite.endpoint.as_deref(),
            Some("https://fly.storage.tigris.dev")
        );
        assert_eq!(offsite.region, "eu-west-1");
        assert_eq!(offsite.prefix, "team/backups");

        let blank = Config::parse(file, |name| match name {
            "PRESSWORK_BACKUP_S3_ENDPOINT" | "PRESSWORK_BACKUP_S3_REGION" => Some(" ".to_owned()),
            name => keys(name),
        })
        .unwrap()
        .backup_schedule()
        .unwrap()
        .offsite
        .unwrap();
        assert_eq!(blank.endpoint, None);
        assert_eq!(blank.region, "auto");

        let off = Config::parse(file, |name| {
            (name == "PRESSWORK_BACKUP_S3_BUCKET").then(String::new)
        })
        .unwrap();
        assert_eq!(off.backup_schedule().unwrap().offsite, None);
    }

    #[test]
    fn an_off_site_copy_needs_the_keys_from_the_environment() {
        let error = Config::parse("backup_s3_bucket = \"press\"\n", none).unwrap_err();
        assert!(
            error.to_string().contains("AWS_SECRET_ACCESS_KEY"),
            "{error}"
        );
        let error = Config::parse("backup_s3_bucket = \"press\"\n", |name| match name {
            "AWS_ACCESS_KEY_ID" => Some(String::new()),
            "AWS_SECRET_ACCESS_KEY" => Some("key".to_owned()),
            _ => None,
        })
        .unwrap_err();
        assert!(error.to_string().contains("AWS_ACCESS_KEY_ID"), "{error}");

        let error = Config::parse(
            "backup_s3_bucket = \"press\"\naws_secret_access_key = \"key-secret\"\n",
            none,
        )
        .unwrap_err();
        assert!(matches!(error, ConfigError::File(_)));
    }

    #[test]
    fn the_debug_text_does_not_show_the_off_site_keys() {
        let config = Config::parse(
            "backup_folder = \"b\"\nbackup_s3_bucket = \"p\"\n",
            |name| name.starts_with("AWS_").then(|| "key-secret".to_owned()),
        )
        .unwrap();

        assert!(!format!("{config:?}").contains("key-secret"));
        assert!(!format!("{:?}", config.backup_schedule()).contains("key-secret"));
    }

    #[test]
    fn a_wrong_backup_time_or_count_is_an_error() {
        for file in [
            "backup_time = \"25:00\"\n",
            "backup_time = \"3 am\"\n",
            "backup_keep = 0\n",
        ] {
            assert!(Config::parse(file, none).is_err(), "{file}");
        }
        let error = Config::parse("", |name| {
            (name == "PRESSWORK_BACKUP_KEEP").then(|| "many".to_owned())
        })
        .unwrap_err();
        assert!(error.to_string().contains("PRESSWORK_BACKUP_KEEP"));
    }

    #[test]
    fn mail_is_off_without_an_smtp_address() {
        let config =
            Config::parse("mail_from = \"Presswork <press@example.com>\"\n", none).unwrap();
        assert_eq!(config.mail(), None);

        let config = Config::parse(
            "smtp_url = \"smtp://mail\"\nmail_from = \"a@b.c\"\n",
            |name| (name == "PRESSWORK_SMTP_URL").then(String::new),
        )
        .unwrap();
        assert_eq!(config.mail(), None);
    }

    #[test]
    fn the_file_and_the_environment_set_the_mail() {
        let file = "smtp_url = \"smtps://press:secret@mail.example.com\"\nmail_from = \"Presswork <press@example.com>\"\npublic_url = \"https://press.example.com\"\n";

        let mail = Config::parse(file, none).unwrap().mail().unwrap();
        assert_eq!(mail.smtp_url, "smtps://press:secret@mail.example.com");
        assert_eq!(mail.from.email.to_string(), "press@example.com");
        assert_eq!(
            mail.public_url.as_deref(),
            Some("https://press.example.com")
        );

        let mail = Config::parse(file, |name| match name {
            "PRESSWORK_SMTP_URL" => Some("smtp://localhost:2525".to_owned()),
            "PRESSWORK_MAIL_FROM" => Some("other@example.com".to_owned()),
            "PRESSWORK_PUBLIC_URL" => Some(String::new()),
            _ => None,
        })
        .unwrap()
        .mail()
        .unwrap();
        assert_eq!(mail.smtp_url, "smtp://localhost:2525");
        assert_eq!(mail.from.email.to_string(), "other@example.com");
        assert_eq!(mail.public_url, None);
    }

    #[test]
    fn mail_needs_a_valid_sender() {
        for file in [
            "smtp_url = \"smtp://mail\"\n",
            "smtp_url = \"smtp://mail\"\nmail_from = \"not an address\"\n",
        ] {
            let error = Config::parse(file, none).unwrap_err();
            assert!(error.to_string().contains("mail_from"), "{error}");
        }
    }

    #[test]
    fn the_debug_text_does_not_show_the_smtp_password() {
        let config = Config::parse(
            "smtp_url = \"smtps://press:secret@mail\"\nmail_from = \"a@example.com\"\n",
            none,
        )
        .unwrap();

        assert!(!format!("{config:?}").contains("secret"));
        assert!(!format!("{:?}", config.mail()).contains("secret"));
    }

    #[test]
    fn an_unknown_key_is_an_error() {
        let error = Config::parse("databse_url = \"postgres://db\"\n", none).unwrap_err();

        assert!(error.to_string().contains("databse_url"));
    }

    #[test]
    fn a_wrong_address_in_the_environment_names_the_variable() {
        let error = Config::parse("", |name| {
            (name == "PRESSWORK_LISTEN").then(|| "nowhere".to_owned())
        })
        .unwrap_err();

        assert!(error.to_string().contains("PRESSWORK_LISTEN"));
    }
}
