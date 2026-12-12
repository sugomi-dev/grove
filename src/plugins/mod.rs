//! Plugins: what a tool or framework (Jest, Vitest, Vite, React, Next.js, NestJS...) adds to
//! the graph by convention or through its configuration, which no `import` shows.
//!
//! Each plugin is compiled in and enables itself when `package.json` declares its package. A
//! plugin only reads files: it never runs the project's code. What all enabled plugins
//! contribute is added up before the checks run.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

mod angular;
mod astro;
mod aws_cdk;
mod buf;
mod bun;
mod capacitor;
mod chartjs_node_canvas;
mod ci;
mod commitizen;
mod compile;
mod content_mapper;
mod convex;
mod cucumber;
mod custom_elements;
mod docusaurus;
mod drizzle;
mod electron;
mod eleventy;
mod ember;
mod esbuild;
mod eve;
mod execa;
mod expo;
mod filesystem_routing;
mod firebase;
mod fumadocs;
mod gatsby;
mod graphql_codegen;
mod hooks;
mod jasmine;
mod jest;
mod karma;
mod knex;
mod maestro;
mod marko;
mod mcp;
mod mdx;
mod metro;
mod mikro_orm;
mod mise;
mod mocha;
mod moon;
mod msw;
mod nest;
mod netlify;
mod next;
mod nitro;
mod nodemon;
mod nuxt;
mod nuxt_i18n;
mod nx;
mod nyc;
mod oclif;
mod openclaw;
mod package_managers;
mod payload;
mod pino;
mod playwright;
mod playwright_ct;
mod pm2;
mod postcss;
mod preconstruct;
mod quasar;
mod qwik;
mod railway;
mod raycast;
mod react;
mod react_cosmos;
mod react_email;
mod react_native;
mod react_router;
mod relay;
mod remotion;
mod rspress;
mod rstest;
mod runners;
mod sentry;
mod sequelize;
mod serverless;
mod size_limit;
mod sst;
mod static_config;
mod stencil;
mod svelte;
mod svelte_package;
mod sveltekit;
mod swc;
mod tanstack_router;
mod taskfile;
mod tools;
mod trigger_dev;
mod typeorm;
mod typescript;
mod unbuild;
mod unocss;
mod unplugin;
mod varlock;
mod vike;
mod vite;
mod vite_plugins;
mod vitepress;
mod vitest;
mod vue;
mod webdriver_io;
mod wxt;
mod yaml;

pub use compile::{Compiled, Compiler};
pub use static_config::static_config;

/// What a plugin can read about the project.
pub struct Context<'a> {
    pub root: &'a Path,
    /// Every package `package.json` declares.
    pub declared: &'a BTreeSet<String>,
    /// The whole `package.json`.
    pub manifest: &'a Value,
    /// Every file of the repository, walked once for all the packages and plugins.
    pub files: &'a [std::path::PathBuf],
}

