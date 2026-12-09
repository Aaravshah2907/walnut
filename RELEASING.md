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

## Migrating to GitHub + a Public Homebrew Tap Later

When you are ready to host `walnut` on GitHub:

1. **Add your GitHub remote**:
   ```bash
   git remote add origin https://github.com/<your-username>/walnut.git
   git push -u origin main --tags
   ```
   From this point on, `./scripts/release.sh <version>` will **automatically** detect `origin`, push tags to GitHub, download `https://github.com/<your-username>/walnut/archive/refs/tags/v<version>.tar.gz`, compute its SHA256, and update `Formula/walnut.rb`.

2. **Create a Homebrew Tap (Optional, for `brew install <user>/walnut/walnut`)**:
   - Create an empty GitHub repository named `homebrew-walnut`.
   - Tap it locally:
     ```bash
     brew tap <your-username>/walnut https://github.com/<your-username>/homebrew-walnut
     ```
   - `scripts/release.sh` will automatically find `$(brew --repository)/Library/Taps/*/homebrew-walnut`, copy `Formula/walnut.rb` into it, commit, and push.

3. **Update `homepage` in `Formula/walnut.rb`**:
   Update the `homepage` line in `Formula/walnut.rb` to match your actual GitHub repository URL.
