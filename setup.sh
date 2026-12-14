#!/usr/bin/env bash
set -euo pipefail

# ANSI color codes
BOLD='\033[1m'
CYAN='\033[0;36m'
GREEN='\033[0;32m'
YELLOW='\033[0;33m'
RED='\033[0;31m'
RESET='\033[0m'

echo -e "${BOLD}${CYAN}=== Walnut Onboarding & Setup ===${RESET}"
echo "A multi-currency expense tracker built in Rust."
echo ""

if [[ -f "Cargo.toml" ]]; then
# 1. Check prerequisites
echo -e "${BOLD}[1/6] Checking prerequisites...${RESET}"
if ! command -v cargo &> /dev/null; then
    echo -e "${RED}Error: Cargo is not installed. Please install Rust 1.88+ via https://rustup.rs${RESET}"
    exit 1
fi
RUST_VER=$(cargo --version)
echo -e "${GREEN}✓ Found Cargo: ${RUST_VER}${RESET}"

# The root Cargo build also compiles the browser app through Trunk.
if ! command -v rustup &> /dev/null; then
    echo -e "${RED}Error: rustup is required to install the wasm32-unknown-unknown target. Install Rust via https://rustup.rs${RESET}"
    exit 1
fi
if ! rustup target list --installed | grep -qx 'wasm32-unknown-unknown'; then
    echo -e "${YELLOW}The browser build needs the wasm32-unknown-unknown target.${RESET}"
    read -rp "Install the target now? [Y/n]: " INSTALL_WASM_TARGET
    if [[ ! "$INSTALL_WASM_TARGET" =~ ^[Nn]$ ]]; then
        rustup target add wasm32-unknown-unknown
    else
        echo -e "${RED}Cannot continue: cargo build now includes the browser app.${RESET}"
        exit 1
    fi
fi
if ! command -v trunk &> /dev/null; then
    echo -e "${YELLOW}Trunk is required to build and serve the browser app.${RESET}"
    read -rp "Install Trunk with Cargo now? [Y/n]: " INSTALL_TRUNK
    if [[ ! "$INSTALL_TRUNK" =~ ^[Nn]$ ]]; then
        cargo install trunk --locked
        export PATH="$HOME/.cargo/bin:$PATH"
    else
        echo -e "${RED}Cannot continue: cargo build now includes the browser app.${RESET}"
        exit 1
    fi
fi
if ! command -v wasm-bindgen &> /dev/null || ! wasm-bindgen --version | grep -q '0.2.130'; then
    echo -e "${YELLOW}The matching wasm-bindgen CLI is required by the browser build.${RESET}"
    read -rp "Install wasm-bindgen-cli 0.2.130 now? [Y/n]: " INSTALL_WASM_BINDGEN
    if [[ ! "$INSTALL_WASM_BINDGEN" =~ ^[Nn]$ ]]; then
        cargo install wasm-bindgen-cli --version 0.2.130 --locked --force
        export PATH="$HOME/.cargo/bin:$PATH"
    else
        echo -e "${RED}Cannot continue: the browser build needs wasm-bindgen-cli 0.2.130.${RESET}"
        exit 1
    fi
fi
echo -e "${GREEN}✓ Browser build prerequisites are available.${RESET}"

if ! command -v cc &> /dev/null && ! command -v gcc &> /dev/null && ! command -v clang &> /dev/null; then
    echo -e "${YELLOW}Warning: C compiler not found. SQLite compilation might require Xcode Command Line Tools or build-essential.${RESET}"
else
    echo -e "${GREEN}✓ Found C compiler for SQLite build.${RESET}"
fi

# 2. Build binaries and test
echo ""
echo -e "${BOLD}[2/6] Building native and browser apps, then running the workspace suite...${RESET}"
cargo build --workspace
cargo test --workspace --quiet
echo -e "${GREEN}✓ Workspace build and test commands completed successfully.${RESET}"
else
echo -e "${CYAN}▸ Skipping source build and workspace tests (no Cargo.toml in current directory).${RESET}"
fi

