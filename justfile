default:
    @just --list

# Prepare development dependencies
setup:
    rustup component add clippy rustfmt llvm-tools-preview
    command -v cargo-llvm-cov >/dev/null || cargo install --locked cargo-llvm-cov
    cargo fetch --locked

run *args:
    cargo run --locked --bin firecrawl -- {{args}}

run-ai *args:
    AGENT=1 cargo run --locked --bin firecrawl -- {{args}}

build:
    cargo build --locked --release --bin firecrawl
    mkdir -p bin
    cp target/release/firecrawl bin/firecrawl

test:
    cargo test --locked --all-targets

fmt:
    rustfmt --edition 2024 --config skip_children=true src/args.rs src/options.rs src/output.rs src/runtime.rs src/lib.rs src/main.rs tests/parity.rs tests/sdk.rs tests/workflows.rs tests/documentation.rs

lint:
    rustfmt --check --edition 2024 --config skip_children=true src/args.rs src/options.rs src/output.rs src/runtime.rs src/lib.rs src/main.rs tests/parity.rs tests/sdk.rs tests/workflows.rs tests/documentation.rs
    cargo clippy --locked --all-targets -- -D warnings

coverage:
    cargo llvm-cov --locked --all-targets --ignore-filename-regex '/vendor/' --fail-under-lines 90

doc:
    RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps
    cargo test --locked --doc

check: lint test coverage doc

# Remove ignored, reinstallable outputs and expired scratch files
clean:
    #!/bin/sh
    set -eu
    git config --no-includes --file .cleanup --list >/dev/null
    targets=$(git config --no-includes --file .cleanup --get-all clean.path) || test "$?" -eq 1
    printf '%s\n' "$targets" | while IFS= read -r target; do
        case "$target" in
            '') continue ;;
            /*|../*|*/../*|*/..|..|.|./*|*/./*) exit 1 ;;
            */) [ -d "$target" ] && [ ! -L "${target%/}" ] || continue ;;
            *) [ -f "$target" ] && [ ! -L "$target" ] || continue ;;
        esac
        git --literal-pathspecs clean -fdX -- "$target"
    done
    if [ -d .tmp ] && [ ! -L .tmp ] && git check-ignore -q -- .tmp/; then
        find .tmp -xdev -mindepth 1 -maxdepth 1 -type f -mtime +0 -ctime +0 \
            -exec git --literal-pathspecs clean -fX -- {} +
    fi