impl Context<'_> {
    /// The `scripts` of `package.json`, and each script another one runs with extra arguments,
    /// with them (`npm run unit -- --config x`: the `unit` script, then `--config x`).
    fn scripts(&self) -> Vec<String> {
        let Value::Object(scripts) = &self.manifest["scripts"] else {
            return Vec::new();
        };
        let mut found: Vec<String> = scripts
            .values()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        let forwarded: Vec<String> = found
            .iter()
            .flat_map(|script| crate::scripts::forwarded(script))
            .filter_map(|(name, arguments)| {
                let script = scripts.get(&name)?.as_str()?;
                let quoted: Vec<String> = arguments
                    .iter()
                    .map(|argument| match argument.contains(char::is_whitespace) {
                        true => format!("\"{argument}\""),
                        false => argument.clone(),
                    })
                    .collect();
                Some(format!("{script} {}", quoted.join(" ")))
            })
            .collect();
        found.extend(forwarded);
        found
    }

    /// The words a script runs `runner` with: its name, and in the tool's own repository the
    /// file its `bin` names (`node bin/mocha.js`).
    fn runner_words(&self, runner: &str) -> Vec<String> {
        let mut words = vec![runner.to_string()];
        if self.manifest["name"].as_str() == Some(runner) {
            let bin = match &self.manifest["bin"] {
                Value::String(path) => Some(path.as_str()),
                bins => bins[runner].as_str(),
            };
            words.extend(bin.map(|path| path.trim_start_matches("./").to_string()));
        }
        words
    }

    /// The arguments each command of the scripts passes to `runner`.
    fn arguments(&self, runner: &str) -> Vec<Vec<String>> {
        let words = self.runner_words(runner);
        self.scripts()
            .iter()
            .flat_map(|script| {
                words
                    .iter()
                    .flat_map(|word| crate::scripts::arguments(script, word))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The commands the scripts run through `binary` and one of its `subcommands`
    /// (`sst shell -- node x.js`, `firebase emulators:exec "npm test"`): the words after the
    /// subcommand, its flags and `--`. A flag takes the next word as its value unless it is one
    /// of `booleans` or has an `=`.
    fn wrapped(&self, binary: &str, subcommands: &[&str], booleans: &[&str]) -> Vec<Vec<String>> {
        self.arguments(binary)
            .into_iter()
            .filter_map(|arguments| {
                let (subcommand, mut rest) = arguments.split_first()?;
                if !subcommands.contains(&subcommand.as_str()) {
                    return None;
                }
                while let Some((word, after)) = rest.split_first() {
                    if word == "--" {
                        rest = after;
                        break;
                    }
                    let Some(flag) = word.strip_prefix('-') else {
                        break;
                    };
                    let boolean =
                        word.contains('=') || booleans.contains(&flag.trim_start_matches('-'));
                    rest = match boolean {
                        true => after,
                        false => after.get(1..).unwrap_or_default(),
                    };
                }
                (!rest.is_empty()).then(|| rest.to_vec())
            })
            .collect()
    }

    /// The configuration files the scripts pass to `runner` with `--config`.
    fn configs_passed_to(&self, runner: &str) -> Vec<String> {
        let words = self.runner_words(runner);
        self.scripts()
            .iter()
            .flat_map(|script| {
                words
                    .iter()
                    .flat_map(|word| crate::scripts::configs(script, word))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

/// What the enabled plugins add to the graph.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Contribution {
    /// Globs, relative to the root, of test files.
    pub tests: Vec<String>,
    /// Test code the tools load (their configuration, setup files), as specifiers relative to
    /// the root (`./jest.config.js`).
    pub files: Vec<String>,
    /// Packages the tools load by name (presets, environments, reporters, CLIs): used by tests
    /// and tooling.
    pub packages: BTreeSet<String>,
    /// Globs, relative to the root, of the production entries a framework starts from by
    /// convention (Next.js routes, the NestJS `main`).
    pub production: Vec<String>,
    /// Packages a framework loads in production without an `import` (its peer dependencies).
    pub production_packages: BTreeSet<String>,
    /// Directories, relative to the package, where a bundler looks up a specifier that starts
    /// with `/` (Vite's public directory and root), tried in order when no such file exists.
    pub absolute_roots: Vec<String>,
    /// Commands the tools run (Playwright's web servers), read like the `scripts` of
    /// `package.json` that run test code.
    pub scripts: Vec<String>,
    /// Commands the tools run in production (the content mapper TypeScript starts), read like
    /// the `scripts` of `package.json` that run production code.
    pub production_scripts: Vec<String>,
    /// Names a tool resolves itself (Jest's `moduleNameMapper` and `__mocks__`, Vite's
    /// `resolve.alias`), tried before a specifier is resolved as Node.js would.
    pub aliases: Vec<Alias>,
    /// By extension (`vue`), what turns a file the parser cannot read into the module it holds.
    /// Those files are part of the project; their imports are never reported, since the markup
    /// around the scripts can use them.
    pub compilers: BTreeMap<String, Compiler>,
    /// Libraries that require packages named in the arguments of a call: `(library, key)` says
    /// that the strings under `key`, in a call of what the library exports, are packages it
    /// loads (`new ChartJSNodeCanvas({ plugins: { modern: ["chartjs-plugin-x"] } })`).
    pub loaded_by_name: Vec<(String, String)>,
    /// Functions of libraries that run the command the code gives them, as
    /// `(library, function, binary)`: a call or a tagged template of `function` imported from
    /// `library` (or a global, when `library` is empty) runs its command (`` $`tsc` ``,
    /// `execa("tsx", ["x.ts"])`), after `binary` when there is one (`execaNode("x.js")` runs
    /// `node x.js`). The commands are read like the scripts of `package.json`.
    pub command_functions: Vec<(String, String, String)>,
    /// Decorators that register the exported class they decorate with a framework, which uses
    /// it without an import: `(library, decorator)` (`("lit", "customElement")`).
    pub registering: Vec<(String, String)>,
    /// The configuration files the options of the plugin contributing now name, read in place
    /// of the ones it looks for by name.
    configs: Vec<String>,
}

/// A name a tool maps to a file (`./src/lib/x`, relative to the package) or to a package.
#[derive(Debug, Clone)]
pub struct Alias {
    pattern: Pattern,
    target: String,
}

#[derive(Debug, Clone)]
enum Pattern {
    /// The name itself, or the name followed by a subpath (`@` matches `@/utils/a`).
    Prefix(String),
    /// A regular expression whose groups the target uses as `$1`.
    Regex(regex::Regex),
}

impl PartialEq for Alias {
    fn eq(&self, other: &Self) -> bool {
        let key = |alias: &Alias| match &alias.pattern {
            Pattern::Prefix(prefix) => format!("prefix:{prefix}"),
            Pattern::Regex(regex) => format!("regex:{}", regex.as_str()),
        };
        key(self) == key(other) && self.target == other.target
    }
}

impl Eq for Alias {}

impl Alias {
    /// What `specifier` becomes, if the alias matches it.
    pub fn apply(&self, specifier: &str) -> Option<String> {
        match &self.pattern {
            Pattern::Prefix(prefix) => {
                let rest = specifier.strip_prefix(prefix.as_str())?;
                (rest.is_empty() || rest.starts_with('/'))
                    .then(|| format!("{}{rest}", self.target.trim_end_matches('/')))
            }
            // The whole name becomes the target, with the groups it matched.
            Pattern::Regex(regex) => regex.captures(specifier).map(|groups| {
                let mut target = String::new();
                groups.expand(&self.target, &mut target);
                target
            }),
        }
    }
}

/// A tool or framework prunr knows.
pub trait Plugin {
    /// The plugin's name, which is also the package that enables it.
    fn name(&self) -> &'static str;

    /// Whether the project uses the tool: by default, when `package.json` declares the package.
    fn enabled(&self, context: &Context) -> bool {
        // Also in the tool's own repository, which does not declare itself.
        context.declared.contains(self.name())
            || context.manifest["name"].as_str() == Some(self.name())
    }

    /// Adds what the tool runs and loads.
    fn contribute(&self, context: &Context, contribution: &mut Contribution);
}

/// Every plugin, in the order they contribute.
pub const PLUGINS: &[&dyn Plugin] = &[
    &jest::Jest,
    &runners::Runners,
    &mocha::Mocha,
    &vitest::Vitest,
    &playwright::Playwright,
    &drizzle::DrizzleKit,
    &knex::Knex,
    &sequelize::SequelizeCli,
    &typeorm::TypeOrm,
    &pm2::Pm2,
    &nodemon::Nodemon,
    &serverless::Serverless,
    &nx::Nx,
    &graphql_codegen::GraphqlCodegen,
    &docusaurus::Docusaurus,
    &gatsby::Gatsby,
    &eleventy::Eleventy,
    &sentry::SentryNext,
    &electron::Electron,
    &electron::ElectronBuilder,
    &expo::Expo,
    &postcss::PostCss,
    &vite::Vite,
    &react::React,
    &typescript::TypeScript,
    &next::Next,
    &nest::Nest,
    &vue::Vue,
    &svelte::Svelte,
    &astro::Astro,
    &mdx::Mdx,
    &sveltekit::SvelteKit,
    &nuxt::Nuxt,
    &react_router::ReactRouter,
    &vitepress::VitePress,
    &angular::Angular,
    &chartjs_node_canvas::ChartJsNodeCanvas,
    &tools::ESLINT,
    &tools::PRETTIER,
    &tools::BABEL,
    &tools::COMMITLINT,
    &tools::TAILWIND,
    &tools::STORYBOOK,
    &tools::CYPRESS,
    &tools::HUSKY,
    &tools::LINT_STAGED,
    &tools::PRISMA,
    &tools::TSUP,
    &tools::ROLLUP,
    &tools::WEBPACK,
    &tools::RSPACK,
    &tools::RSBUILD,
    &tools::WRANGLER,
    &tools::BIOME,
    &tools::OXLINT,
    &tools::STRYKER,
    &tools::C8,
    &tools::TYPEDOC,
    &tools::CHANGESETS,
    &tools::SEMANTIC_RELEASE,
    &tools::LEFTHOOK,
    &tools::TURBO,
    &tools::LERNA,
    &tools::RELEASE_IT,
    // build tools, bundlers and code generators
    &esbuild::Esbuild,
    &tools::PARCEL,
    &tools::ROLLDOWN,
    &tools::RSLIB,
    &tools::TSDOWN,
    &unbuild::Unbuild,
    &preconstruct::Preconstruct,
    &swc::Swc,
    &tools::SVGO,
    &tools::SVGR,
    &tools::PURGECSS,
    &tools::PANDA,
    &unocss::UnoCss,
    &tools::BUMPP,
    &tools::CHANGELOGEN,
    &tools::CHANGELOGITHUB,
    &tools::PLOP,
    &tools::CREATE_TYPESCRIPT_APP,
    &content_mapper::ContentMapper,
    &vite::VitePlus,
    &buf::Buf,
    &tools::OPENAPI_TS,
    &tools::ORVAL,
    &tools::KYSELY_CODEGEN,
    &relay::Relay,
    &tools::I18NEXT_PARSER,
    &tools::LINGUI,
    // React, mobile, Astro and documentation sites
    &tanstack_router::TanStackRouter,
    &filesystem_routing::FilesystemRouting,
    &react_email::ReactEmail,
    &remotion::Remotion,
    &react_native::ReactNative,
    &metro::Metro,
    &electron::ElectronForge,
    &rspress::Rspress,
    &fumadocs::Fumadocs,
    &tools::EXPRESSIVE_CODE,
    &tools::LUNARIA,
    &cucumber::Cucumber,
    &jasmine::Jasmine,
    &karma::Karma,
    &nyc::Nyc,
    &playwright_ct::PlaywrightCt,
    &webdriver_io::WebdriverIo,
    &maestro::Maestro,
    &msw::Msw,
    &rstest::Rstest,
    &react_cosmos::ReactCosmos,
    &size_limit::SizeLimit,
    &commitizen::Commitizen,
    &tools::EVALITE,
    &tools::WEB_TEST_RUNNER,
    &tools::LOST_PIXEL,
    &tools::LADLE,
    &tools::DANGER,
    &tools::DEPENDENCY_CRUISER,
    &tools::CSPELL,
    &tools::MARKDOWNLINT,
    &tools::MARKDOWNLINT_CLI2,
    &tools::MDXLINT,
    &tools::REMARK,
    &tools::TEXTLINT,
    &tools::STYLELINT,
    &tools::LINTHTML,
    &tools::EMBER_TEMPLATE_LINT,
    &tools::LOCKFILE_LINT,
    &tools::NPM_PACKAGE_JSON_LINT,
    &tools::SYNCPACK,
    &tools::XO,
    &tools::RSLINT,
    &tools::OXFMT,
    // scripts, runners and hooks
    &bun::Bun,
    &tools::NODE_MODULES_INSPECTOR,
    &tools::WIREIT,
    &moon::Moon,
    &taskfile::Taskfile,
    &mise::Mise,
    &package_managers::Pnpm,
    &package_managers::Yarn,
    &ci::GithubActions,
    &ci::Travis,
    &railway::Railway,
    &hooks::PreCommit,
    &hooks::GitHooks,
    &tools::SIMPLE_GIT_HOOKS,
    &tools::YORKIE,
    &tools::NANO_STAGED,
    &execa::Execa,
    &execa::NanoSpawn,
    &execa::Zx,
    &aws_cdk::AwsCdk,
    &sst::Sst,
    &firebase::Firebase,
    &netlify::Netlify,
    &tools::VERCEL,
    &convex::Convex,
    &tools::HARDHAT,
    &mikro_orm::MikroOrm,
    &oclif::Oclif,
    &serverless::Osls,
    &payload::Payload,
    &tools::SANITY,
    &tools::MASTRA,
    &mcp::Mcp,
    &eve::Eve,
    &tools::FLUE,
    &openclaw::OpenClaw,
    &pino::Pino,
    &tools::TEMPORAL,
    &trigger_dev::TriggerDev,
    &raycast::Raycast,
    &tools::TAURI,
    &capacitor::Capacitor,
    &varlock::Varlock,
    // Vite and Vue ecosystem and web frameworks
    &vite_plugins::Pages,
    &vite_plugins::Layouts,
    &vite_plugins::Pwa,
    &vite_plugins::Laravel,
    &vite_plugins::Icons,
    &tools::VITE_PWA_ASSETS_GENERATOR,
    &unplugin::VueComponents,
    &unplugin::AutoImport,
    &unplugin::VueRouter,
    &unplugin::VueMarkdown,
    &vite_plugins::Solid,
    &quasar::Quasar,
    &qwik::Qwik,
    &vike::Vike,
    &nitro::Nitro,
    &wxt::Wxt,
    &nuxt_i18n::NuxtI18n,
    &custom_elements::LIT,
    &custom_elements::FAST,
    &custom_elements::CATALYST,
    &stencil::Stencil,
    &ember::Ember,
    &marko::Marko,
    &svelte_package::SveltePackage,
];

/// What the plugins enabled in the project contribute. `settings` turns a plugin off or on by
/// name, whatever the project declares, and its options name its configuration files (read in
/// place of the ones it looks for) and entries.
pub fn contribution(context: &Context, settings: &crate::config::Plugins) -> Contribution {
    let mut contribution = Contribution::default();
    for plugin in PLUGINS {
        let setting = settings.get(plugin.name());
        if !setting.map_or_else(|| plugin.enabled(context), |s| s.enabled()) {
            continue;
        }
        let options = setting.and_then(|s| s.options());
        contribution.configs = options.map(|o| o.config.clone()).unwrap_or_default();
        plugin.contribute(context, &mut contribution);
        contribution.configs.clear();
        for glob in options.into_iter().flat_map(|o| &o.entry) {
            match glob.strip_suffix('!') {
                Some(glob) => contribution.production.push(glob.to_string()),
                None => contribution.tests.push(glob.to_string()),
            }
        }
    }
    contribution
}

/// The folders that hold only test code when a runner reads specs from them.
const TEST_FOLDERS: &[&str] = &["test", "tests", "__tests__", "spec", "e2e", "test-d"];

/// The extensions a configuration file can have, in the order tools look for them.
const CONFIG_EXTENSIONS: &[&str] = &["js", "ts", "mjs", "cjs", "mts", "cts", "json"];

/// A relative path with `.` and `..` resolved and `/` separators.
pub(super) fn normalize(path: &Path) -> String {
    let mut parts: Vec<String> = Vec::new();
    for part in path.components() {
        match part {
            std::path::Component::ParentDir => {
                parts.pop();
            }
            std::path::Component::Normal(part) => parts.push(part.to_string_lossy().into()),
            _ => {}
        }
    }
    parts.join("/")
}

/// The extensions of source files, in the order a file is looked for under another one.
const SOURCE_EXTENSIONS: &[&str] = &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

/// The source file a path a configuration names stands for, relative to the root: the file
/// itself, else one with a source extension in place of its own (or of none: `src/handler`),
/// also in the sources when the path is in a build folder (`dist/server.js`: `src/server.ts`).
pub(super) fn source_file(root: &Path, path: &str) -> Option<String> {
    let path = normalize(Path::new(path));
    crate::project::from_build(&path)
        .into_iter()
        .find_map(|candidate| {
            if root.join(&candidate).is_file() {
                return Some(candidate);
            }
            let stem = match candidate.rsplit_once('.') {
                Some((stem, extension)) if SOURCE_EXTENSIONS.contains(&extension) => stem,
                _ => &candidate,
            };
            SOURCE_EXTENSIONS
                .iter()
                .map(|extension| format!("{stem}.{extension}"))
                .find(|file| root.join(file).is_file())
        })
}

/// The glob of everything in a folder a configuration names (`./db/migrations/**`).
pub(super) fn folder(path: &str) -> String {
    format!("{}/**", normalize(Path::new(path)))
}

/// A path a tool's configuration gives in a build folder (`./build/compiled/test/**`), in the
/// source it is compiled from: without the build folder and the folders after it that do not
/// exist (`test/**`). Any other path, as it is, without its leading `./`.
pub(super) fn from_source(root: &Path, path: &str) -> String {
    let path = path.trim_start_matches("./");
    let mut segments: Vec<&str> = path.split('/').collect();
    if segments.len() < 2 || !crate::project::BUILD_FOLDERS.contains(&segments[0]) {
        return path.to_string();
    }
    segments.remove(0);
    while segments.len() > 1 && !root.join(segments[0]).is_dir() {
        segments.remove(0);
    }
    segments.join("/")
}

/// The strings an option holds: itself, or each item of an array; an item can be a
/// `[name, options]` pair.
pub(crate) fn names(option: &Value) -> Vec<&str> {
    let items = match option {
        Value::Array(items) => items.iter().collect(),
        option => vec![option],
    };
    items
        .into_iter()
        .filter_map(|item| match item {
            Value::Array(pair) => pair.first()?.as_str(),
            item => item.as_str(),
        })
        .collect()
}

impl Contribution {
    /// The configuration in the file `name` (relative to `root`), recorded as a file the tool
    /// loads. `None` when there is no such file; `Null` when it cannot be read statically.
    fn read(&mut self, root: &Path, name: &str) -> Option<Value> {
        let name = name.trim_start_matches("./");
        let source = std::fs::read_to_string(root.join(name)).ok()?;
        let file = format!("./{name}");
        if !self.files.contains(&file) {
            self.files.push(file);
        }
        let config = if name.ends_with(".json") {
            serde_json::from_str(&source).ok()
        } else {
            static_config(&source, Path::new(name))
        };
        Some(config.unwrap_or_default())
    }

    /// A module a tool loads (relative to `root`), which can be hidden (`.pnpmfile.cjs`,
    /// `.githooks/pre-push/check.js`) and so not one of the project's files: recorded as a file
    /// the tool loads, and what it requires is used too.
    fn module(&mut self, root: &Path, name: &str) {
        let Ok(source) = std::fs::read_to_string(root.join(name)) else {
            return;
        };
        self.files.push(format!("./{name}"));
        let requires = crate::facts::analyze(&source, Path::new(name))
            .map(|facts| facts.requires)
            .unwrap_or_default();
        let folder = Path::new(name).parent().unwrap_or(Path::new(""));
        for require in requires {
            let specifier = require.specifier;
            if specifier.starts_with('.') {
                self.files
                    .push(format!("./{}", normalize(&folder.join(&specifier))));
            } else if !nodejs_built_in_modules::is_nodejs_builtin_module(&specifier) {
                self.reference(&specifier);
            }
        }
    }

    /// The first configuration file named `<stem>.<extension>` at `root`, read as [`Self::read`]
    /// does; with options that name configuration files, the first of those that exists.
    fn config_file(&mut self, root: &Path, stems: &[&str]) -> Option<Value> {
        if !self.configs.is_empty() {
            let configs = self.configs.clone();
            return configs.iter().find_map(|name| self.read(root, name));
        }
        stems.iter().find_map(|stem| {
            CONFIG_EXTENSIONS
                .iter()
                .find_map(|extension| self.read(root, &format!("{stem}.{extension}")))
        })
    }

    /// A file (`./x`, `/x`, `<rootDir>/x`) or a package the configuration names.
    fn reference(&mut self, name: &str) {
        let name = match name.strip_prefix("<rootDir>/") {
            Some(path) => format!("./{path}"),
            None => name.to_string(),
        };
        if name.starts_with(['.', '/']) {
            self.files.push(name);
        } else {
            self.packages
                .insert(sugomi_core::resolve::package_name(&name).to_string());
        }
    }

    /// The test files the arguments of a runner name (a folder, a file, a glob), or `defaults`
    /// when they name none. An argument names a path only if it exists or has glob characters:
    /// the values of flags (`--reporter spec`, `--import tsx`) do not.
    fn test_arguments(&mut self, root: &Path, arguments: &[String], defaults: &[&str]) {
        let named: Vec<String> = arguments
            .iter()
            .filter(|argument| !argument.starts_with('-'))
            .map(|argument| argument.trim_start_matches("./").trim_end_matches('/'))
            .filter_map(|path| {
                if root.join(path).is_dir() {
                    Some(format!("{path}/**"))
                } else if root.join(path).is_file() || path.contains(['*', '?', '{']) {
                    Some(path.to_string())
                } else {
                    None
                }
            })
            .collect();
        // A test folder the runner reads specs from holds test code only: helpers, fixtures.
        let folders: Vec<String> = named
            .iter()
            .filter_map(|path| path.split('/').next())
            .filter(|folder| TEST_FOLDERS.contains(folder))
            .map(|folder| format!("{folder}/**"))
            .collect();
        if named.is_empty() {
            self.tests
                .extend(defaults.iter().map(|glob| glob.to_string()));
        } else {
            self.tests.extend(named);
        }
        for folder in folders {
            if !self.tests.contains(&folder) {
                self.tests.push(folder);
            }
        }
    }

    /// The production entries among the arguments a script passes to a bundler (`esbuild
    /// src/app.ts --bundle`): the words that are files or globs, not its flags or their values.
    fn entry_arguments(&mut self, root: &Path, arguments: &[String]) {
        let entries = arguments
            .iter()
            .filter(|argument| !argument.starts_with('-'))
            .map(|argument| argument.trim_start_matches("./"))
            .filter_map(|path| match root.join(path).is_file() {
                true => Some(globset::escape(path)),
                false => path.contains(['*', '?', '{']).then(|| path.to_string()),
            });
        self.production.extend(entries);
    }

    /// An alias for a name and the names under it.
    fn alias(&mut self, name: &str, target: &str) {
        self.aliases.push(Alias {
            pattern: Pattern::Prefix(name.to_string()),
            target: target.to_string(),
        });
    }

    /// An alias for the names a regular expression matches; one that does not compile is none.
    fn alias_regex(&mut self, pattern: &str, target: &str) {
        // `$1a` would be a group named `1a` for the regex crate; `${1}a` is not.
        let groups = regex::Regex::new(r"\$(\d+)").expect("the pattern compiles");
        let target = groups.replace_all(target, "$${$1}").into_owned();
        if let Ok(regex) = regex::Regex::new(pattern) {
            self.aliases.push(Alias {
                pattern: Pattern::Regex(regex),
                target,
            });
        }
    }

    /// The test globs an option lists, or `defaults` when it lists none.
    fn tests(&mut self, patterns: &Value, defaults: &[&str]) {
        let patterns: Vec<String> = names(patterns)
            .into_iter()
            .filter(|pattern| !pattern.starts_with('!'))
            .map(|pattern| pattern.trim_start_matches("<rootDir>/").to_string())
            .collect();
        if patterns.is_empty() {
            self.tests.extend(defaults.iter().map(|d| d.to_string()));
        } else {
            self.tests.extend(patterns);
        }
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    pub fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, content) in files {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }
        dir
    }

    pub fn declared(packages: &[&str]) -> BTreeSet<String> {
        packages.iter().map(|p| p.to_string()).collect()
    }

    pub fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    /// What the plugins contribute for a project with these packages and `package.json`.
    pub fn setup(root: &Path, packages: &BTreeSet<String>, manifest: &Value) -> Contribution {
        contribution(
            &Context {
                root,
                declared: packages,
                manifest,
                files: &sugomi_core::walk::files(root),
            },
            &BTreeMap::new(),
        )
    }

    pub const JEST_DEFAULTS: &[&str] = &[
        "**/__mocks__/**",
        "**/__tests__/**",
        "**/*.test.*",
        "**/*.spec.*",
        "**/test.*",
        "**/spec.*",
    ];
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
    use serde_json::json;

    #[test]
    fn every_plugin_is_named_after_its_package() {
        let names: Vec<&str> = PLUGINS.iter().map(|plugin| plugin.name()).collect();
        assert_eq!(
            names,
            [
                "jest",
                "test-runners",
                "mocha",
                "vitest",
                "@playwright/test",
                "drizzle-kit",
                "knex",
                "sequelize-cli",
                "typeorm",
                "pm2",
                "nodemon",
                "serverless",
                "nx",
                "@graphql-codegen/cli",
                "@docusaurus/core",
                "gatsby",
                "@11ty/eleventy",
                "@sentry/nextjs",
                "electron",
                "electron-builder",
                "expo",
                "postcss",
                "vite",
                "react",
                "typescript",
                "next",
                "@nestjs/core",
                "vue",
                "svelte",
                "astro",
                "@mdx-js/mdx",
                "@sveltejs/kit",
                "nuxt",
                "@react-router/dev",
                "vitepress",
                "@angular/core",
                "chartjs-node-canvas",
                "eslint",
                "prettier",
                "@babel/core",
                "@commitlint/cli",
                "tailwindcss",
                "storybook",
                "cypress",
                "husky",
                "lint-staged",
                "prisma",
                "tsup",
                "rollup",
                "webpack",
                "@rspack/cli",
                "@rsbuild/core",
                "wrangler",
                "@biomejs/biome",
                "oxlint",
                "@stryker-mutator/core",
                "c8",
                "typedoc",
                "@changesets/cli",
                "semantic-release",
                "lefthook",
                "turbo",
                "lerna",
                "release-it",
                // build tools, bundlers and code generators
                "esbuild",
                "parcel",
                "rolldown",
                "@rslib/core",
                "tsdown",
                "unbuild",
                "@preconstruct/cli",
                "@swc/core",
                "svgo",
                "@svgr/cli",
                "purgecss",
                "@pandacss/dev",
                "unocss",
                "bumpp",
                "changelogen",
                "changelogithub",
                "plop",
                "create-typescript-app",
                "typescript-content-mapper",
                "vite-plus",
                "@bufbuild/buf",
                "@hey-api/openapi-ts",
                "orval",
                "kysely-codegen",
                "relay-compiler",
                "i18next-parser",
                "@lingui/cli",
                "@tanstack/react-router",
                "filesystem-routing",
                "react-email",
                "remotion",
                "react-native",
                "metro",
                "@electron-forge/cli",
                "@rspress/core",
                "fumadocs-mdx",
                "astro-expressive-code",
                "@lunariajs/core",
                "@cucumber/cucumber",
                "jasmine",
                "karma",
                "nyc",
                "playwright-ct",
                "@wdio/cli",
                "maestro",
                "msw",
                "@rstest/core",
                "react-cosmos",
                "size-limit",
                "commitizen",
                "evalite",
                "@web/test-runner",
                "lost-pixel",
                "@ladle/react",
                "danger",
                "dependency-cruiser",
                "cspell",
                "markdownlint-cli",
                "markdownlint-cli2",
                "mdxlint",
                "remark-cli",
                "textlint",
                "stylelint",
                "@linthtml/linthtml",
                "ember-template-lint",
                "lockfile-lint",
                "npm-package-json-lint",
                "syncpack",
                "xo",
                "@rslint/core",
                "oxfmt",
                // scripts, runners and hooks
                "bun",
                "node-modules-inspector",
                "wireit",
                "@moonrepo/cli",
                "taskfile",
                "mise",
                "pnpm",
                "yarn",
                "github-actions",
                "travis",
                "railway",
                "pre-commit",
                "git-hooks",
                "simple-git-hooks",
                "yorkie",
                "nano-staged",
                "execa",
                "nano-spawn",
                "zx",
                "aws-cdk",
                "sst",
                "firebase-tools",
                "netlify-cli",
                "@vercel/config",
                "convex",
                "hardhat",
                "@mikro-orm/core",
                "oclif",
                "osls",
                "payload",
                "sanity",
                "mastra",
                "mcp",
                "eve",
                "@flue/runtime",
                "openclaw",
                "pino",
                "@temporalio/worker",
                "@trigger.dev/sdk",
                "@raycast/api",
                "@tauri-apps/cli",
                "@capacitor/core",
                "varlock",
                // Vite and Vue ecosystem and web frameworks
                "vite-plugin-pages",
                "vite-plugin-vue-layouts-next",
                "vite-plugin-pwa",
                "laravel-vite-plugin",
                "unplugin-icons",
                "@vite-pwa/assets-generator",
                "unplugin-vue-components",
                "unplugin-auto-import",
                "unplugin-vue-router",
                "unplugin-vue-markdown",
                "@solidjs/vite-plugin",
                "@quasar/app-vite",
                "@builder.io/qwik",
                "vike",
                "nitropack",
                "wxt",
                "@nuxtjs/i18n",
                "lit",
                "@microsoft/fast-element",
                "@github/catalyst",
                "@stencil/core",
                "ember-cli",
                "marko",
                "@sveltejs/package",
            ]
        );
    }

    #[test]
    fn a_tool_repository_enables_its_own_plugin() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&[]), &json!({ "name": "mocha" }));
        assert_eq!(found.tests, strings(&["test/*.*"]));
    }

    #[test]
    fn compilers_are_equal_when_they_are_the_same_function() {
        let a = Compiler(|source: &str| Compiled {
            source: source.to_string(),
            typescript: false,
        });
        assert_eq!(a, a);
        let b = Compiler(|_: &str| Compiled {
            source: String::new(),
            typescript: true,
        });
        assert_ne!(a, b);
        assert_eq!((b.0)("x").source, "");
        assert_eq!((a.0)("y").source, "y");
    }

    #[test]
    fn aliases_are_equal_when_their_pattern_and_target_are() {
        let mut a = Contribution::default();
        a.alias("@", "./src");
        a.alias_regex("^x$", "./x");
        let b = Contribution {
            aliases: a.aliases.clone(),
            ..Contribution::default()
        };
        assert_eq!(a, b);
        let mut c = Contribution::default();
        c.alias("@", "./lib");
        c.alias_regex("^y$", "./x");
        assert_ne!(a, c);
    }

    #[test]
    fn without_a_known_package_no_plugin_contributes() {
        let dir = project(&[("jest.config.js", "module.exports = {};")]);
        assert_eq!(
            setup(dir.path(), &declared(&["left-pad"]), &json!({})),
            Contribution::default()
        );
    }
    #[test]
    fn a_config_a_script_passes_is_read_too() {
        let dir = project(&[
            ("jest.config.js", "module.exports = {};"),
            (
                "jest.e2e.config.js",
                r#"module.exports = { testMatch: ["e2e/**/*.js"] };"#,
            ),
            (
                "vitest.bench.json",
                r#"{ "test": { "include": ["bench/**"] } }"#,
            ),
        ]);
        let manifest = json!({
            "scripts": {
                "e2e": "jest --config jest.e2e.config.js",
                "bench": "vitest -c vitest.bench.json",
                "gone": "jest --config ./gone.js && vitest -c gone.ts",
                "again": "jest --config jest.config.js",
                "other": 1
            }
        });
        let found = setup(dir.path(), &declared(&["jest", "vitest"]), &manifest);
        assert_eq!(
            found.files,
            strings(&[
                "./jest.config.js",
                "./jest.e2e.config.js",
                "./vitest.bench.json"
            ])
        );
        assert!(found.tests.contains(&"e2e/**/*.js".to_string()));
        assert!(found.tests.contains(&"bench/**".to_string()));
    }

    #[test]
    fn jest_and_vitest_add_up() {
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["jest", "vitest"]), &json!({}));
        assert_eq!(found.tests.len(), JEST_DEFAULTS.len() + 1);
    }
}
