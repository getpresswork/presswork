use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("the folder {0} has no presswork.toml manifest")]
    NoManifest(PathBuf),
    #[error("the folder {0} has no Typst files")]
    NoTypstFile(PathBuf),
    #[error("the manifest is not valid: {0}")]
    InvalidManifest(String),
    #[error("the main file {0} is not in the project folder")]
    MainOutside(PathBuf),
    #[error("the main file {0} does not exist")]
    MainMissing(PathBuf),
    #[error("cannot read {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProfileProblem {
    #[error("the export profile has no name")]
    NoName,
    #[error("a different export profile has the same name")]
    NameUsed,
    #[error("the output path is outside the project folder")]
    OutputOutside,
    #[error("the output path is not a correct file name")]
    OutputName,
    #[error("the output path does not end with the extension of the format")]
    OutputExtension,
    #[error("the document is outside the project folder")]
    MainOutside,
    #[error("the cover image is outside the project folder")]
    CoverOutside,
    #[error("the ICC profile is outside the project folder")]
    IccOutside,
    #[error("PDF/X-4 needs the ICC profile of the printer")]
    NoIccProfile,
    #[error("the PDF standards do not agree")]
    Standards,
    #[error("the ink limit is not between 100 and 400 percent")]
    Ink,
    #[error("the resolution of the PNG files is not between 1 and 65535 ppi")]
    Ppi,
    #[error("the lowest image resolution is not between 1 and 65535 ppi")]
    ImagePpi,
}

#[derive(Debug, thiserror::Error)]
pub enum ProfileChangeError {
    #[error("{}", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))]
    NotValid(Vec<ProfileProblem>),
    #[error("presswork.toml has different export profiles now")]
    Changed,
    #[error(transparent)]
    Project(#[from] ProjectError),
}
