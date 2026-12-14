use serde::Serialize;

/// Fehler mit einer Meldung, die Nutzer verstehen, und optionalen technischen Details.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Fehler {
    pub code: String,
    pub meldung: String,
    pub details: Option<String>,
}

pub type Ergebnis<T> = Result<T, Fehler>;

impl Fehler {
    pub fn neu(code: &str, meldung: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            meldung: meldung.into(),
            details: None,
        }
    }

    pub fn mit(mut self, details: impl ToString) -> Self {
        self.details = Some(details.to_string());
        self
    }

    pub fn abgebrochen() -> Self {
        Self::neu("abgebrochen", "Der Vorgang wurde abgebrochen.")
    }
}

impl std::fmt::Display for Fehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.meldung)?;
        if let Some(d) = &self.details {
            write!(f, " ({d})")?;
        }
        Ok(())
    }
}

impl std::error::Error for Fehler {}
