//! The values some keys of a YAML file hold, at any depth, as far as the files of task runners
//! and CI services use them to write commands. Line by line, without a YAML parser.

/// The values each occurrence of `keys` holds: the scalar on the key's line (`run: npm test`),
/// a block scalar under it (`run: |` and its indented lines, as one text), or the items of a
/// list (`[a, b]`, or `- a` lines under it). An item that is a map (`- cmd: x`) gives the value
/// of one of `keys`. Unquoted, without comments.
pub(super) fn values(source: &str, keys: &[&str]) -> Vec<Vec<String>> {
    let lines: Vec<&str> = source.lines().collect();
    let mut found = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        index += 1;
        let Some((indent, key, value)) = entry(line) else {
            continue;
        };
        if !keys.contains(&key) {
            continue;
        }
        let value = uncomment(value).trim();
        if value.starts_with(['|', '>']) {
            let folded = value.starts_with('>');
            let block = block(&lines, &mut index, indent);
            found.push(vec![block.join(if folded { " " } else { "\n" })]);
        } else if let Some(items) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            let items = items
                .split(',')
                .map(unquote)
                .filter(|item| !item.is_empty());
            found.push(items.collect());
        } else if value.is_empty() {
            found.push(list(&lines, &mut index, indent, keys));
        } else {
            found.push(vec![unquote(value)]);
        }
    }
    found
}

/// The keys of the maps under each occurrence of `key`, at any depth: the packages under
/// `peerDependencies:` in `packageExtensions`.
pub(super) fn children(source: &str, key: &str) -> Vec<String> {
    let mut found = Vec::new();
    // The indentation of the key whose map is being read, and that of its keys.
    let mut map: Option<(usize, Option<usize>)> = None;
    for line in source.lines() {
        let Some((indent, name, value)) = entry(line) else {
            continue;
        };
        if let Some((parent, child)) = map {
            if indent > parent && child.is_none_or(|child| child == indent) {
                map = Some((parent, Some(indent)));
                found.push(name.to_string());
                continue;
            }
            if indent <= parent {
                map = None;
            }
        }
        if name == key && uncomment(value).trim().is_empty() {
            map = Some((indent, None));
        }
    }
    found
}

/// The indentation, key and rest of a `key: value` line, also as the first entry of a list
/// item (`- run: x`, indented past its dash).
fn entry(line: &str) -> Option<(usize, &str, &str)> {
    let trimmed = line.trim_start();
    if trimmed.starts_with('#') {
        return None;
    }
    let mut indent = line.len() - trimmed.len();
    let trimmed = match trimmed.strip_prefix("- ") {
        Some(item) => {
            indent += 2;
            item.trim_start()
        }
        None => trimmed,
    };
    let (key, value) = trimmed.split_once(':')?;
    let key = key.trim().trim_matches(['"', '\'']);
    Some((indent, key, value))
}

/// The lines indented past `indent` from `index` on, without that indentation, up to the first
/// line that is not; blank lines in between are kept.
fn block(lines: &[&str], index: &mut usize, indent: usize) -> Vec<String> {
    let mut found = Vec::new();
    let mut margin = None;
    while let Some(line) = lines.get(*index) {
        let trimmed = line.trim_start();
        let depth = line.len() - trimmed.len();
        if !trimmed.is_empty() && depth <= indent {
            break;
        }
        *index += 1;
        let margin = *margin.get_or_insert(depth);
        found.push(line.get(margin..).unwrap_or_default().to_string());
    }
    while found.last().is_some_and(|line| line.trim().is_empty()) {
        found.pop();
    }
    found
}

/// The items of the block list under a key at `indent`, from `index` on.
fn list(lines: &[&str], index: &mut usize, indent: usize, keys: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    while let Some(line) = lines.get(*index) {
        let trimmed = line.trim_start();
        let depth = line.len() - trimmed.len();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            *index += 1;
            continue;
        }
        if depth < indent {
            break;
        }
        let Some(item) = trimmed.strip_prefix("- ").or(trimmed.strip_prefix('-')) else {
            // A map under the key, or the options of an item.
            if depth == indent {
                break;
            }
            *index += 1;
            continue;
        };
        *index += 1;
        let item = uncomment(item).trim();
        if item.starts_with(['|', '>']) {
            let folded = item.starts_with('>');
            let block = block(lines, index, depth);
            found.push(block.join(if folded { " " } else { "\n" }));
            continue;
        }
        match entry(item) {
            Some((_, key, value)) if keys.contains(&key) => found.push(unquote(value)),
            None if !item.is_empty() => found.push(unquote(item)),
            _ => {}
        }
    }
    found
}

/// A value without the comment after it.
fn uncomment(value: &str) -> &str {
    value.split(" #").next().unwrap_or_default()
}

fn unquote(value: &str) -> String {
    let value = uncomment(value).trim();
    let quoted = value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')));
    match quoted {
        true => value[1..value.len() - 1].to_string(),
        false => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::values;

    fn strings(groups: &[&[&str]]) -> Vec<Vec<String>> {
        groups
            .iter()
            .map(|group| group.iter().map(|item| item.to_string()).collect())
            .collect()
    }

    #[test]
    fn scalars_blocks_and_lists_at_any_depth() {
        let source = "\
# a comment
jobs:
  test:
    steps:
      - uses: actions/checkout@v4
      - run: npm test # the tests
      - name: build
        run: |
          npm run build

          node scripts/x.js

      - run: >
          tsc
          -p .
tasks:
  a:
    cmds:
      - eslint .
      # skipped
      - cmd: 'node a.js'
      - task: other
      - |
        node b.js
      -
    cmd: [node, \"c.js\", ]
  b:
    cmds:
      x: 1
other: 1
";
        assert_eq!(
            values(source, &["run", "cmds", "cmd"]),
            strings(&[
                &["npm test"],
                &["npm run build\n\nnode scripts/x.js"],
                &["tsc -p ."],
                &["eslint .", "node a.js", "node b.js"],
                &["node", "c.js"],
                &[],
            ])
        );
    }

    #[test]
    fn children_are_the_keys_of_the_maps_under_a_key() {
        let source = "packageExtensions:\n  \"a@1\":\n    peerDependencies:\n      b: \"*\"\n\
                      # c\n      '@c/d': 1\n        nested: 1\n    other: 1\n  e@*:\n    \
                      peerDependencies:\n      f: 1\npeerDependencies: {}\n";
        assert_eq!(
            super::children(source, "peerDependencies"),
            ["b", "@c/d", "f"]
        );
    }

    #[test]
    fn a_list_ends_with_its_key_and_quotes_are_dropped() {
        let source = "a:\n  - x\nb: 1\nc: \"\"\nd: '\"y'\n";
        assert_eq!(
            values(source, &["a", "c", "d"]),
            strings(&[&["x"], &[""], &["\"y"]])
        );
    }
}
