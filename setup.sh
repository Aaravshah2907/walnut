#!/usr/bin/env bash
set -euo pipefail

# ANSI color codes
BOLD='\033[1m'
CYAN='\033[0;36m'
GREEN='\033[0;32m'
YELLOW='\033[0;33m'
RED='\033[0;31m'
RESET='\033[0m'

REPO_SLUG="Aaravshah2907/walnut"
INSTALL_DIR="$HOME/.local/bin"

# Detect shell and rc file safely (works with `set -u` on macOS and Linux)
SHELL_NAME="$(basename "${SHELL:-zsh}")"
case "$SHELL_NAME" in
    zsh)  SHELL_RC="$HOME/.zshrc" ;;
    bash)
        if [[ -f "$HOME/.bashrc" ]]; then
            SHELL_RC="$HOME/.bashrc"
        else
            SHELL_RC="$HOME/.bash_profile"
        fi
        ;;
    fish) SHELL_RC="$HOME/.config/fish/config.fish" ;;
    *)    SHELL_RC="" ;;
esac

# Detect OS and CPU architecture for pre-built release tarballs
detect_prebuilt_asset() {
    local os arch
    os="$(uname -s)"
    arch="$(uname -m)"
    case "$os/$arch" in
        Darwin/arm64)             echo "walnut-macos-arm64.tar.gz" ;;
        Darwin/x86_64)            echo "walnut-macos-x86_64.tar.gz" ;;
        Linux/x86_64|Linux/amd64) echo "walnut-linux-x86_64.tar.gz" ;;
        Linux/aarch64|Linux/arm64) echo "walnut-linux-arm64.tar.gz" ;;
        *)                        echo "" ;;
    esac
}

download_file() {
    local url="$1" dest="$2"
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$url" -o "$dest"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "$dest" "$url"
    else
        echo -e "${RED}Error: Neither curl nor wget is installed; cannot download pre-built binary.${RESET}" >&2
        return 1
    fi
}

install_prebuilt_binary() {
    local asset="$1"
    local url="https://github.com/${REPO_SLUG}/releases/latest/download/${asset}"
    local tmp_dir
    tmp_dir="$(mktemp -d)"
    trap 'rm -rf "$tmp_dir"' RETURN

    echo -e "${CYAN}Downloading pre-built binary (${asset})...${RESET}"
    download_file "$url" "$tmp_dir/$asset"
    tar -xzf "$tmp_dir/$asset" -C "$tmp_dir"

    local extracted=""
    if [[ -f "$tmp_dir/walnut" ]]; then
        extracted="$tmp_dir/walnut"
    else
        extracted="$(find "$tmp_dir" -maxdepth 3 -type f -name 'walnut' | head -n 1 || true)"
    fi
    if [[ -z "$extracted" ]]; then
        echo -e "${RED}Error: 'walnut' binary not found inside downloaded archive.${RESET}" >&2
        return 1
    fi

    mkdir -p "$INSTALL_DIR"
    cp "$extracted" "$INSTALL_DIR/walnut"
    chmod +x "$INSTALL_DIR/walnut"
    echo -e "${GREEN}✓ Installed pre-built binary to $INSTALL_DIR/walnut${RESET}"
}

build_tui_from_source() {
    if ! command -v cargo >/dev/null 2>&1; then
        echo -e "${RED}Error: Cargo is not installed. Install Rust 1.88+ via https://rustup.rs${RESET}"
        return 1
    fi
    if ! command -v cc >/dev/null 2>&1 && ! command -v gcc >/dev/null 2>&1 && ! command -v clang >/dev/null 2>&1; then
        echo -e "${YELLOW}Warning: No C compiler (cc/gcc/clang) found. SQLite build may require Xcode CLT or build-essential.${RESET}"
    fi
    echo -e "${CYAN}Building walnut-tui (release)...${RESET}"
    cargo build --release -p walnut-tui
    echo -e "${GREEN}✓ Built $(pwd)/target/release/walnut${RESET}"
}

