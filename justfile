# The project's public address, such as
# https://github.com/you/hedjr-plugin-rabobank-csv-nl. Only `just verify-release` uses it.
url := "https://github.com/jonblack/hedjr-plugin-rabobank-csv-nl"

wasm := env("CARGO_TARGET_DIR", "target") / "wasm32-wasip2/release/hedjr_plugin_rabobank_csv_nl.wasm"

# Lets `just dev` take a folder with spaces in its name.
set positional-arguments

[private]
default:
    @just --list --unsorted

# Install the WebAssembly target, and check that hedjr-plugin is available
setup:
    rustup target add wasm32-wasip2
    hedjr-plugin --version

# Run the tests
test:
    cargo test

# Build the plugin and put it in a local plugins folder, to try it in hedjr
dev *folder: _build
    hedjr-plugin dev {{ quote(wasm) }} "$@"

# Run the tests, build the plugin and check that it can be published
check: test _build
    hedjr-plugin validate {{ quote(wasm) }}

# Check the plugin, then tag its version and push the tag, which publishes it
release: _committed check
    #!/usr/bin/env bash
    set -euo pipefail
    # The build may have changed Cargo.lock.
    just _committed
    version="$(hedjr-plugin show version)"
    if git rev-parse --quiet --verify "refs/tags/$version" >/dev/null; then
        echo "$version is already tagged. Raise the version in hedjr-plugin.json." >&2
        exit 1
    fi
    git tag "$version"
    if ! git push origin "refs/tags/$version"; then
        git tag --delete "$version" >/dev/null
        echo "The tag could not be pushed, so nothing was released." >&2
        exit 1
    fi
    echo "Pushed $version. The release workflow publishes it now."

_committed:
    #!/usr/bin/env bash
    set -euo pipefail
    changes="$(git status --porcelain)"
    if [ -n "$changes" ]; then
        echo "Commit these changes first:" >&2
        echo "$changes" >&2
        exit 1
    fi

# Check the published release as hedjr would when installing it
verify-release:
    #!/usr/bin/env bash
    set -euo pipefail
    url={{ quote(url) }}
    if [ -z "$url" ]; then
        echo "Set url at the top of the justfile to your project's public address first." >&2
        exit 1
    fi
    version="$(hedjr-plugin show version)"
    hedjr-plugin check-url "$url" --expect-version "$version"

_build:
    cargo build --release --target wasm32-wasip2