# 3. Preferences Configuration
echo ""
echo -e "${BOLD}[3/6] User Preferences & Customization:${RESET}"
read -rp "Would you like to configure your preferences now (currency, theme, formatting)? [y/N]: " CONFIGURE_PREFS
if [[ "$CONFIGURE_PREFS" =~ ^[Yy]$ ]]; then
    echo ""
    echo -e "${CYAN}Available Color Themes:${RESET}"
    echo "  1) Catppuccin Mocha (Dark)      6) Dracula (Dark)"
    echo "  2) Catppuccin Latte (Light)      7) Tokyo Night (Dark)"
    echo "  3) Sylphrena & Kaladin (Dark)    8) Tokyo Night Day (Light)"
    echo "  4) Nord (Dark)                   9) Solarized Dark"
    echo "  5) Nord Light                   10) Gruvbox Dark"
    read -rp "Select theme [1-10, default 1]: " THEME_CHOICE
    case "$THEME_CHOICE" in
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

    read -rp "Primary / National currency code [USD/EUR/GBP/INR/etc., default: INR]: " CURR_CHOICE
    CURR_CHOICE="${CURR_CHOICE:-INR}"
    CURR_CHOICE=$(echo "$CURR_CHOICE" | tr '[:lower:]' '[:upper:]')

    read -rp "Secondary / International reference currency [USD/EUR/GBP/etc., default: USD]: " SEC_CURR_CHOICE
    SEC_CURR_CHOICE="${SEC_CURR_CHOICE:-USD}"
    SEC_CURR_CHOICE=$(echo "$SEC_CURR_CHOICE" | tr '[:lower:]' '[:upper:]')

    echo ""
    echo -e "${CYAN}Number Format:${RESET}"
    echo "  1) 1,234.56 (period_comma - US/UK standard)"
    echo "  2) 1.234,56 (comma_period - EU standard)"
    echo "  3) 1 234,56 (space_comma - Nordic/FR standard)"
    echo "  4) 1,23,456.78 (indian - Indian Lakh/Crore system)"
    read -rp "Select number format [1-4, default: 1]: " NUM_CHOICE
    case "$NUM_CHOICE" in
        2) NUM_FMT="comma_period" ;;
        3) NUM_FMT="space_comma" ;;
        4) NUM_FMT="indian" ;;
        *) NUM_FMT="period_comma" ;;
    esac

    echo ""
    echo -e "${CYAN}Date Format:${RESET}"
    echo "  1) YYYY-MM-DD (ISO standard)"
    echo "  2) DD/MM/YYYY (UK/EU standard)"
    echo "  3) MM/DD/YYYY (US standard)"
    read -rp "Select date format [1-3, default: 1]: " DATE_CHOICE
    case "$DATE_CHOICE" in
        2) DATE_FMT="DD/MM/YYYY" ;;
        3) DATE_FMT="MM/DD/YYYY" ;;
        *) DATE_FMT="YYYY-MM-DD" ;;
    esac

    # Apply configuration via walnut CLI
    cargo run -p walnut-tui --quiet -- config set theme "$THEME_NAME" > /dev/null
    cargo run -p walnut-tui --quiet -- config set base_currency "$CURR_CHOICE" > /dev/null
    cargo run -p walnut-tui --quiet -- config set secondary_currency "$SEC_CURR_CHOICE" > /dev/null
    cargo run -p walnut-tui --quiet -- config set number_format "$NUM_FMT" > /dev/null
    cargo run -p walnut-tui --quiet -- config set date_format "$DATE_FMT" > /dev/null
    cargo run -p walnut-tui --quiet -- config set default_account "Checking" > /dev/null
    cargo run -p walnut-tui --quiet -- config set default_category "Groceries" > /dev/null
    cargo run -p walnut-tui --quiet -- config set default_flow "expense" > /dev/null
    cargo run -p walnut-tui --quiet -- config set fiscal_year_start "1" > /dev/null
    echo -e "${GREEN}✓ Applied customizations to ~/.config/walnut/config.toml${RESET}"
