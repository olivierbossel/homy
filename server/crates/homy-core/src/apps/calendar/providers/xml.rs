//! A small namespace-aware XML tree, enough to read WebDAV multistatus answers.

use quick_xml::{events::Event, name::ResolveResult, reader::NsReader};

pub const DAV: &str = "DAV:";
pub const CALDAV: &str = "urn:ietf:params:xml:ns:caldav";
pub const APPLE: &str = "http://apple.com/ns/ical/";

#[derive(Debug, Default, Clone)]
pub struct Node {
    pub ns: String,
    pub name: String,
    pub text: String,
    /// Attributes by local name.
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Node>,
}

impl Node {
    pub fn is(&self, ns: &str, name: &str) -> bool {
        self.ns == ns && self.name == name
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    pub fn child(&self, ns: &str, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.is(ns, name))
    }

    pub fn children<'a>(&'a self, ns: &'a str, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |c| c.is(ns, name))
    }

    /// Every element below this one with this name.
    pub fn find_all<'a>(&'a self, ns: &str, name: &str, out: &mut Vec<&'a Node>) {
        for c in &self.children {
            if c.is(ns, name) {
                out.push(c);
            }
            c.find_all(ns, name, out);
        }
    }

    pub fn has(&self, ns: &str, name: &str) -> bool {
        let mut v = Vec::new();
        self.find_all(ns, name, &mut v);
        !v.is_empty()
    }

    /// The text of this element and its descendants, trimmed.
    pub fn text(&self) -> String {
        fn all(n: &Node, out: &mut String) {
            out.push_str(&n.text);
            for c in &n.children {
                all(c, out);
            }
        }
        let mut s = String::new();
        all(self, &mut s);
        s.trim().to_string()
    }
}

pub fn parse(xml: &str) -> Result<Node, String> {
    let mut r = NsReader::from_str(xml);
    let mut stack: Vec<Node> = vec![Node::default()];
    loop {
        let (ns, ev) = r
            .read_resolved_event()
            .map_err(|e| format!("invalid XML: {e}"))?;
        let ns = match ns {
            ResolveResult::Bound(n) => n.as_ref().to_string(),
            _ => String::new(),
        };
        match ev {
            Event::Start(e) => stack.push(Node {
                ns,
                name: e.local_name().as_ref().to_string(),
                attrs: attrs(&e),
                ..Node::default()
            }),
            Event::Empty(e) => {
                let n = Node {
                    ns,
                    name: e.local_name().as_ref().to_string(),
                    attrs: attrs(&e),
                    ..Node::default()
                };
                stack.last_mut().expect("root").children.push(n);
            }
            Event::End(_) => {
                if stack.len() > 1 {
                    let n = stack.pop().expect("open element");
                    stack.last_mut().expect("root").children.push(n);
                }
            }
            Event::Text(t) => {
                let s = t.into_inner();
                stack.last_mut().expect("root").text.push_str(&s);
            }
            Event::CData(t) => {
                let s = t.into_inner();
                stack.last_mut().expect("root").text.push_str(&s);
            }
            Event::GeneralRef(g) => {
                let c = match g.resolve_char_ref().ok().flatten() {
                    Some(c) => c.to_string(),
                    None => match g.into_inner().as_ref() {
                        "amp" => "&".into(),
                        "lt" => "<".into(),
                        "gt" => ">".into(),
                        "quot" => "\"".into(),
                        "apos" => "'".into(),
                        _ => String::new(),
                    },
                };
                stack.last_mut().expect("root").text.push_str(&c);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let root = stack.into_iter().next().expect("root");
    root.children
        .into_iter()
        .next()
        .ok_or_else(|| "empty XML document".to_string())
}

fn attrs(e: &quick_xml::events::BytesStart) -> Vec<(String, String)> {
    e.attributes()
        .flatten()
        .map(|a| (a.key.local_name().as_ref().to_string(), a.value.to_string()))
        .collect()
}

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// One `<response>` of a multistatus: its href, its own status, and the props that came back
/// with a 2xx status.
pub struct Resp<'a> {
    pub href: String,
    pub status: Option<u16>,
    pub props: Vec<&'a Node>,
}

impl Resp<'_> {
    pub fn prop(&self, ns: &str, name: &str) -> Option<&Node> {
        self.props.iter().find_map(|p| p.child(ns, name))
    }
}

fn status_code(s: &str) -> Option<u16> {
    s.split_whitespace().nth(1)?.parse().ok()
}

pub fn responses(root: &Node) -> Vec<Resp<'_>> {
    root.children(DAV, "response")
        .filter_map(|r| {
            let href = r.child(DAV, "href")?.text();
            let props = r
                .children(DAV, "propstat")
                .filter(|p| {
                    p.child(DAV, "status")
                        .and_then(|s| status_code(&s.text()))
                        .is_none_or(|c| (200..300).contains(&c))
                })
                .filter_map(|p| p.child(DAV, "prop"))
                .collect();
            Some(Resp {
                href,
                status: r.child(DAV, "status").and_then(|s| status_code(&s.text())),
                props,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_multistatus() {
        let xml = r#"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
 <d:response><d:href>/a/x.ics</d:href>
  <d:propstat><d:prop><d:getetag>"1"</d:getetag><c:calendar-data>A &amp; B</c:calendar-data></d:prop>
   <d:status>HTTP/1.1 200 OK</d:status></d:propstat>
  <d:propstat><d:prop><d:displayname/></d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat>
 </d:response>
 <d:response><d:href>/a/gone.ics</d:href><d:status>HTTP/1.1 404 Not Found</d:status></d:response>
</d:multistatus>"#;
        let root = parse(xml).unwrap();
        let r = responses(&root);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].href, "/a/x.ics");
        assert_eq!(r[0].prop(DAV, "getetag").unwrap().text(), "\"1\"");
        assert_eq!(r[0].prop(CALDAV, "calendar-data").unwrap().text(), "A & B");
        assert!(r[0].prop(DAV, "displayname").is_none());
        assert_eq!(r[1].status, Some(404));
    }
}
