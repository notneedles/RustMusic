//! Errors with a status and a short English message. The server answers them to API clients as
//! JSON `{"message": "…"}` (the `http` feature); the player shows their message.

/// An error with a status and a short English message.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AppError {
    /// 400: a parameter is missing or invalid.
    #[error("{0}")]
    BadRequest(String),
    /// 403: the request is not allowed.
    #[error("{0}")]
    Forbidden(String),
    /// 404: the folder, file, cover, match or route does not exist.
    #[error("{0}")]
    NotFound(String),
    /// 502: an online service could not be reached or refused the request.
    #[error("{0}")]
    Upstream(String),
    /// 500: anything else. Details are logged, not sent.
    #[error("internal server error")]
    Internal,
}

impl AppError {
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::BadRequest(message.into())
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::Forbidden(message.into())
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound(message.into())
    }

    pub fn upstream(message: impl Into<String>) -> Self {
        Self::Upstream(message.into())
    }

    /// The HTTP status code of the error.
    pub fn status(&self) -> u16 {
        match self {
            Self::BadRequest(_) => 400,
            Self::Forbidden(_) => 403,
            Self::NotFound(_) => 404,
            Self::Upstream(_) => 502,
            Self::Internal => 500,
        }
    }
}

#[cfg(feature = "http")]
mod http {
    use actix_web::http::StatusCode;
    use actix_web::{HttpResponse, ResponseError};
    use serde_json::json;

    use super::AppError;

    impl ResponseError for AppError {
        fn status_code(&self) -> StatusCode {
            StatusCode::from_u16(self.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
        }

        fn error_response(&self) -> HttpResponse {
            HttpResponse::build(self.status_code()).json(json!({ "message": self.to_string() }))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn http_statuses_match_the_variants() {
            assert_eq!(AppError::bad_request("x").status_code(), 400);
            assert_eq!(AppError::Internal.status_code(), 500);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_match_the_variants() {
        assert_eq!(AppError::bad_request("x").status(), 400);
        assert_eq!(AppError::forbidden("x").status(), 403);
        assert_eq!(AppError::not_found("x").status(), 404);
        assert_eq!(AppError::upstream("x").status(), 502);
        assert_eq!(AppError::Internal.status(), 500);
    }
}