fi

# 4. Mode selection
echo ""
echo -e "${BOLD}[4/6] Setup database mode:${RESET}"
echo "  1) Clean Starter Template (Ready to use: 5 standard accounts [Checking, Savings, Credit Card, Cash, Investments], expense/income/transfer categories, starter Emergency Fund goal & budget, zero dummy transactions)"
echo "  2) Demo Data (Exploration: 1 year of plausible transactions, accounts, budgets and goals)"
echo "  3) Test in-memory only (no file created)"
echo "  4) Import from Cashew (merge into walnut.db; imports wallets, categories, goals, budgets and transactions)"
read -rp "Select mode [1/2/3/4, default: 1]: " MODE_CHOICE
MODE_CHOICE="${MODE_CHOICE:-1}"

DB_FILE="walnut.db"
RUN_CMD="cargo run -p walnut-tui --"

case "$MODE_CHOICE" in
    1)
        if [ -f "$DB_FILE" ]; then
            read -rp "Existing '$DB_FILE' found. Reset/overwrite it? (y/N): " OVERWRITE
            if [[ "$OVERWRITE" =~ ^[Yy]$ ]]; then
                rm -f "$DB_FILE" "$DB_FILE-wal" "$DB_FILE-shm"
                echo -e "${YELLOW}Removed old database.${RESET}"
            else
                echo -e "${CYAN}Preserving existing '$DB_FILE'.${RESET}"
            fi
        fi
        LAUNCH_ARGS="--db $DB_FILE --clean"
        echo -e "${GREEN}Configured clean starter template database: $DB_FILE${RESET}"
        ;;
    2)
        if [ -f "$DB_FILE" ]; then
            read -rp "Existing '$DB_FILE' found. Reset with fresh demo data? (y/N): " OVERWRITE
            if [[ "$OVERWRITE" =~ ^[Yy]$ ]]; then
                rm -f "$DB_FILE" "$DB_FILE-wal" "$DB_FILE-shm"
                echo -e "${YELLOW}Removed old database.${RESET}"
            fi
        fi
        LAUNCH_ARGS="--db $DB_FILE"
        echo -e "${GREEN}Configured demo data in: $DB_FILE${RESET}"
        ;;
    3)
        LAUNCH_ARGS=""
        echo -e "${GREEN}Configured in-memory session.${RESET}"
        ;;
    4)
        read -rp "Path to Cashew SQLite backup: " CASHEW_FILE
        if [ ! -f "$CASHEW_FILE" ]; then
            echo -e "${RED}Cashew database not found: $CASHEW_FILE${RESET}"
            exit 1
        fi
        DB_FILE="walnut.db"
        if [[ -f "Cargo.toml" ]]; then
            RUN_CMD="cargo run -p walnut-tui --"
            WALNUT_IMPORT_CMD=(cargo run -p walnut-tui --quiet --)
        else
            RUN_CMD="walnut"
            WALNUT_IMPORT_CMD=(walnut)
        fi
        echo ""
        echo "Cashew Import Mode:"
        echo "  1) Brand new setup with Cashew data only (resets $DB_FILE; no starter accounts or dummy transactions)"
        echo "  2) Incremental merge into existing $DB_FILE (entry-by-entry check: adds new wallets, goals, categories, budgets & transactions; skips already imported)"
        read -rp "Select Cashew import mode [1/2, default: 2]: " CASHEW_MODE
        CASHEW_MODE="${CASHEW_MODE:-2}"
        case "$CASHEW_MODE" in
            1)
                if [ -f "$DB_FILE" ]; then
                    read -rp "Existing '$DB_FILE' will be replaced with Cashew-only data. Continue? [y/N]: " CONFIRM_RESET
                    if [[ ! "$CONFIRM_RESET" =~ ^[Yy]$ ]]; then
                        echo -e "${RED}Aborted Cashew reset.${RESET}"
                        exit 1
                    fi
                    rm -f "$DB_FILE" "$DB_FILE-wal" "$DB_FILE-shm"
                fi
                "${WALNUT_IMPORT_CMD[@]}" --db "$DB_FILE" import "$CASHEW_FILE"
                echo -e "${GREEN}Created brand-new Cashew-only database: $DB_FILE (no starter wallets or extra transactions).${RESET}"
                ;;
            2|*)
                "${WALNUT_IMPORT_CMD[@]}" --db "$DB_FILE" import "$CASHEW_FILE"
                echo -e "${GREEN}Merged new Cashew entries into $DB_FILE (existing entries preserved; already-imported wallets, goals, categories, budgets & transactions skipped).${RESET}"
                ;;
        esac
        LAUNCH_ARGS="--db $DB_FILE"
        ;;
    *)
        echo -e "${RED}Invalid option selected. Defaulting to clean database.${RESET}"
        LAUNCH_ARGS="--db $DB_FILE --clean"
        ;;
