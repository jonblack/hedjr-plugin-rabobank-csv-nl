# Rabobank (NL) CSV

A transaction importer for [hedjr](https://hedjr.com) that reads Rabobank
(Netherlands) CSV exports.

This is a personal project and isn't an official hedjr plugin.

## Installing

In hedjr, open **Settings → Plugins → Community**, find **Rabobank (NL) CSV** and choose
**Install**.

## Development

You need [Rust](https://rustup.rs), [just](https://just.systems) and
[hedjr-plugin](https://github.com/hedjr/hedjr-plugin-sdk/releases). `just setup`
checks for the tool and installs the WebAssembly target.

| Command | What it does |
|---|---|
| `just test` | Runs the tests (`cargo test`) |
| `just dev` | Builds the plugin and puts it in a hedjr's local plugins folder, to try it |
| `just check` | Runs the tests, builds the plugin and checks that it can be published |

The built plugin is `target/wasm32-wasip2/release/hedjr_plugin_rabobank_csv_nl.wasm`.
[Writing a plugin](https://hedjr.com/docs/writing-plugins.html) explains more.

## Releasing

1. Raise `version` in `hedjr-plugin.json`, the only place it's written. Then commit
   and push.
2. Run `just release`. It checks the plugin again, tags the version and pushes the
   tag. The release workflow builds and publishes it, which you can follow on
   the repository's **Actions** page.
3. If the workflow's last step failed, run `just verify-release` to check the
   published release again.

Never change or replace a published release: hedjr refuses it. Publish a new
version instead.

## Licence

[MIT](LICENSE)
