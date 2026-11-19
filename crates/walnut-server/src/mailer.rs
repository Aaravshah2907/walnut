//! Sending email, behind a trait so the web layer never knows how mail leaves the building.

use std::sync::{Arc, Mutex};

#[derive(Debug, thiserror::Error)]
#[error("could not send mail: {0}")]
pub struct MailError(pub String);

#[derive(Debug, Clone, PartialEq)]
pub struct Mail {
    pub to: String,
    pub subject: String,
    pub body: String,
}

// ANCHOR: mailer
pub trait Mailer: Send + Sync {
    fn send(&self, mail: Mail) -> Result<(), MailError>;
}

/// Development mailer: writes the message to the log instead of the network.
pub struct LogMailer;

impl Mailer for LogMailer {
    fn send(&self, mail: Mail) -> Result<(), MailError> {
        tracing::info!(to = %mail.to, subject = %mail.subject, "email (not sent, logged only):\n{}", mail.body);
        Ok(())
    }
}

/// Test mailer: remembers every message so a test can read the verification link.
#[derive(Clone, Default)]
pub struct MemoryMailer {
    pub sent: Arc<Mutex<Vec<Mail>>>,
}

impl Mailer for MemoryMailer {
    fn send(&self, mail: Mail) -> Result<(), MailError> {
        self.sent.lock().map_err(|_| MailError("poisoned".into()))?.push(mail);
        Ok(())
    }
}
// ANCHOR_END: mailer
