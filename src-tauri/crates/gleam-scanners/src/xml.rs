//! A tiny, forgiving XML reader: enough for `MicrosoftGame.config` and
//! `appxmanifest.xml` (elements, attributes, text). Comments, processing
//! instructions, DOCTYPE and CDATA are skipped; namespaces prefixes are kept
//! as part of the name and can be ignored with [`local`].

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Element>,
    pub text: String,
}

impl Element {
    /// Attribute by local name, case-insensitive.
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| local(k).eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    /// Direct children with this local name, case-insensitive.
    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> + 'a {
        self.children.iter().filter(move |c| local(&c.name).eq_ignore_ascii_case(name))
    }

    pub fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find(|c| local(&c.name).eq_ignore_ascii_case(name))
    }

    /// Trimmed text of a direct child, `None` when missing or empty.
    pub fn child_text(&self, name: &str) -> Option<&str> {
        self.child(name).map(|c| c.text.trim()).filter(|s| !s.is_empty())
    }
}

/// `uap:VisualElements` -> `VisualElements`.
pub fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|&e| e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..end];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => ent
                .strip_prefix("#x")
                .or_else(|| ent.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn parse_attrs(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let start = i;
        while i < b.len() && b[i] != b'=' && !b[i].is_ascii_whitespace() {
            i += 1;
        }
        let name = &s[start..i];
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() || b[i] != b'=' {
            if name.is_empty() {
                i += 1;
            }
            continue;
        }
        i += 1;
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let q = b[i];
        if q != b'"' && q != b'\'' {
            continue;
        }
        i += 1;
        let vstart = i;
        while i < b.len() && b[i] != q {
            i += 1;
        }
        out.push((name.to_string(), unescape(&s[vstart..i.min(b.len())])));
        i += 1;
    }
    out
}

/// Parses a document and returns its root element.
pub fn parse(src: &str) -> Option<Element> {
    let src = src.trim_start_matches('\u{feff}');
    let mut stack: Vec<Element> = Vec::new();
    let mut root: Option<Element> = None;
    let mut rest = src;
    while !rest.is_empty() {
        let Some(lt) = rest.find('<') else { break };
        if lt > 0 {
            if let Some(top) = stack.last_mut() {
                top.text.push_str(&unescape(&rest[..lt]));
            }
        }
        rest = &rest[lt..];
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.find("-->").map(|e| &r[e + 3..]).unwrap_or("");
            continue;
        }
        if let Some(r) = rest.strip_prefix("<![CDATA[") {
            let end = r.find("]]>").unwrap_or(r.len());
            if let Some(top) = stack.last_mut() {
                top.text.push_str(&r[..end]);
            }
            rest = r.get(end + 3..).unwrap_or("");
            continue;
        }
        if rest.starts_with("<?") || rest.starts_with("<!") {
            rest = rest.find('>').map(|e| &rest[e + 1..]).unwrap_or("");
            continue;
        }
        // Find the end of the tag, honouring quotes.
        let bytes = rest.as_bytes();
        let mut i = 1;
        let mut quote: Option<u8> = None;
        while i < bytes.len() {
            match (quote, bytes[i]) {
                (None, b'"') | (None, b'\'') => quote = Some(bytes[i]),
                (Some(q), c) if c == q => quote = None,
                (None, b'>') => break,
                _ => {}
            }
            i += 1;
        }
        if i >= bytes.len() {
            return None;
        }
        let inner = &rest[1..i];
        rest = &rest[i + 1..];
        if let Some(name) = inner.strip_prefix('/') {
            let el = stack.pop()?;
            if !el.name.eq_ignore_ascii_case(name.trim()) {
                return None;
            }
            match stack.last_mut() {
                Some(parent) => parent.children.push(el),
                None => root = root.or(Some(el)),
            }
            continue;
        }
        let self_closing = inner.ends_with('/');
        let inner = inner.trim_end_matches('/');
        let (name, attrs) = match inner.find(|c: char| c.is_ascii_whitespace()) {
            Some(sp) => (&inner[..sp], parse_attrs(&inner[sp..])),
            None => (inner, Vec::new()),
        };
        let el = Element { name: name.to_string(), attrs, children: Vec::new(), text: String::new() };
        if self_closing {
            match stack.last_mut() {
                Some(parent) => parent.children.push(el),
                None => root = root.or(Some(el)),
            }
        } else {
            stack.push(el);
        }
    }
    if !stack.is_empty() {
        return None;
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_elements_attrs_text() {
        let src = r#"<?xml version="1.0" encoding="utf-8"?>
<!-- top comment -->
<Game configVersion="1">
  <Identity Name="A.B" Publisher="CN=X, O=&quot;Y&quot;" Version='1.0' />
  <TitleId>1234ABCD</TitleId>
  <ExecutableList>
    <!-- <Executable Name="ignored.exe"/> -->
    <Executable Name="Game.exe" Id="Game" TargetDeviceFamily="PC"/>
    <Executable Name="Tool &amp; Co.exe"></Executable>
  </ExecutableList>
  <uap:Thing x:Id="7"/>
</Game>"#;
        let g = parse(src).unwrap();
        assert_eq!(g.name, "Game");
        assert_eq!(g.attr("configversion"), Some("1"));
        let id = g.child("Identity").unwrap();
        assert_eq!(id.attr("Name"), Some("A.B"));
        assert_eq!(id.attr("Publisher"), Some("CN=X, O=\"Y\""));
        assert_eq!(id.attr("Version"), Some("1.0"));
        assert_eq!(g.child_text("TitleId"), Some("1234ABCD"));
        let exes: Vec<_> = g.child("ExecutableList").unwrap().children_named("Executable").map(|e| e.attr("Name").unwrap()).collect();
        assert_eq!(exes, vec!["Game.exe", "Tool & Co.exe"]);
        assert_eq!(g.child("Thing").unwrap().attr("Id"), Some("7"));
    }

    #[test]
    fn rejects_broken() {
        assert!(parse("<a><b></a>").is_none());
        assert!(parse("<a").is_none());
        assert!(parse("<a>").is_none());
    }
}