build_workspace_with_browser() {
    if ! command -v cargo >/dev/null 2>&1 || ! command -v rustup >/dev/null 2>&1; then
        echo -e "${RED}Error: Both cargo and rustup are required for the full workspace + browser build.${RESET}"
        return 1
    fi
    if ! rustup target list --installed | grep -qx 'wasm32-unknown-unknown'; then
        read -rp "Install wasm32-unknown-unknown target via rustup? [Y/n]: " INSTALL_WASM_TARGET
        if [[ ! "${INSTALL_WASM_TARGET:-Y}" =~ ^[Nn]$ ]]; then
            rustup target add wasm32-unknown-unknown
        else
            return 1
        fi
    fi
    if ! command -v trunk >/dev/null 2>&1; then
        read -rp "Install Trunk with Cargo now? [Y/n]: " INSTALL_TRUNK
        if [[ ! "${INSTALL_TRUNK:-Y}" =~ ^[Nn]$ ]]; then
            cargo install trunk --locked
            export PATH="$HOME/.cargo/bin:$PATH"
        else
            return 1
        fi
    fi
    if ! command -v wasm-bindgen >/dev/null 2>&1 || ! wasm-bindgen --version | grep -q '0.2.130'; then
        read -rp "Install wasm-bindgen-cli 0.2.130 now? [Y/n]: " INSTALL_WASM_BINDGEN
        if [[ ! "${INSTALL_WASM_BINDGEN:-Y}" =~ ^[Nn]$ ]]; then
            cargo install wasm-bindgen-cli --version 0.2.130 --locked --force
            export PATH="$HOME/.cargo/bin:$PATH"
        else
            return 1
        fi
    fi
    cargo build --workspace
    cargo test --workspace --quiet
    echo -e "${GREEN}✓ Workspace build and tests completed.${RESET}"
}

echo -e "${BOLD}${CYAN}=== Walnut Onboarding & Setup ===${RESET}"
echo "A multi-currency personal finance tracker built in Rust."
echo ""

# 1. Binary Setup (Pre-built Download or Source Build)
PREBUILT_ASSET="$(detect_prebuilt_asset)"
IN_REPO=false
[[ -f "Cargo.toml" ]] && IN_REPO=true

WALNUT_CMD=()
BIN_TO_USE=""

if command -v brew >/dev/null 2>&1 && brew list walnut >/dev/null 2>&1; then
    BIN_TO_USE="$(command -v walnut)"
    WALNUT_CMD=("$BIN_TO_USE")
    echo -e "${BOLD}[1/5] Binary setup:${RESET}"
    echo -e "${GREEN}✓ Using Homebrew-installed walnut: ${BIN_TO_USE}${RESET}"
