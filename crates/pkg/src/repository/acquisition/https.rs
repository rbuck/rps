use super::{
    AcquisitionError, AcquisitionLimits, HttpsAcquirer, HttpsConfig, ResourceAcquirer,
    protocol::bounded_read,
};
use crate::Url;
use std::time::Duration;

fn transport(error: reqwest::Error) -> AcquisitionError {
    if error.is_timeout() {
        AcquisitionError::Timeout
    } else if error.is_redirect() {
        AcquisitionError::RedirectRejected
    } else {
        AcquisitionError::Transport(Box::new(error.without_url()))
    }
}
impl Default for HttpsConfig {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(10),
            request_timeout: Duration::from_secs(60),
        }
    }
}
impl HttpsAcquirer {
    pub fn new(config: HttpsConfig) -> Result<Self, AcquisitionError> {
        let client = reqwest::blocking::Client::builder()
            .https_only(true)
            .connect_timeout(config.connect_timeout)
            .timeout(config.request_timeout)
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() > 5
                    || attempt.url().scheme() != "https"
                    || !attempt.url().username().is_empty()
                    || attempt.url().password().is_some()
                {
                    attempt.error("redirect rejected")
                } else {
                    attempt.follow()
                }
            }))
            .build()
            .map_err(transport)?;
        Ok(Self { client })
    }
}
impl ResourceAcquirer for HttpsAcquirer {
    fn acquire(&self, uri: &Url, limits: &AcquisitionLimits) -> Result<Vec<u8>, AcquisitionError> {
        if uri.scheme() != "https"
            || !uri.username().is_empty()
            || uri.password().is_some()
            || uri.fragment().is_some()
        {
            return Err(AcquisitionError::InvalidUri);
        }
        let response = self
            .client
            .get(uri.clone())
            .header(reqwest::header::ACCEPT_ENCODING, "identity")
            .send()
            .map_err(transport)?;
        match response.status().as_u16() {
            200 => {}
            401 => return Err(AcquisitionError::AuthenticationRequired),
            403 => return Err(AcquisitionError::AccessDenied),
            404 => return Err(AcquisitionError::NotFound),
            status => return Err(AcquisitionError::UnexpectedStatus(status)),
        }
        let length = response.content_length();
        if length.is_some_and(|n| n > limits.max_bytes) {
            return Err(AcquisitionError::LimitExceeded);
        }
        let bytes = bounded_read(response, limits)?;
        if length.is_some_and(|n| n != bytes.len() as u64) {
            return Err(AcquisitionError::Io(std::io::Error::from(
                std::io::ErrorKind::UnexpectedEof,
            )));
        }
        Ok(bytes)
    }
}
