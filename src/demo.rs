//! Made-up history and contacts for screenshots (MOSAIC_PHONE_DEMO=1).

use crate::contacts::{Contact, Phone};
use crate::history::{CallRecord, Direction};

pub fn is_demo() -> bool {
    std::env::var("MOSAIC_PHONE_DEMO").as_deref() == Ok("1")
}

pub fn history(now: i64) -> Vec<CallRecord> {
    let call = |number: &str, direction: Direction, missed: bool, ago: i64, duration: i64| CallRecord {
        number: number.into(),
        direction,
        missed,
        start: now - ago,
        duration,
    };
    vec![
        call("+55 67 99123-4567", Direction::In, true, 600, 0),
        call("+55 67 99123-4567", Direction::In, true, 1_500, 0),
        call("+55 67 98765-4321", Direction::Out, false, 3_600 * 2, 312),
        call("+55 67 3321-4567", Direction::In, false, 3_600 * 5, 95),
        call("+55 11 4004-0001", Direction::Out, false, 86_400, 640),
        call("+55 67 99123-4567", Direction::Out, false, 86_400 + 4_000, 48),
        call("+55 67 99988-7766", Direction::In, true, 86_400 * 2, 0),
        call("+55 67 3384-2020", Direction::In, false, 86_400 * 3, 180),
        call("+55 67 98765-4321", Direction::Out, false, 86_400 * 5, 1_260),
        call("+55 67 99123-4567", Direction::In, false, 86_400 * 9, 75),
    ]
}

pub fn contacts() -> Vec<Contact> {
    let contact = |first: &str, last: &str, company: &str, kind: &str, number: &str| Contact {
        first_name: first.into(),
        last_name: last.into(),
        company: company.into(),
        phones: vec![Phone { kind: kind.into(), number: number.into() }],
        photo: String::new(),
    };
    vec![
        contact("Ana", "Souza", "", "celular", "+55 67 99123-4567"),
        contact("Pedro", "Lima", "", "celular", "(67) 98765-4321"),
        contact("Mãe", "", "", "residencial", "67 3321-4567"),
        contact("", "", "Padaria Pão Quente", "comercial", "6733842020"),
    ]
}