else
    EXISTING_BIN=""
    if [[ -x "$INSTALL_DIR/walnut" ]]; then
        EXISTING_BIN="$INSTALL_DIR/walnut"
    elif [[ "$IN_REPO" == true && -x "$(pwd)/target/release/walnut" ]]; then
        EXISTING_BIN="$(pwd)/target/release/walnut"
    elif [[ "$IN_REPO" == true && -x "$(pwd)/target/debug/walnut" ]]; then
        EXISTING_BIN="$(pwd)/target/debug/walnut"
    elif command -v walnut >/dev/null 2>&1; then
        EXISTING_BIN="$(command -v walnut)"
    fi

    echo -e "${BOLD}[1/5] Install or build Walnut ($(uname -s)/$(uname -m)):${RESET}"
    if [[ -n "$EXISTING_BIN" ]]; then
        echo "  Found existing binary: $EXISTING_BIN"
        echo "  1) Use existing binary (Recommended)"
    elif [[ -n "$PREBUILT_ASSET" ]]; then
        echo "  1) Download pre-built binary to $INSTALL_DIR/walnut (${PREBUILT_ASSET}, Recommended)"
    else
        echo "  1) Download pre-built binary (unavailable for $(uname -s)/$(uname -m))"
    fi
    if [[ "$IN_REPO" == true ]]; then
        echo "  2) Build TUI from source (cargo build --release -p walnut-tui)"
        echo "  3) Install via cargo (cargo install --path crates/walnut-tui --locked)"
        echo "  4) Full workspace + browser build & test (requires trunk + wasm32 target)"
    else
        echo "  2) Install via cargo (cargo install --git https://github.com/${REPO_SLUG} walnut-tui)"
    fi

    if [[ -n "$EXISTING_BIN" || -n "$PREBUILT_ASSET" ]]; then
        DEFAULT_BIN_OPT=1
    else
        DEFAULT_BIN_OPT=2
    fi
    read -rp "Select binary option [default: ${DEFAULT_BIN_OPT}]: " BIN_CHOICE
    BIN_CHOICE="${BIN_CHOICE:-$DEFAULT_BIN_OPT}"

    case "$BIN_CHOICE" in
        1)
            if [[ -n "$EXISTING_BIN" ]]; then
                BIN_TO_USE="$EXISTING_BIN"
            elif [[ -n "$PREBUILT_ASSET" ]]; then
                if install_prebuilt_binary "$PREBUILT_ASSET"; then
                    BIN_TO_USE="$INSTALL_DIR/walnut"
                elif [[ "$IN_REPO" == true ]]; then
                    echo -e "${YELLOW}Pre-built download failed; falling back to source build.${RESET}"
                    build_tui_from_source
                    BIN_TO_USE="$(pwd)/target/release/walnut"
                else
                    echo -e "${YELLOW}Pre-built download failed; falling back to cargo install.${RESET}"
                    cargo install --git "https://github.com/${REPO_SLUG}" walnut-tui
                    BIN_TO_USE="$HOME/.cargo/bin/walnut"
                fi
            else
                echo -e "${YELLOW}No pre-built archive for $(uname -s)/$(uname -m); building with Cargo.${RESET}"
                if [[ "$IN_REPO" == true ]]; then
                    build_tui_from_source
                    BIN_TO_USE="$(pwd)/target/release/walnut"
                else
                    cargo install --git "https://github.com/${REPO_SLUG}" walnut-tui
                    BIN_TO_USE="$HOME/.cargo/bin/walnut"
                fi
            fi
            ;;
        2)
            if [[ "$IN_REPO" == true ]]; then
                build_tui_from_source
                BIN_TO_USE="$(pwd)/target/release/walnut"
            else
                cargo install --git "https://github.com/${REPO_SLUG}" walnut-tui
                BIN_TO_USE="$HOME/.cargo/bin/walnut"
            fi
            ;;
        3)
            if [[ "$IN_REPO" == true ]]; then
                cargo install --path crates/walnut-tui --locked
                BIN_TO_USE="$HOME/.cargo/bin/walnut"
                echo -e "${GREEN}✓ Installed to $BIN_TO_USE${RESET}"
            else
                echo -e "${RED}Invalid option.${RESET}"
                exit 1
            fi
            ;;
        4)
            if [[ "$IN_REPO" == true ]]; then
                build_workspace_with_browser
                BIN_TO_USE="$(pwd)/target/debug/walnut"
            else
                echo -e "${RED}Invalid option.${RESET}"
                exit 1
            fi
            ;;
        *)
            echo -e "${RED}Invalid option selected.${RESET}"
            exit 1
            ;;
    esac
    WALNUT_CMD=("$BIN_TO_USE")
fi

