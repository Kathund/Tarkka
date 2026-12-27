//! The lists in GitHub's answers. One longer than GitHub gives at once comes in pages: the first with
//! whatever has the list, and the rest asked for one by one.

use anyhow::Result;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::json;

use crate::api::Api;

/// A list that GitHub gives in pages, on something it has an id for.
pub(crate) struct Paged {
    /// The type that has the list, such as `PullRequest`.
    pub on: &'static str,
    pub field: &'static str,
    /// What to read of each item.
    pub item: String,
}

/// A list short enough to read in one go, or what one page has of a longer one. The list and
/// anything in it are null when the token can't see them.
#[derive(Deserialize)]
pub(crate) struct NodesAnswer<T> {
    nodes: Option<Vec<Option<T>>>,
}

impl<T> IntoIterator for NodesAnswer<T> {
    type Item = T;
    type IntoIter = std::iter::Flatten<std::vec::IntoIter<Option<T>>>;

    fn into_iter(self) -> Self::IntoIter {
        self.nodes.unwrap_or_default().into_iter().flatten()
    }
}

/// One page of a list.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PageAnswer<T> {
    page_info: PageInfoAnswer,
    #[serde(flatten)]
    pub items: NodesAnswer<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfoAnswer {
    has_next_page: bool,
    end_cursor: Option<String>,
}

impl<T> PageAnswer<T> {
    /// Where the next page starts, or `None` when this is the last.
    pub(crate) fn next(&self) -> Option<String> {
        let PageInfoAnswer {
            has_next_page,
            end_cursor,
        } = &self.page_info;
        end_cursor.clone().filter(|_| *has_next_page)
    }
}

impl Paged {
    /// The part of a query that reads the first page.
    pub(crate) fn first(&self) -> String {
        self.page("first: 100")
    }

    fn page(&self, arguments: &str) -> String {
        let Self { field, item, .. } = self;
        format!(
            "{field}({arguments}) {{ pageInfo {{ hasNextPage endCursor }} nodes {{ {item} }} }}"
        )
    }

    /// Every item, starting with those on the `first` page, of the list on what has `id`. A list the
    /// token can't see has no first page, and no items.
    pub(crate) fn all<T: DeserializeOwned>(
        &self,
        api: &Api,
        id: &str,
        first: impl Into<Option<PageAnswer<T>>>,
    ) -> Result<Vec<T>> {
        #[derive(Deserialize)]
        struct NextAnswer<T> {
            /// `None` once it was deleted.
            node: Option<HolderAnswer<T>>,
        }
        #[derive(Deserialize)]
        struct HolderAnswer<T> {
            page: Option<PageAnswer<T>>,
        }
        let mut items = Vec::new();
        let mut page = first.into();
        while let Some(read) = page {
            let after = read.next();
            items.extend(read.items);
            let Some(after) = after else {
                break;
            };
            let query = format!(
                "query Page($id: ID!, $after: String) {{ node(id: $id) {{ ... on {} {{ page: {} }} }} }}",
                self.on,
                self.page("first: 100, after: $after"),
            );
            let next: NextAnswer<T> = api.ask(&query, json!({ "id": id, "after": after }))?;
            page = next.node.and_then(|holder| holder.page);
        }
        Ok(items)
    }
}
