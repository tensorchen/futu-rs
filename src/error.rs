use thiserror::Error;

#[derive(Error, Debug)]
pub enum FutuError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Protobuf decode error: {0}")]
    Decode(#[from] prost::DecodeError),

    #[error("Protobuf encode error: {0}")]
    Encode(#[from] prost::EncodeError),

    #[error("Invalid header flag: expected 'FT'")]
    InvalidHeaderFlag,

    #[error("SHA1 checksum mismatch")]
    Sha1Mismatch,

    #[error("Server returned error (retType={ret_type}): {ret_msg}")]
    ServerError {
        ret_type: i32,
        ret_msg: String,
        err_code: Option<i32>,
    },

    #[error("Missing response data (s2c is None)")]
    MissingResponseData,

    #[error("Connection not initialized, call init_connect first")]
    NotInitialized,

    #[error("Unexpected response proto_id: expected {expected}, got {got}")]
    UnexpectedProtoId { expected: u32, got: u32 },

    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, FutuError>;