# 2. Preferences Configuration
echo ""
echo -e "${BOLD}[2/5] User Preferences & Customization:${RESET}"
read -rp "Configure preferences now (currency, theme, formatting)? [y/N]: " CONFIGURE_PREFS
if [[ "${CONFIGURE_PREFS:-N}" =~ ^[Yy]$ ]]; then
    echo ""
    echo -e "${CYAN}Available Color Themes:${RESET}"
    echo "  1) Catppuccin Mocha (Dark)      6) Dracula (Dark)"
    echo "  2) Catppuccin Latte (Light)      7) Tokyo Night (Dark)"
    echo "  3) Sylphrena & Kaladin (Dark)    8) Tokyo Night Day (Light)"
    echo "  4) Nord (Dark)                   9) Solarized Dark"
    echo "  5) Nord Light                   10) Gruvbox Dark"
    read -rp "Select theme [1-10, default 1]: " THEME_CHOICE
    case "${THEME_CHOICE:-1}" in
        2) THEME_NAME="catppuccin-latte" ;;
        3) THEME_NAME="sylphrena-kaladin" ;;
        4) THEME_NAME="nord" ;;
        5) THEME_NAME="nord-light" ;;
        6) THEME_NAME="dracula" ;;
        7) THEME_NAME="tokyo-night" ;;
        8) THEME_NAME="tokyo-night-day" ;;
        9) THEME_NAME="solarized-dark" ;;
        10) THEME_NAME="gruvbox-dark" ;;
        *) THEME_NAME="catppuccin-mocha" ;;
    esac

    read -rp "Primary currency code [USD/EUR/GBP/INR/etc., default: INR]: " CURR_CHOICE
    CURR_CHOICE="$(printf '%s' "${CURR_CHOICE:-INR}" | tr '[:lower:]' '[:upper:]')"

    read -rp "Secondary reference currency [USD/EUR/GBP/etc., default: USD]: " SEC_CURR_CHOICE
    SEC_CURR_CHOICE="$(printf '%s' "${SEC_CURR_CHOICE:-USD}" | tr '[:lower:]' '[:upper:]')"

    echo ""
    echo -e "${CYAN}Number Format:${RESET}"
    echo "  1) 1,234.56 (period_comma - US/UK)"
    echo "  2) 1.234,56 (comma_period - EU)"
    echo "  3) 1 234,56 (space_comma - Nordic/FR)"
    echo "  4) 1,23,456.78 (indian - Lakh/Crore)"
    read -rp "Select number format [1-4, default: 1]: " NUM_CHOICE
    case "${NUM_CHOICE:-1}" in
        2) NUM_FMT="comma_period" ;;
        3) NUM_FMT="space_comma" ;;
        4) NUM_FMT="indian" ;;
        *) NUM_FMT="period_comma" ;;
    esac

    echo ""
    echo -e "${CYAN}Date Format:${RESET}"
    echo "  1) YYYY-MM-DD (ISO)"
    echo "  2) DD/MM/YYYY (UK/EU)"
    echo "  3) MM/DD/YYYY (US)"
    read -rp "Select date format [1-3, default: 1]: " DATE_CHOICE
    case "${DATE_CHOICE:-1}" in
        2) DATE_FMT="DD/MM/YYYY" ;;
        3) DATE_FMT="MM/DD/YYYY" ;;
        *) DATE_FMT="YYYY-MM-DD" ;;
    esac

    "${WALNUT_CMD[@]}" config set theme "$THEME_NAME" > /dev/null
    "${WALNUT_CMD[@]}" config set base_currency "$CURR_CHOICE" > /dev/null
    "${WALNUT_CMD[@]}" config set secondary_currency "$SEC_CURR_CHOICE" > /dev/null
    "${WALNUT_CMD[@]}" config set number_format "$NUM_FMT" > /dev/null
    "${WALNUT_CMD[@]}" config set date_format "$DATE_FMT" > /dev/null
    "${WALNUT_CMD[@]}" config set default_account "Checking" > /dev/null
    "${WALNUT_CMD[@]}" config set default_category "Groceries" > /dev/null
    "${WALNUT_CMD[@]}" config set default_flow "expense" > /dev/null
    "${WALNUT_CMD[@]}" config set fiscal_year_start "1" > /dev/null
    echo -e "${GREEN}✓ Saved preferences to ~/.config/walnut/config.toml${RESET}"
fi

# 3. Database Mode Selection (non-destructive unless confirmed)
echo ""
echo -e "${BOLD}[3/5] Setup database mode:${RESET}"
echo "  1) Clean Starter Template (5 standard accounts, categories, starter budget & goal, no dummy transactions)"
echo "  2) Demo Data (1 year of sample transactions, accounts, budgets & goals)"
echo "  3) In-memory only (no database file created)"
echo "  4) Import from Cashew SQLite backup (merge or fresh import into walnut.db)"
read -rp "Select mode [1-4, default: 1]: " MODE_CHOICE
MODE_CHOICE="${MODE_CHOICE:-1}"

DB_FILE="walnut.db"
LAUNCH_ARGS=""

