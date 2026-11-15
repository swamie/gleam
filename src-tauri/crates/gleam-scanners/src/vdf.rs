//! Minimal parser for Valve's text KeyValues format (`.vdf` / `.acf`).
//!
//! Supports quoted and unquoted tokens, `\\` `\"` `\n` `\t` escapes, nested
//! blocks, `//` comments and `[$PLATFORM]` conditionals (which are ignored).
//! Keys are looked up case-insensitively, as Steam itself does.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Vdf {
    Str(String),
    Obj(Vec<(String, Vdf)>),
}

impl Vdf {
    /// First child with this key (case-insensitive).
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Obj(items) => items.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v),
            Vdf::Str(_) => None,
        }
    }

    /// Follows a path of keys.
    pub fn path(&self, keys: &[&str]) -> Option<&Vdf> {
        keys.iter().try_fold(self, |node, k| node.get(k))
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Vdf::Str(s) => Some(s),
            Vdf::Obj(_) => None,
        }
    }

    pub fn str_of(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Vdf::as_str)
    }

    pub fn entries(&self) -> &[(String, Vdf)] {
        match self {
            Vdf::Obj(items) => items,
            Vdf::Str(_) => &[],
        }
    }
}

#[derive(Debug, PartialEq)]
enum Tok {
    Str(String),
    Open,
    Close,
}

fn tokenize(src: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let mut chars = src.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(&c) = chars.peek() {
        match c {
            c if c.is_whitespace() => {
                chars.next();
            }
            '{' => {
                chars.next();
                out.push(Tok::Open);
            }
            '}' => {
                chars.next();
                out.push(Tok::Close);
            }
            '/' => {
                chars.next();
                if chars.peek() == Some(&'/') {
                    for c in chars.by_ref() {
                        if c == '\n' {
                            break;
                        }
                    }
                } else {
                    // A lone slash starts an unquoted token.
                    let mut s = String::from("/");
                    while let Some(&c) = chars.peek() {
                        if c.is_whitespace() || c == '{' || c == '}' || c == '"' {
                            break;
                        }
                        s.push(c);
                        chars.next();
                    }
                    out.push(Tok::Str(s));
                }
            }
            '[' => {
                // Conditional like [$WIN32]: skip.
                for c in chars.by_ref() {
                    if c == ']' {
                        break;
                    }
                }
            }
            '"' => {
                chars.next();
                let mut s = String::new();
                let mut closed = false;
                while let Some(c) = chars.next() {
                    match c {
                        '"' => {
                            closed = true;
                            break;
                        }
                        '\\' => match chars.next() {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some('\\') => s.push('\\'),
                            Some('"') => s.push('"'),
                            Some(other) => {
                                s.push('\\');
                                s.push(other);
                            }
                            None => s.push('\\'),
                        },
                        c => s.push(c),
                    }
                }
                if !closed {
                    return Err("unterminated string".into());
                }
                out.push(Tok::Str(s));
            }
            _ => {
                let mut s = String::new();
                while let Some(&c) = chars.peek() {
                    if c.is_whitespace() || c == '{' || c == '}' || c == '"' {
                        break;
                    }
                    s.push(c);
                    chars.next();
                }
                out.push(Tok::Str(s));
            }
        }
    }
    Ok(out)
}

/// Parses a whole document. The result is an object holding the top-level
/// key(s), e.g. `{"AppState": {...}}`.
pub fn parse(src: &str) -> Result<Vdf, String> {
    let toks = tokenize(src)?;
    let mut pos = 0;
    let root = parse_obj(&toks, &mut pos, true)?;
    Ok(root)
}

fn parse_obj(toks: &[Tok], pos: &mut usize, top: bool) -> Result<Vdf, String> {
    let mut items = Vec::new();
    loop {
        match toks.get(*pos) {
            None => {
                if top {
                    return Ok(Vdf::Obj(items));
                }
                return Err("unexpected end of input".into());
            }
            Some(Tok::Close) => {
                *pos += 1;
                if top {
                    return Err("unbalanced '}'".into());
                }
                return Ok(Vdf::Obj(items));
            }
            Some(Tok::Open) => return Err("unexpected '{'".into()),
            Some(Tok::Str(key)) => {
                *pos += 1;
                match toks.get(*pos) {
                    Some(Tok::Str(v)) => {
                        *pos += 1;
                        items.push((key.clone(), Vdf::Str(v.clone())));
                    }
                    Some(Tok::Open) => {
                        *pos += 1;
                        let child = parse_obj(toks, pos, false)?;
                        items.push((key.clone(), child));
                    }
                    _ => return Err(format!("key \"{key}\" has no value")),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_blocks_and_escapes() {
        let src = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		"say \"hi\""
		"apps"
		{
			"228980"		"500937930"
			"632360"		"4121259045"
		}
	}
	// a comment
	"1"	{ "path" "D:\\SteamLibrary" }
}
"#;
        let v = parse(src).unwrap();
        let lf = v.get("LibraryFolders").unwrap();
        assert_eq!(lf.path(&["0", "path"]).unwrap().as_str(), Some(r"C:\Program Files (x86)\Steam"));
        assert_eq!(lf.path(&["0", "label"]).unwrap().as_str(), Some(r#"say "hi""#));
        assert_eq!(lf.path(&["0", "apps"]).unwrap().entries().len(), 2);
        assert_eq!(lf.path(&["1", "path"]).unwrap().as_str(), Some(r"D:\SteamLibrary"));
    }

    #[test]
    fn unquoted_and_conditionals() {
        let v = parse("root { key value [$WIN32] other \"x\" }").unwrap();
        assert_eq!(v.path(&["root", "key"]).unwrap().as_str(), Some("value"));
        assert_eq!(v.path(&["root", "other"]).unwrap().as_str(), Some("x"));
    }

    #[test]
    fn rejects_broken_input() {
        assert!(parse("\"a\" { \"b\" \"c\" ").is_err());
        assert!(parse("\"a\" \"unterminated").is_err());
        assert!(parse("\"a\" }").is_err());
    }
}
