//! React Email: the templates in `emails/` (or in the `--dir` a script passes to its `email`
//! CLI) are entries the preview server renders, and `email dev`, `build` and `start` run that
//! server, a package of its own (`@react-email/ui`, `@react-email/preview-server` before 6).

use super::{Context, Contribution, Plugin};

pub struct ReactEmail;

/// The commands of the CLI that run the preview server.
const PREVIEW: &[&str] = &["dev", "build", "start"];

impl Plugin for ReactEmail {
    fn name(&self) -> &'static str {
        "react-email"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        for arguments in context.arguments("email") {
            contribution.packages.insert(self.name().into());
            if arguments
                .first()
                .is_some_and(|c| PREVIEW.contains(&c.as_str()))
            {
                for server in ["@react-email/ui", "@react-email/preview-server"] {
                    contribution.packages.insert(server.into());
                }
            }
            for (index, argument) in arguments.iter().enumerate() {
                let dir = match argument.split_once('=') {
                    Some(("--dir" | "-d", dir)) => Some(dir),
                    _ if ["--dir", "-d"].contains(&argument.as_str()) => {
                        arguments.get(index + 1).map(String::as_str)
                    }
                    _ => None,
                };
                if let Some(dir) = dir {
                    let dir = dir.trim_start_matches("./").trim_end_matches('/');
                    contribution.tests.push(format!("{dir}/**/*.tsx"));
                }
            }
        }
        contribution.tests.push("emails/**/*.tsx".into());
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn the_templates_and_the_preview_server_are_used() {
        let dir = project(&[]);
        let email = declared(&["react-email"]);
        let found = setup(dir.path(), &email, &json!({}));
        assert_eq!(found.tests, strings(&["emails/**/*.tsx"]));
        assert!(found.packages.is_empty());
        let manifest = json!({ "scripts": {
            "dev": "email dev --dir ./src/mail/ --port 3001",
            "build": "email build -d=templates",
            "export": "email export"
        } });
        let found = setup(dir.path(), &email, &manifest);
        assert_eq!(
            found.tests,
            strings(&["src/mail/**/*.tsx", "templates/**/*.tsx", "emails/**/*.tsx"])
        );
        assert_eq!(
            found.packages,
            declared(&[
                "@react-email/preview-server",
                "@react-email/ui",
                "react-email"
            ])
        );
    }
}
