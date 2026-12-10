//! Urlencoded form bodies with repeated fields (editor rows) preserved.

use axum::body::Bytes;
use axum::extract::{FromRequest, Request};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

#[derive(Clone, Debug, Default)]
pub struct FormData(pub Vec<(String, String)>);

impl<S: Send + Sync> FromRequest<S> for FormData {
    type Rejection = Response;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let bytes = Bytes::from_request(req, state).await.map_err(IntoResponse::into_response)?;
        Ok(FormData::parse(&bytes).map_err(|_| (StatusCode::BAD_REQUEST, "bad form").into_response())?)
    }
}

impl FormData {
    pub fn parse(bytes: &[u8]) -> Result<Self, serde_urlencoded::de::Error> {
        serde_urlencoded::from_bytes(bytes).map(FormData)
    }

    /// The first value of `name`, or "".
    pub fn get(&self, name: &str) -> &str {
        self.0.iter().find(|(k, _)| k == name).map_or("", |(_, v)| v.as_str())
    }

    /// The first value of `name`, trimmed.
    pub fn trimmed(&self, name: &str) -> &str {
        self.get(name).trim()
    }

    /// Every value of `name`, in order.
    pub fn all(&self, name: &str) -> Vec<&str> {
        self.0.iter().filter(|(k, _)| k == name).map(|(_, v)| v.as_str()).collect()
    }

    pub fn has(&self, name: &str) -> bool {
        self.0.iter().any(|(k, _)| k == name)
    }

    /// A number in `name`, accepting fractions like "1 1/2". `None` when blank or bad.
    pub fn amount(&self, name: &str) -> Option<f64> {
        crate::units::parse_amount(self.get(name))
    }

    pub fn int(&self, name: &str) -> Option<i64> {
        self.trimmed(name).parse().ok()
    }

    pub fn checked(&self, name: &str) -> bool {
        matches!(self.get(name), "on" | "true" | "1")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_repeated_fields() {
        let f = FormData::parse(b"a=1&row=x&row=y&n=1+1%2F2&c=on").unwrap();
        assert_eq!(f.get("a"), "1");
        assert_eq!(f.all("row"), vec!["x", "y"]);
        assert_eq!(f.get("missing"), "");
        assert_eq!(f.amount("n"), Some(1.5));
        assert!(f.checked("c"));
    }
}
