use crate::SandboxError;
use crate::access::Start;

const MESSAGE: &str = "Presswork cannot limit programs on this system yet";

pub(crate) fn check() -> Result<(), SandboxError> {
    Err(SandboxError::NotSupported(MESSAGE))
}

pub(crate) fn enter(_: &Start) -> SandboxError {
    SandboxError::NotSupported(MESSAGE)
}
