//! pino: a transport is loaded by the name of its `target`, in a worker
//! (`pino.transport({ target: "pino-pretty" })`, `pino({ transport: { targets: [...] } })`): a
//! package, or a file of the project (`./transport.js`).

use super::{Context, Contribution, Plugin};

pub struct Pino;

impl Plugin for Pino {
    fn name(&self) -> &'static str {
        "pino"
    }

    fn contribute(&self, _context: &Context, contribution: &mut Contribution) {
        contribution
            .loaded_by_name
            .push((self.name().to_string(), "target".to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn transports_are_loaded_by_their_target() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["pino"]), &json!({}));
        assert_eq!(
            found.loaded_by_name,
            [("pino".to_string(), "target".to_string())]
        );
    }
}
