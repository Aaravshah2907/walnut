# Releasing Walnut (Homebrew + Rust Verification)

This guide walks through verifying, tagging, and releasing `walnut` via Homebrew. It supports **local-only git repositories** (no remote required) and automatically switches to **GitHub + Homebrew Tap** mode once an `origin` remote is added.

---

## Quick Start

### 1. Dry Run (Recommended First)

Run all verification checks without creating commits, tags, or tarballs:

```bash
./scripts/release.sh --dry-run 0.2.0
```

This checks:
1. Semver format (`X.Y.Z`) and that tag `v0.2.0` does not already exist
2. Workspace tests (`cargo test --workspace`)
3. Lints (`cargo clippy --workspace --all-targets`)
4. Release build (`cargo build --release -p walnut-tui`)
5. Binary smoke test (`./target/release/walnut --version` and `--help`)
6. Cleanly reverts the temporary version bump in `Cargo.toml`

### 2. Run the Actual Release

```bash
./scripts/release.sh 0.2.0
```

---

## How Local-Only Mode Works (Current Setup)

Because this repository has no `origin` remote yet:

1. `scripts/release.sh` commits the version bump and tags `v<version>` locally.
2. It archives the tagged commit into `.releases/walnut-v<version>.tar.gz` (gitignored via `.gitignore`).
3. It computes the tarball's SHA256 and updates `Formula/walnut.rb` with a `file://` URL.
4. It commits the updated `Formula/walnut.rb`.

### Installing and Testing Locally with Homebrew

```bash
# Install directly from the local formula
brew install --formula ./Formula/walnut.rb

# Verify installation and run Homebrew's test block
walnut --version
brew test walnut
```

If you want to upgrade after a newer local release:

```bash
brew upgrade --formula ./Formula/walnut.rb
# or reinstall:
brew reinstall --formula ./Formula/walnut.rb
```

---

## Step-by-Step: Publishing Walnut to Homebrew

The fastest way to let anyone install `walnut` with `brew install` is via your own **Homebrew Tap** (a GitHub repo named `homebrew-walnut`).

### Step 1: Push `walnut` to GitHub

1. Create a new repository named `walnut` on GitHub.
2. Update `homepage` in `Formula/walnut.rb` to match your GitHub repo URL (`https://github.com/<your-username>/walnut`).
3. Add the remote and push:
   ```bash
   git add Formula/walnut.rb
   git commit -m "chore: set Formula homepage"
   git remote add origin https://github.com/<your-username>/walnut.git
   git push -u origin main
   ```

### Step 2: Create Your Homebrew Tap (`homebrew-walnut`)

Homebrew automatically maps `brew tap <user>/walnut` to `github.com/<user>/homebrew-walnut`.

1. Create a public GitHub repository named **`homebrew-walnut`** (initialize it with a README or leave it empty).
2. Tap it on your Mac:
   ```bash
   brew tap <your-username>/walnut https://github.com/<your-username>/homebrew-walnut
   ```
   This clones the tap into `$(brew --repository)/Library/Taps/<your-username>/homebrew-walnut`.

### Step 3: Cut and Publish a Release

1. Run a dry run first to verify tests, clippy, and the release build:
   ```bash
   ./scripts/release.sh --dry-run 0.1.1
   ```
2. Run the actual release:
   ```bash
   ./scripts/release.sh 0.1.1
   ```
   Because `origin` and your local tap both exist, `release.sh` will automatically:
   - Bump `Cargo.toml` and `crates/walnut-server/Cargo.toml`
   - Run `cargo test --workspace`, `cargo clippy`, `cargo build --release -p walnut-tui`, and binary smoke tests
   - Commit, tag `v0.1.1`, and push to `origin`
   - Download the GitHub tag tarball and compute its SHA256
   - Update `Formula/walnut.rb`, commit, and push
   - Copy `Formula/walnut.rb` into your `homebrew-walnut` tap, commit, and push it to GitHub

### Step 4: Verify the Published Homebrew Install

Test it the exact way a new user will install it:

```bash
brew update
brew install <your-username>/walnut/walnut
walnut --version
brew test <your-username>/walnut/walnut
brew audit --strict <your-username>/walnut/walnut
```

Anyone can now install `walnut` with:
```bash
brew tap <your-username>/walnut
brew install walnut
# or in one command:
brew install <your-username>/walnut/walnut
```

### Optional: Publishing to Official `homebrew-core` (`brew install walnut` without a tap)

Once `walnut` has a public GitHub release and meets Homebrew's notability threshold (typically >= 75 GitHub stars, >= 30 forks, or >= 30 watchers, plus a stable tagged release), you can submit it to `Homebrew/homebrew-core` using `brew create https://github.com/<your-username>/walnut/archive/refs/tags/v0.1.1.tar.gz` and opening a PR against `Homebrew/homebrew-core`. Until then, your personal tap gives you instant, zero-gate publishing.
