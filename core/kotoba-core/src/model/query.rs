//! Query-string building shared by the `*Query` records.
//!
//! Same rules as the Expo client's `buildQueryString`: `undefined`/`null`/empty-string values
//! and empty lists are omitted; lists are joined with `,`. Values are returned unencoded; the
//! HTTP layer (reqwest `.query()`) percent-encodes them.

/// Accumulates `(key, value)` pairs.
#[derive(Debug, Default)]
pub(crate) struct QueryPairs(Vec<(String, String)>);

impl QueryPairs {
    /// Adds `key=value` unless the value is absent or empty.
    pub(crate) fn opt(&mut self, key: &str, value: Option<&str>) {
        if let Some(v) = value
            && !v.is_empty()
        {
            self.0.push((key.to_owned(), v.to_owned()));
        }
    }

    /// Adds a required value (still skipped when empty, like the Expo client).
    pub(crate) fn req(&mut self, key: &str, value: &str) {
        self.opt(key, Some(value));
    }

    /// Adds a number unless absent.
    pub(crate) fn opt_num<N: ToString>(&mut self, key: &str, value: Option<N>) {
        if let Some(v) = value {
            self.0.push((key.to_owned(), v.to_string()));
        }
    }

    /// Adds a comma-joined list unless absent or empty.
    pub(crate) fn opt_list<'a, I>(&mut self, key: &str, values: Option<I>)
    where
        I: IntoIterator<Item = &'a str>,
    {
        if let Some(values) = values {
            let joined = values.into_iter().collect::<Vec<_>>().join(",");
            self.opt(key, Some(&joined));
        }
    }

    pub(crate) fn into_vec(self) -> Vec<(String, String)> {
        self.0
    }
}