case "$MODE_CHOICE" in
    1)
        if [[ -f "$DB_FILE" ]]; then
            read -rp "Existing '$DB_FILE' found. Reset with clean starter template? [y/N]: " OVERWRITE
            if [[ "${OVERWRITE:-N}" =~ ^[Yy]$ ]]; then
                rm -f "$DB_FILE" "$DB_FILE-wal" "$DB_FILE-shm"
                echo -e "${YELLOW}Removed old database.${RESET}"
            else
                echo -e "${CYAN}Preserving existing '$DB_FILE'.${RESET}"
            fi
        fi
        LAUNCH_ARGS="--db $DB_FILE --clean"
        echo -e "${GREEN}✓ Configured clean starter database: $DB_FILE${RESET}"
        ;;
    2)
        if [[ -f "$DB_FILE" ]]; then
            read -rp "Existing '$DB_FILE' found. Reset with fresh demo data? [y/N]: " OVERWRITE
            if [[ "${OVERWRITE:-N}" =~ ^[Yy]$ ]]; then
                rm -f "$DB_FILE" "$DB_FILE-wal" "$DB_FILE-shm"
                echo -e "${YELLOW}Removed old database.${RESET}"
            else
                echo -e "${CYAN}Preserving existing '$DB_FILE'.${RESET}"
            fi
        fi
        LAUNCH_ARGS="--db $DB_FILE"
        echo -e "${GREEN}✓ Configured demo database: $DB_FILE${RESET}"
        ;;
    3)
        LAUNCH_ARGS=""
        echo -e "${GREEN}✓ Configured in-memory session.${RESET}"
        ;;
    4)
        read -rp "Path to Cashew SQLite backup: " CASHEW_FILE
        if [[ ! -f "$CASHEW_FILE" ]]; then
            echo -e "${RED}Cashew database not found: $CASHEW_FILE${RESET}"
            exit 1
        fi
        echo ""
        echo "Cashew Import Mode:"
        echo "  1) Brand new setup with Cashew data only (resets $DB_FILE)"
        echo "  2) Incremental update/merge into existing $DB_FILE (Recommended)"
        read -rp "Select Cashew import mode [1/2, default: 2]: " CASHEW_MODE
        CASHEW_MODE="${CASHEW_MODE:-2}"
        case "$CASHEW_MODE" in
            1)
                if [[ -f "$DB_FILE" ]]; then
                    read -rp "Existing '$DB_FILE' will be replaced with Cashew-only data. Continue? [y/N]: " CONFIRM_RESET
                    if [[ ! "${CONFIRM_RESET:-N}" =~ ^[Yy]$ ]]; then
                        echo -e "${RED}Aborted Cashew reset.${RESET}"
                        exit 1
                    fi
                    rm -f "$DB_FILE" "$DB_FILE-wal" "$DB_FILE-shm"
                fi
                "${WALNUT_CMD[@]}" --db "$DB_FILE" import "$CASHEW_FILE"
                echo -e "${GREEN}✓ Created Cashew-only database: $DB_FILE${RESET}"
                ;;
            2|*)
                "${WALNUT_CMD[@]}" --db "$DB_FILE" import "$CASHEW_FILE" --update
                echo -e "${GREEN}✓ Updated $DB_FILE from Cashew backup.${RESET}"
                ;;
        esac
        LAUNCH_ARGS="--db $DB_FILE"
        ;;
    *)
        echo -e "${YELLOW}Invalid option; defaulting to clean starter database.${RESET}"
        LAUNCH_ARGS="--db $DB_FILE --clean"
        ;;
esac

# 4. Shell Integration & Autocompletions (idempotent)
echo ""
echo -e "${BOLD}[4/5] Shell Integration & Autocompletions:${RESET}"
RUN_CMD="$BIN_TO_USE"

if [[ "$BIN_TO_USE" == "$INSTALL_DIR/walnut" || "$BIN_TO_USE" == "$HOME/.cargo/bin/walnut" ]]; then
    BIN_DIR="$(dirname "$BIN_TO_USE")"
    if [[ ":$PATH:" == *":$BIN_DIR:"* ]]; then
        RUN_CMD="walnut"
        echo -e "${GREEN}✓ $BIN_DIR is already in your PATH.${RESET}"
    elif [[ -n "$SHELL_RC" ]]; then
        read -rp "Add $BIN_DIR to PATH in $SHELL_RC? [Y/n]: " ADD_PATH
        if [[ ! "${ADD_PATH:-Y}" =~ ^[Nn]$ ]]; then
            touch "$SHELL_RC"
            if ! grep -Fq "$BIN_DIR" "$SHELL_RC" 2>/dev/null; then
                {
                    echo ""
                    echo "# Walnut CLI PATH"
                    echo "export PATH=\"$BIN_DIR:\$PATH\""
                } >> "$SHELL_RC"
                echo -e "${GREEN}✓ Added $BIN_DIR to PATH in $SHELL_RC${RESET}"
            fi
            export PATH="$BIN_DIR:$PATH"
            RUN_CMD="walnut"
        fi
    fi
elif command -v walnut >/dev/null 2>&1; then
    RUN_CMD="walnut"
else
    read -rp "Add 'walnut' alias to ~/.config/shell/aliases.sh? [y/N]: " ADD_ALIAS
    if [[ "${ADD_ALIAS:-N}" =~ ^[Yy]$ ]]; then
        ALIAS_DIR="$HOME/.config/shell"
        ALIAS_FILE="$ALIAS_DIR/aliases.sh"
        mkdir -p "$ALIAS_DIR"
        ALIAS_LINE="alias walnut=\"${BIN_TO_USE}\""
        if grep -Fq "alias walnut=" "$ALIAS_FILE" 2>/dev/null; then
            echo -e "${GREEN}✓ 'walnut' alias already exists in $ALIAS_FILE (skipped)${RESET}"
        else
            {
                echo ""
                echo "# --- Walnut personal finance CLI ---"
                echo "$ALIAS_LINE"
            } >> "$ALIAS_FILE"
            echo -e "${GREEN}✓ Added alias to $ALIAS_FILE${RESET}"
        fi
    fi
