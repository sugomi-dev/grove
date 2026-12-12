//! TypeScript's content mapper: `typescript.contentMapper.exec` in `package.json` is the
//! command, word by word, that TypeScript runs to map files it cannot read itself, in
//! production.

use super::{Context, Contribution, Plugin};

pub struct ContentMapper;

impl Plugin for ContentMapper {
    fn name(&self) -> &'static str {
        "typescript-content-mapper"
    }

    fn enabled(&self, context: &Context) -> bool {
        !context.manifest["typescript"]["contentMapper"].is_null()
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let Some(words) = context.manifest["typescript"]["contentMapper"]["exec"].as_array() else {
            return;
        };
        let words: Option<Vec<String>> = words
            .iter()
            .map(|word| {
                let word = word.as_str()?;
                Some(match word.contains(char::is_whitespace) {
                    true => format!("\"{word}\""),
                    false => word.to_string(),
                })
            })
            .collect();
        contribution
            .production_scripts
            .extend(words.map(|words| words.join(" ")));
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn its_exec_is_a_production_command() {
        let dir = project(&[]);
        let mapper = |exec| json!({ "typescript": { "contentMapper": { "exec": exec } } });
        let found = setup(
            dir.path(),
            &declared(&[]),
            &mapper(json!(["node", "./map files.js"])),
        );
        assert_eq!(
            found.production_scripts,
            strings(&["node \"./map files.js\""])
        );
        for exec in [json!(["node", 1]), json!("node map.js")] {
            let found = setup(dir.path(), &declared(&[]), &mapper(exec));
            assert!(found.production_scripts.is_empty());
        }
    }
}
