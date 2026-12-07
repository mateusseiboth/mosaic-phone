//! Contact names, read (never written) from `~/.local/share/mosaic/contacts.json`,
//! which the People app (org.mosaic.People) owns:
//!
//! ```json
//! {"version":1,"contacts":[{"id":"…","first_name":"Ana","last_name":"Souza","company":"",
//!   "phones":[{"kind":"celular","number":"+55 67 99123-4567"}],"emails":[],
//!   "birthday":"","notes":"","photo":"","favorite":false}]}
//! ```

use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use serde::Deserialize;

use crate::number::is_same_number;
use crate::storage;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Phone {
    /// "celular", "residencial", "comercial" or "outro".
    pub kind: String,
    pub number: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Contact {
    pub first_name: String,
    pub last_name: String,
    pub company: String,
    pub phones: Vec<Phone>,
    /// Path to a picture, or "".
    pub photo: String,
}

/// Who a number belongs to, and which of their phones it is.
#[derive(Debug, Clone, PartialEq)]
pub struct ContactMatch {
    pub name: String,
    pub kind: String,
    pub photo: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ContactsFile {
    contacts: Vec<Contact>,
}

/// A missing or broken file reads as no contacts.
pub fn parse_contacts(text: &str) -> Vec<Contact> {
    serde_json::from_str::<ContactsFile>(text).map(|file| file.contacts).unwrap_or_default()
}

/// "Ana Souza"; the company when the contact has no name.
pub fn display_name(contact: &Contact) -> String {
    let person = format!("{} {}", contact.first_name.trim(), contact.last_name.trim()).trim().to_string();
    match person.is_empty() {
        true => contact.company.trim().to_string(),
        false => person,
    }
}

pub fn find_contact(contacts: &[Contact], number: &str) -> Option<ContactMatch> {
    contacts.iter().find_map(|contact| {
        contact.phones.iter().find(|phone| is_same_number(&phone.number, number)).map(|phone| ContactMatch {
            name: display_name(contact),
            kind: phone.kind.clone(),
            photo: contact.photo.clone(),
        })
    })
}

// ---------------------------------------------------------------------------
// The file

/// The contacts as People last saved them; re-read when the file changes.
/// In demo mode a few made-up contacts and no file.
#[derive(Default)]
pub struct ContactBook {
    contacts: Vec<Contact>,
    path: PathBuf,
    stamp: Option<SystemTime>,
    demo: bool,
}

impl ContactBook {
    pub fn open(demo: bool) -> Self {
        let contacts = match demo {
            true => crate::demo::contacts(),
            false => Vec::new(),
        };
        let mut book = Self { contacts, path: storage::data_dir().join("contacts.json"), stamp: None, demo };
        book.refresh();
        book
    }

    pub fn refresh(&mut self) {
        if self.demo {
            return;
        }
        let stamp = storage::modified_at(&self.path);
        if stamp == self.stamp {
            return;
        }
        self.stamp = stamp;
        self.contacts = fs::read_to_string(&self.path).map(|text| parse_contacts(&text)).unwrap_or_default();
    }

    pub fn find(&self, number: &str) -> Option<ContactMatch> {
        find_contact(&self.contacts, number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"{"version":1,"contacts":[
        {"id":"1","first_name":"Ana","last_name":"Souza","company":"",
         "phones":[{"kind":"celular","number":"(67) 99123-4567"},{"kind":"comercial","number":"+55 67 3321-4567"}],
         "emails":[{"kind":"pessoal","address":"ana@example.com"}],
         "birthday":"1990-05-04","notes":"","photo":"/home/u/.local/share/mosaic/photos/1.jpg","favorite":true},
        {"id":"2","first_name":"","last_name":"","company":"Padaria Pão Quente",
         "phones":[{"kind":"comercial","number":"6733334444"}],"emails":[],"birthday":"","notes":"","photo":"","favorite":false}
    ]}"#;

    fn contact(first: &str, last: &str, company: &str) -> Contact {
        Contact { first_name: first.into(), last_name: last.into(), company: company.into(), ..Contact::default() }
    }

    #[test]
    fn parses_the_people_file() {
        let contacts = parse_contacts(FILE);
        assert_eq!(contacts.len(), 2);
        assert_eq!(contacts[0].first_name, "Ana");
        assert_eq!(contacts[0].phones[1].kind, "comercial");
        assert_eq!(contacts[1].company, "Padaria Pão Quente");
    }

    #[test]
    fn a_broken_file_has_no_contacts() {
        assert!(parse_contacts("").is_empty());
        assert!(parse_contacts("[]").is_empty());
    }

    #[test]
    fn a_contact_with_missing_fields_still_reads() {
        let contacts = parse_contacts(r#"{"version":1,"contacts":[{"first_name":"Pedro"}]}"#);
        assert_eq!(contacts[0].first_name, "Pedro");
        assert!(contacts[0].phones.is_empty());
    }

    #[test]
    fn display_names() {
        assert_eq!(display_name(&contact("Ana", "Souza", "")), "Ana Souza");
        assert_eq!(display_name(&contact("Ana", "", "Acme")), "Ana");
        assert_eq!(display_name(&contact("", "Souza", "")), "Souza");
        assert_eq!(display_name(&contact("", "", "Acme")), "Acme");
        assert_eq!(display_name(&contact(" ", "", "")), "");
    }

    #[test]
    fn finds_who_is_calling_and_from_which_phone() {
        let contacts = parse_contacts(FILE);
        let found = find_contact(&contacts, "+5567991234567").unwrap();
        assert_eq!(found.name, "Ana Souza");
        assert_eq!(found.kind, "celular");
        assert_eq!(found.photo, "/home/u/.local/share/mosaic/photos/1.jpg");
        assert_eq!(find_contact(&contacts, "33214567").unwrap().kind, "comercial");
        assert_eq!(find_contact(&contacts, "067 3333-4444").unwrap().name, "Padaria Pão Quente");
    }

    #[test]
    fn unknown_numbers_have_no_contact() {
        let contacts = parse_contacts(FILE);
        assert_eq!(find_contact(&contacts, "+55 11 98888-7777"), None);
        assert_eq!(find_contact(&contacts, ""), None);
    }
}
