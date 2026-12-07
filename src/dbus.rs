//! A plain D-Bus proxy (no property cache: we read fresh values each time).

use zbus::proxy::{Builder, CacheProperties};
use zbus::{Connection, Proxy};

pub async fn proxy<'a>(c: &Connection, dest: &'a str, path: &'a str, iface: &'a str) -> zbus::Result<Proxy<'a>> {
    Builder::<Proxy>::new(c)
        .destination(dest)
        .path(path)
        .interface(iface)
        .cache_properties(CacheProperties::No)
        .build()
        .await
}
