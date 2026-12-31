//! One request in full: what a page sent and what it got back, its secrets hidden already. It reads the same whether it
//! was just put together or came over the wire. Must not: hide or cut anything (`cdp::network` does).

use std::fmt;

use serde::{Deserialize, Serialize};

use super::Request;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Exchange {
    #[serde(flatten)]
    pub request: Request,
    pub sent: Part,
    pub got: Part,
}

/// One side of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub headers: Vec<Header>,
    pub body: Option<String>,
    /// Why there is no body, or not all of it.
    pub note: Option<String>,
}

/// `name` in small letters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Header {
    pub name: String,
    pub value: String,
}

impl fmt::Display for Header {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Several of one name are lines of it.
        for (i, value) in self.value.split('\n').enumerate() {
            let line = if i > 0 { "\n" } else { "" };
            write!(f, "{line}{}: {value}", self.name)?;
        }
        Ok(())
    }
}

impl fmt::Display for Exchange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.request)?;
        for (side, part) in [("sent", &self.sent), ("got", &self.got)] {
            write!(f, "\n\n{side}:")?;
            for header in &part.headers {
                write!(f, "\n{header}")?;
            }
            if let Some(body) = &part.body {
                write!(f, "\n\n{body}")?;
            }
            if let Some(note) = &part.note {
                write!(f, "\n\n({note})")?;
            }
        }
        Ok(())
    }
}
