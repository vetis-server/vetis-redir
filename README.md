# vetis-redir

[![Crates.io downloads](https://img.shields.io/crates/d/vetis-redir)](https://crates.io/crates/vetis-redir) [![crates.io](https://img.shields.io/crates/v/vetis-redir?style=flat-square)](https://crates.io/crates/vetis-redir) [![Build Status](https://github.com/vetis-server/vetis-redir/actions/workflows/rust.yml/badge.svg?event=push)](https://github.com/vetis-server/vetis-redir/actions/workflows/rust.yml) ![Crates.io MSRV](https://img.shields.io/crates/msrv/vetis-redir) [![Documentation](https://docs.rs/vetis-redir/badge.svg)](https://docs.rs/vetis-redir/latest/vetis-redir) [![MIT licensed](https://img.shields.io/badge/license-MIT-blue.svg)](https://github.com/vetis-server/vetis-redir/blob/main/LICENSE.md)  [![codecov](https://codecov.io/gh/vetis-server/vetis-redir/graph/badge.svg?token=T0HSBAPVSI)](https://codecov.io/gh/vetis-server/vetis-redir)

vetis-redir adds diffent rewrite types for your host path, choose the most appropriate one for your usecase!

## Features

- basic

## Installation

Add this to your `Cargo.toml`:

```toml
[dependencies]
vetis-redir = "0.1.0"
```

## Configuration

Below you can find instruction on how to configure many auth options availble
on vetis.

### stdout

#### Using API

```rust,ignore
use vetis_redir::HookConfig as RedirHookConfig;

let config = RedirHookConfig::builder()
    .target("/permanent")
    .code("permanent")
    .build()?;
```

#### vetis.yaml

```yaml
name: "redir"
matcher:
  type: "path"
  paths:
    - "/protected*"
target: "/permanent"
code: "permanent"
```

#### Configuration Options

- **matcher**: If set, this hook will be only called if request meet the criteria defined by him, otherwise, all requests will call this hook (optional)
- **target**: Redirect destination, eg: <http://example.com/permanent>
- **code**: How redirect will behave, temporary (307), permanent (308) or a html code

### Feature Flags

Choose the appropriate runtime feature for your project:

- `runtime-tokio` (default): Use with Tokio runtime

## License

Licensed under either of

- Apache License, Version 2.0
  (LICENSE-APACHE or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license
  (LICENSE-MIT or <https://opensource.org/licenses/MIT>)

at your option.

## Author

Rogerio Pereira Araujo <rogerio.araujo@gmail.com>
