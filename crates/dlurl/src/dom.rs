//! Small DOM mutation helpers shared by preparation, extraction and conversion.
//!
//! Every helper edits the parsed tree. None builds HTML source from strings,
//! so attribute values and text never need manual escaping.

use ego_tree::{NodeId, NodeMut};
use scraper::{Html, Node, node::Text};

/// Set an unprefixed, un-namespaced attribute, replacing any existing value.
/// Does nothing when the node is not an element.
pub fn set_attr(node: &mut NodeMut<'_, Node>, name: &str, value: &str) {
    if let Node::Element(element) = node.value() {
        // The parser stores HTML attributes with an empty namespace and no prefix.
        let mut key = element.name.clone();
        key.prefix = None;
        key.ns = "".into();
        key.local = name.into();
        element.attrs.insert(key, value.into());
    }
}

/// [`set_attr`] by node id. Does nothing when the id is not in the tree.
pub fn set_attr_at(doc: &mut Html, id: NodeId, name: &str, value: &str) {
    if let Some(mut node) = doc.tree.get_mut(id) {
        set_attr(&mut node, name, value);
    }
}

/// Change an element's tag name and keep its attributes and children.
pub fn rename_element(node: &mut NodeMut<'_, Node>, tag: &str) {
    if let Node::Element(element) = node.value() {
        element.name.local = tag.into();
    }
}

/// Remove every attribute of an element.
pub fn clear_attrs(node: &mut NodeMut<'_, Node>) {
    if let Node::Element(element) = node.value() {
        element.attrs.clear();
    }
}

/// Detach all children of a node.
pub fn detach_children(node: &mut NodeMut<'_, Node>) {
    while let Some(mut child) = node.first_child() {
        child.detach();
    }
}

/// Replace all children of a node with one text node.
pub fn set_text_content(node: &mut NodeMut<'_, Node>, text: &str) {
    detach_children(node);
    node.append(Node::Text(Text { text: text.into() }));
}

/// Turn the node itself into a text node and drop its children.
pub fn replace_with_text(doc: &mut Html, id: NodeId, text: &str) {
    if let Some(mut node) = doc.tree.get_mut(id) {
        *node.value() = Node::Text(Text { text: text.into() });
        detach_children(&mut node);
    }
}

/// Detach each listed node. Ids that are not in the tree are ignored.
pub fn detach_all(doc: &mut Html, ids: impl IntoIterator<Item = NodeId>) {
    for id in ids {
        if let Some(mut node) = doc.tree.get_mut(id) {
            node.detach();
        }
    }
}

/// Trim, and collapse each whitespace run to one space.
/// For labels and metadata only. Never apply this to code or prose payloads.
pub fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::selector;

    fn first(doc: &Html, css: &str) -> NodeId {
        doc.select(&selector(css).unwrap()).next().unwrap().id()
    }

    #[test]
    fn attributes_are_set_replaced_and_escaped() {
        let mut doc = Html::parse_fragment("<img src='old' alt='x'>");
        let id = first(&doc, "img");
        set_attr_at(&mut doc, id, "src", "a.png?x=1&y=\"2\"");
        set_attr_at(&mut doc, id, "title", "new");
        let img = doc.select(&selector("img").unwrap()).next().unwrap();
        assert_eq!(img.value().attr("src"), Some("a.png?x=1&y=\"2\""));
        assert_eq!(img.value().attr("title"), Some("new"));
        assert_eq!(img.value().attrs().count(), 3);
        assert!(img.html().contains("&amp;y=&quot;2&quot;"));
    }

    #[test]
    fn elements_are_renamed_cleared_and_retexted() {
        let mut doc = Html::parse_fragment("<p><span class='a' id='b'><b>old</b> text</span></p>");
        let id = first(&doc, "span");
        let mut node = doc.tree.get_mut(id).unwrap();
        rename_element(&mut node, "em");
        clear_attrs(&mut node);
        set_text_content(&mut node, "<new>");
        let p = doc.select(&selector("p").unwrap()).next().unwrap();
        assert_eq!(p.inner_html(), "<em>&lt;new&gt;</em>");
    }

    #[test]
    fn nodes_are_replaced_and_detached() {
        let mut doc = Html::parse_fragment("<div><pre><b>x</b></pre><i>a</i><u>b</u></div>");
        let pre = first(&doc, "pre");
        replace_with_text(&mut doc, pre, "TOKEN");
        let gone = [first(&doc, "i"), first(&doc, "u"), pre];
        detach_all(&mut doc, gone);
        let div = doc.select(&selector("div").unwrap()).next().unwrap();
        assert_eq!(div.inner_html(), "");
        // Text nodes do not accept attributes or tag names.
        set_attr_at(&mut doc, pre, "src", "ignored");
    }

    #[test]
    fn whitespace_collapses_without_changing_case() {
        assert_eq!(collapse_whitespace("  A\n\tb   C "), "A b C");
        assert_eq!(collapse_whitespace(" \n "), "");
    }
}
