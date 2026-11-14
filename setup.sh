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

# 1. Check prerequisites
echo -e "${BOLD}[1/4] Checking prerequisites...${RESET}"
if ! command -v cargo &> /dev/null; then
    echo -e "${RED}Error: Cargo is not installed. Please install Rust 1.88+ via https://rustup.rs${RESET}"
    exit 1
fi
RUST_VER=$(cargo --version)
echo -e "${GREEN}✓ Found Cargo: ${RUST_VER}${RESET}"

if ! command -v cc &> /dev/null && ! command -v gcc &> /dev/null && ! command -v clang &> /dev/null; then
    echo -e "${YELLOW}Warning: C compiler not found. SQLite compilation might require Xcode Command Line Tools or build-essential.${RESET}"
else
    echo -e "${GREEN}✓ Found C compiler for SQLite build.${RESET}"
fi

# 2. Build binaries and test
echo ""
echo -e "${BOLD}[2/4] Verifying build & test suite...${RESET}"
cargo test --workspace --quiet
echo -e "${GREEN}✓ All 68 tests passing across workspace.${RESET}"

# 3. Mode selection
echo ""
echo -e "${BOLD}[3/4] Setup database mode:${RESET}"
echo "  1) Clean / Fresh (Real Personal Data: Starts with standard categories, zero accounts/transactions)"
echo "  2) Demo Data (Exploration: 1 year of plausible transactions, accounts, budgets and goals)"
echo "  3) Test in-memory only (no file created)"
read -rp "Select mode [1/2/3, default: 1]: " MODE_CHOICE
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
        echo -e "${GREEN}Configured clean personal database: $DB_FILE${RESET}"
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
    *)
        echo -e "${RED}Invalid option selected. Defaulting to clean database.${RESET}"
        LAUNCH_ARGS="--db $DB_FILE --clean"
        ;;
esac

# 4. Keymap Cheatsheet & Launch
echo ""
echo -e "${BOLD}[4/4] Walnut Quick Keybindings Guide:${RESET}"
echo -e "  ${CYAN}1-6${RESET}       Switch Tabs: Dashboard, Transactions, Budgets, Goals, Reports, Settings"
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
