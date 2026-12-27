//! Reads lists longer than GitHub gives at once: the first page comes with whatever has the list,
//! and the rest are asked for one by one.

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

/// One page of a list.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Page<T> {
    page_info: PageInfo,
    nodes: Vec<Option<T>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
}

impl PageInfo {
    /// Where the next page starts, or `None` when this is the last.
    pub(crate) fn next(self) -> Option<String> {
        self.end_cursor.filter(|_| self.has_next_page)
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

    /// Every item, starting with those in `page`, of the list on what has `id`.
    pub(crate) fn all<T: DeserializeOwned>(
        &self,
        api: &Api,
        id: &str,
        mut page: Page<T>,
    ) -> Result<Vec<T>> {
        #[derive(Deserialize)]
        struct Holder<T> {
            node: Option<Next<T>>,
        }
        #[derive(Deserialize)]
        struct Next<T> {
            page: Page<T>,
        }
        let mut items = Vec::new();
        loop {
            items.extend(page.nodes.into_iter().flatten());
            let Some(after) = page.page_info.next() else {
                return Ok(items);
            };
            let query = format!(
                "query Page($id: ID!, $after: String) {{ node(id: $id) {{ ... on {} {{ page: {} }} }} }}",
                self.on,
                self.page("first: 100, after: $after"),
            );
            let next: Holder<T> = api.ask(&query, json!({ "id": id, "after": after }))?;
            let Some(next) = next.node else {
                // It was deleted since the first page.
                return Ok(items);
            };
            page = next.page;
        }
    }
}