esac

# 5. CLI Installation, PATH & Autocompletions Setup
echo ""
echo -e "${BOLD}[5/6] CLI Integration & Autocompletions:${RESET}"

CARGO_RELEASE_BIN="$(pwd)/target/release/walnut"
CARGO_TARGET_BIN="$(pwd)/target/debug/walnut"
BIN_TO_USE="$CARGO_TARGET_BIN"
if [ -f "$CARGO_RELEASE_BIN" ]; then
    BIN_TO_USE="$CARGO_RELEASE_BIN"
fi

if command -v brew >/dev/null 2>&1 && brew list walnut >/dev/null 2>&1; then
    echo -e "${GREEN}✓ 'walnut' is installed via Homebrew — skipping shell alias setup.${RESET}"
    RUN_CMD="walnut"
    BIN_TO_USE="$(command -v walnut || echo "$BIN_TO_USE")"
else
echo "How would you like to install the 'walnut' CLI?"
echo "  1) Add alias to ~/.config/shell/aliases.sh (Recommended for this machine)"
echo "  2) Add alias to ~/.zshrc or ~/.bashrc"
echo "  3) cargo install --path crates/walnut-tui (Copies to ~/.cargo/bin)"
echo "  4) Skip / Keep manual (run via 'cargo run -p walnut-tui')"
read -rp "Select installation option [1-4, default: 1]: " INSTALL_CHOICE
INSTALL_CHOICE="${INSTALL_CHOICE:-1}"

case "$INSTALL_CHOICE" in
    1)
        ALIAS_DIR="$HOME/.config/shell"
        ALIAS_FILE="$ALIAS_DIR/aliases.sh"
        mkdir -p "$ALIAS_DIR"
        ALIAS_LINE="alias walnut=\"${BIN_TO_USE}\""
        if grep -Fq "alias walnut=" "$ALIAS_FILE" 2>/dev/null; then
            echo -e "${YELLOW}'walnut' alias already exists in $ALIAS_FILE.${RESET}"
        else
            echo "" >> "$ALIAS_FILE"
            echo "# --- Walnut personal finance CLI ---" >> "$ALIAS_FILE"
            echo "$ALIAS_LINE" >> "$ALIAS_FILE"
            echo -e "${GREEN}✓ Added alias to $ALIAS_FILE: $ALIAS_LINE${RESET}"
        fi
        RUN_CMD="$BIN_TO_USE"
        ;;
    2)
        SHELL_RC=""
        if [ -n "${ZSH_VERSION:-}" ] || [ "$(basename "${SHELL:-}")" = "zsh" ]; then
            SHELL_RC="$HOME/.zshrc"
        elif [ -n "${BASH_VERSION:-}" ] || [ "$(basename "${SHELL:-}")" = "bash" ]; then
            SHELL_RC="$HOME/.bashrc"
        else
            SHELL_RC="$HOME/.zshrc"
        fi
        
        ALIAS_LINE="alias walnut=\"${BIN_TO_USE}\""
        if grep -Fq "alias walnut=" "$SHELL_RC" 2>/dev/null; then
            echo -e "${YELLOW}'walnut' alias already exists in $SHELL_RC.${RESET}"
        else
            echo "" >> "$SHELL_RC"
            echo "# Walnut personal finance CLI" >> "$SHELL_RC"
            echo "$ALIAS_LINE" >> "$SHELL_RC"
            echo -e "${GREEN}✓ Added alias to $SHELL_RC: $ALIAS_LINE${RESET}"
        fi
        RUN_CMD="$BIN_TO_USE"
        ;;
    3)
        echo -e "${CYAN}Installing via 'cargo install --path crates/walnut-tui'...${RESET}"
        cargo install --path crates/walnut-tui --locked
        echo -e "${GREEN}✓ Successfully installed 'walnut' to ~/.cargo/bin/walnut.${RESET}"
        RUN_CMD="walnut"
        ;;
    *)
        echo -e "${CYAN}Skipping CLI alias modification.${RESET}"
        ;;
