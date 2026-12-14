# Development

| Folder | Content |
| --- | --- |
| `server/` | The service in Rust: API, database and web files |
| `web/` | The web app in React and TypeScript |
| `api/openapi.json` | Description of the API, generated from the service. The web app's types come from it |
| `openspec/` | Specifications and plans |

You need Docker and Node 24. Rust is optional, because it can run in a container. The commands work
in PowerShell and in a Linux or macOS terminal. In Git Bash on Windows, run
`export MSYS_NO_PATHCONV=1` first. Run them in the root folder of the repository unless noted.

## Service

With Rust installed, run the `cargo` commands below directly in `server/`. Without it, build an
image with Rust once:

```sh
docker build --target toolchain -t budgetapp-toolchain .
```

Then start a shell in it. The volumes keep compiled files between runs.

```sh
docker run --rm -it -v "${PWD}:/src" -v budgetapp-target:/target -v budgetapp-cargo:/usr/local/cargo/registry -e CARGO_TARGET_DIR=/target -w /src/server budgetapp-toolchain bash
```

In that shell:

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt
```

After a change to the API, generate its description. A test fails until you do:

```sh
cargo run --quiet -- openapi > ../api/openapi.json
```

## Web app

Run these in `web/`. The types from `api/openapi.json` are generated each time.

```sh
npm ci
npm test
npm run build
```

To see changes while you work, start the service as described in [operations](operations.md), then
start the development server in `web/` and open the address that it prints:

```sh
npm run dev
```

It passes API requests to `https://localhost:8443`.

## Browser tests

They test the real image in Chrome, which must be installed. They create a container and a volume
named `budgetapp-e2e` and `budgetapp-e2e-data`, use port 18443, and delete both at the end. The
image is named `budgetapp:test`, so the image `budgetapp` of the app you use does not change. Build
it first, then run the tests in `web/`:

```sh
docker build -t budgetapp:test .
```

```sh
npm run e2e
```
