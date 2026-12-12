use std::{error::Error, fmt};

#[derive(Debug)]
pub(super) struct ContextError {
    context: String,
    cause: Box<dyn Error>,
}

impl fmt::Display for ContextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.context)
    }
}

impl Error for ContextError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self.cause.as_ref())
    }
}

pub(super) fn context(error: impl Into<Box<dyn Error>>, message: String) -> Box<dyn Error> {
    Box::new(ContextError {
        context: message,
        cause: error.into(),
    })
}