esac
fi

# Generate autocompletions into ~/.config/shell/completions (idempotent / non-repetitive)
echo ""
echo -e "${CYAN}Setting up shell autocompletions in ~/.config/shell/completions...${RESET}"
COMP_DIR="$HOME/.config/shell/completions"
mkdir -p "$COMP_DIR"
if [ -x "$BIN_TO_USE" ] || command -v "$BIN_TO_USE" >/dev/null 2>&1; then
    "$BIN_TO_USE" completions zsh > "$COMP_DIR/_walnut" 2>/dev/null || true
    "$BIN_TO_USE" completions bash > "$COMP_DIR/walnut.bash" 2>/dev/null || true
    "$BIN_TO_USE" completions fish > "$COMP_DIR/walnut.fish" 2>/dev/null || true
    echo -e "${GREEN}✓ Updated completion scripts in $COMP_DIR${RESET}"

    if [ -n "$SHELL_RC" ] && [ -f "$SHELL_RC" ]; then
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
    if [ "$SHELL_NAME" = "fish" ]; then
        FISH_COMP_DIR="$HOME/.config/fish/completions"
        mkdir -p "$FISH_COMP_DIR"
        cp "$COMP_DIR/walnut.fish" "$FISH_COMP_DIR/walnut.fish" 2>/dev/null || true
        echo -e "${GREEN}✓ Installed fish completion in $FISH_COMP_DIR/walnut.fish${RESET}"
    fi
fi

# 6. Keymap Cheatsheet & Launch
echo ""
echo -e "${BOLD}[6/6] Walnut Quick Keybindings Guide:${RESET}"
echo -e "  ${CYAN}1-8${RESET}       Switch Tabs: Dashboard, Transactions, Budgets, Goals, Accounts, Categories, Reports, Settings"
echo -e "  ${CYAN}j / k${RESET}     Navigate up / down in lists"
echo -e "  ${CYAN}a${RESET}         Add new entry (Account, Transaction, Budget, Goal depending on tab)"
echo -e "  ${CYAN}e / d${RESET}     Edit / Delete selected entry"
echo -e "  ${CYAN}p${RESET}         Toggle paid / upcoming status on transactions"
echo -e "  ${CYAN}/${RESET}         Search / filter transactions"
echo -e "  ${CYAN}u${RESET}         Undo last action"
echo -e "  ${CYAN}:${RESET}         Command palette"
echo -e "  ${CYAN}?${RESET}         Open help overlay"
echo -e "  ${CYAN}q${RESET}         Quit application"
echo ""

read -rp "Launch Walnut now? [Y/n]: " LAUNCH_NOW
LAUNCH_NOW="${LAUNCH_NOW:-Y}"
if [[ "$LAUNCH_NOW" =~ ^[Yy]$ ]]; then
    exec $RUN_CMD $LAUNCH_ARGS
else
    echo ""
    echo -e "${GREEN}Setup complete!${RESET}"
    echo -e "To launch Walnut later, run:"
    echo -e "  ${BOLD}${RUN_CMD} ${LAUNCH_ARGS}${RESET}"
fi
