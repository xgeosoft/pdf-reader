//! Pure document model: outline (bookmark) tree and flattened view for the
//! sidebar. No egui, pdfium or filesystem imports allowed in this module.

use serde::{Deserialize, Serialize};

/// A node of the PDF outline / bookmark tree.
///
/// `page` is a 0-based page index resolved from the PDF destination; it is
/// `None` when the destination could not be resolved (broken link, named
/// destination without a target, …). The UI must handle that gracefully.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutlineNode {
    pub title: String,
    /// 0-based page index this node jumps to, if resolvable.
    pub page: Option<usize>,
    pub children: Vec<OutlineNode>,
}

impl OutlineNode {
    /// A leaf node with no children.
    pub fn leaf(title: impl Into<String>, page: Option<usize>) -> Self {
        Self {
            title: title.into(),
            page,
            children: Vec::new(),
        }
    }
}

/// One row of the flattened outline sidebar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutlineRow {
    /// Tree depth (0 = top level). Used for indentation in the UI.
    pub depth: usize,
    pub node: OutlineNode,
}

/// Depth-first flatten of an outline forest into sidebar rows.
///
/// Empty input yields an empty vec; cycles cannot occur because the tree is
/// built acyclically by the infrastructure layer.
pub fn flatten_outline(nodes: &[OutlineNode]) -> Vec<OutlineRow> {
    let mut rows = Vec::new();
    flatten_into(nodes, 0, &mut rows);
    rows
}

fn flatten_into(nodes: &[OutlineNode], depth: usize, out: &mut Vec<OutlineRow>) {
    for node in nodes {
        out.push(OutlineRow {
            depth,
            // Rows are flat: children stay empty to avoid duplicating the tree.
            node: OutlineNode {
                title: node.title.clone(),
                page: node.page,
                children: Vec::new(),
            },
        });
        flatten_into(&node.children, depth + 1, out);
    }
}

/// Total number of nodes in an outline forest (for progress / sanity checks).
pub fn count_outline_nodes(nodes: &[OutlineNode]) -> usize {
    nodes.iter().map(|n| 1 + count_outline_nodes(&n.children)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<OutlineNode> {
        vec![
            OutlineNode {
                title: "Chapter 1".into(),
                page: Some(0),
                children: vec![
                    OutlineNode::leaf("1.1", Some(1)),
                    OutlineNode::leaf("1.2", None),
                ],
            },
            OutlineNode::leaf("Chapter 2", Some(5)),
        ]
    }

    #[test]
    fn flatten_is_depth_first_with_correct_depths() {
        let rows = flatten_outline(&sample());
        let titles: Vec<_> = rows.iter().map(|r| r.node.title.as_str()).collect();
        assert_eq!(titles, vec!["Chapter 1", "1.1", "1.2", "Chapter 2"]);
        let depths: Vec<_> = rows.iter().map(|r| r.depth).collect();
        assert_eq!(depths, vec![0, 1, 1, 0]);
    }

    #[test]
    fn flatten_empty_forest() {
        assert!(flatten_outline(&[]).is_empty());
    }

    #[test]
    fn count_matches_flatten_length() {
        let nodes = sample();
        assert_eq!(count_outline_nodes(&nodes), flatten_outline(&nodes).len());
        assert_eq!(count_outline_nodes(&[]), 0);
    }
}