//! CLI of the optional Android 15 SDK diagnostic.
use super::exit;
use aether::android::package::signature::{self, SignatureStatus};
use std::path::Path;

pub(crate) fn run(path: &Path) -> i32 {
    match signature::diagnose_file(path) {
        Ok(SignatureStatus::Verified) => exit::OK,
        Ok(SignatureStatus::Rejected) => exit::REJECTED,
        Ok(SignatureStatus::Unavailable) => exit::HOST,
        Err(error) => {
            eprintln!("verificador de assinatura: {error}");
            exit::HOST
        }
    }
}
