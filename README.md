# hedjr-plugin-rabobank-csv-nl

A transaction importer for hedjr that reads Rabobank (Netherlands) CSV exports.

This plugin was a core plugin bundled with hedjr. It's now a community plugin:
install it under Settings → Plugins → Community.

## Building

The SDK isn't on crates.io yet, so this builds against a hedjr checkout at
`../hedjr`.

```sh
rustup target add wasm32-wasip2
cargo test                                         # native tests
cargo build --release --target wasm32-wasip2       # the plugin
```

To try a build in a local hedjr, run hedjr with
`--plugin-dev-dir /path/to/this/repo/target/wasm32-wasip2/release`.

## Releasing

1. Bump `version` in `Cargo.toml` and `hedjr-plugin.json`, and add the new
   version to `versions` in `hedjr-plugin.json`.
2. Tag the version (`git tag 0.2.0 && git push origin 0.2.0`), and attach
   `target/wasm32-wasip2/release/hedjr_plugin_rabobank_csv_nl.wasm`, renamed to
   `plugin.wasm`, to a Forgejo release for that tag.

See hedjr's
[Writing a plugin](https://hedjr.com/docs/writing-plugins.html)
for details.