fi

COMP_DIR="$HOME/.config/shell/completions"
mkdir -p "$COMP_DIR"
if [[ -x "$BIN_TO_USE" ]] || command -v "$BIN_TO_USE" >/dev/null 2>&1; then
    "$BIN_TO_USE" completions zsh > "$COMP_DIR/_walnut" 2>/dev/null || true
    "$BIN_TO_USE" completions bash > "$COMP_DIR/walnut.bash" 2>/dev/null || true
    "$BIN_TO_USE" completions fish > "$COMP_DIR/walnut.fish" 2>/dev/null || true
    echo -e "${GREEN}✓ Updated completion scripts in $COMP_DIR${RESET}"

    if [[ -n "$SHELL_RC" && -f "$SHELL_RC" ]]; then
        case "$SHELL_NAME" in
            zsh)
                COMP_SNIPPET='fpath=(~/.config/shell/completions $fpath) && autoload -Uz compinit && compinit'
                if ! grep -qF ".config/shell/completions" "$SHELL_RC" 2>/dev/null; then
                    {
                        echo ""
                        echo "# Walnut shell completions"
                        echo "$COMP_SNIPPET"
                    } >> "$SHELL_RC"
                    echo -e "${GREEN}✓ Added zsh completion setup to $SHELL_RC${RESET}"
                else
                    echo -e "${GREEN}✓ Zsh completion setup already present in $SHELL_RC (skipped)${RESET}"
                fi
                ;;
            bash)
                COMP_SNIPPET='[ -f ~/.config/shell/completions/walnut.bash ] && source ~/.config/shell/completions/walnut.bash'
                if ! grep -qF "walnut.bash" "$SHELL_RC" 2>/dev/null; then
                    {
                        echo ""
                        echo "# Walnut shell completions"
                        echo "$COMP_SNIPPET"
                    } >> "$SHELL_RC"
                    echo -e "${GREEN}✓ Added bash completion setup to $SHELL_RC${RESET}"
                else
                    echo -e "${GREEN}✓ Bash completion setup already present in $SHELL_RC (skipped)${RESET}"
                fi
                ;;
        esac
    fi
    if [[ "$SHELL_NAME" == "fish" ]]; then
        FISH_COMP_DIR="$HOME/.config/fish/completions"
        mkdir -p "$FISH_COMP_DIR"
        cp "$COMP_DIR/walnut.fish" "$FISH_COMP_DIR/walnut.fish" 2>/dev/null || true
        echo -e "${GREEN}✓ Installed fish completion in $FISH_COMP_DIR/walnut.fish${RESET}"
    fi
fi

# 5. Keymap Cheatsheet & Launch
echo ""
echo -e "${BOLD}[5/5] Walnut Quick Keybindings Guide:${RESET}"
echo -e "  ${CYAN}1-8${RESET}       Switch Tabs (Dashboard, Transactions, Budgets, Goals, Accounts, Categories, Reports, Settings)"
echo -e "  ${CYAN}j / k${RESET}     Move up / down"
echo -e "  ${CYAN}a / A${RESET}     Add entry / Quick-add 1-line transaction"
echo -e "  ${CYAN}e / d${RESET}     Edit / Delete selected (or marked)"
echo -e "  ${CYAN}Space / c${RESET} Mark rows / Bulk categorize"
echo -e "  ${CYAN}p / u${RESET}     Mark paid / Undo"
echo -e "  ${CYAN}/ / :${RESET}     Search / Command palette"
echo -e "  ${CYAN}? / q${RESET}     Help / Quit"
echo ""

read -rp "Launch Walnut now? [Y/n]: " LAUNCH_NOW
LAUNCH_NOW="${LAUNCH_NOW:-Y}"
if [[ "$LAUNCH_NOW" =~ ^[Yy]$ ]]; then
    # shellcheck disable=SC2086
    exec "$BIN_TO_USE" $LAUNCH_ARGS
else
    echo ""
    echo -e "${GREEN}Setup complete!${RESET}"
    echo -e "To launch Walnut later, run:"
    echo -e "  ${BOLD}${RUN_CMD} ${LAUNCH_ARGS}${RESET}"
fi
