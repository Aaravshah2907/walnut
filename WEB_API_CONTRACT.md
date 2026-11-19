# Walnut Web API Contract Proposal

Status: **First browser slice implemented; further original-project parity remains planned**
Scope: browser authentication and first financial slice (accounts, categories, transactions), including the local development serving/proxy contract.

## Contract goals

1. Preserve exact, currency-aware values from the Rust domain model to the browser.
2. Make account/category choices explicit; never infer a user's default account from list ordering.
3. Represent existing Walnut transaction concepts without requiring frontend-specific domain logic.
4. Keep HTTP request/response DTOs separate from persistence structs.
5. Add stable, machine-readable errors and predictable list behavior.
6. Version new endpoints while permitting an orderly transition from the snapshot's unversioned `/api` routes.

## Versioning and common behavior

- New stable endpoints use `/api/v1/...`.
- Existing `/api/...` routes remain compatibility routes during migration. The server should either adapt them to the same application service/DTO layer or mark them deprecated; do not maintain two copies of financial business logic.
- All financial routes require the authenticated session. No user ID is accepted as an authority-bearing path or body field.
- JSON uses UTF-8. Dates use ISO `YYYY-MM-DD`. Timestamps, when needed, use RFC 3339 UTC.
- IDs are positive JSON integers corresponding to typed Walnut IDs. Clients treat IDs as opaque and do not assume sequential allocation.
- Enum values use `snake_case` strings. Unknown enum values are rejected with a field validation error.
- Money amounts are decimal strings (for example `"-12.34"`) paired with an ISO currency code (for example `"USD"`). Never serialize monetary values as JSON floating-point numbers. Server parses and validates using `Money` and `validate_transaction`.
- Collection endpoints return `{ "data": [...], "page": { ... } }`; a future incompatible shape requires a new API version.

## Authentication and local development

- `POST /api/register` is the browser registration endpoint. Registration returns verification instructions; the local development mailer logs the verification link. Registration does not authenticate the browser until the user verifies the address and logs in.
- The Axum server exposes `POST /api/register`. A browser `405 Method Not Allowed` indicates the request reached a static/dev web server or proxy that is not forwarding POST requests to the API. Serve the browser and API through one origin and forward `/api` unchanged.
- From the repository root, `walnut web` runs the API on `127.0.0.1:3000` and Trunk on `127.0.0.1:8087`. Override the ports with `walnut web --api-port <port> --port <port>`. Trunk strips the incoming `/api/` prefix before forwarding; the configured API base path restores it, so `/api/register` reaches Axum as `/api/register` and session cookies remain same-origin. `WALNUT_BASE_URL` is set to the browser origin, so logged verification links open the browser's `/verify?token=...` page rather than the API listener.
- Root `cargo build` also runs `trunk build` for `extras/walnut-web`. Contributors need Trunk and the `wasm32-unknown-unknown` target installed. The browser app remains a nested Cargo workspace so WASM dependencies stay separate from the native workspace dependency graph.
- The local server uses `LogMailer`; its verification link appears in server logs. Production mail delivery remains pending.

## Standard error shape

All errors use:

```json
{
  "error": "validation_failed",
  "message": "Check the submitted fields.",
  "fields": [
    { "field": "amount", "code": "invalid_amount", "message": "Enter a valid amount." }
  ]
}
```

- `error` is a stable machine-readable `snake_case` identifier; `message` is for display and may change. This preserves compatibility with the snapshot browser client's current error parser.
- `fields` is optional and contains structured validation details when relevant.
- Current v1 behavior uses `400` for malformed JSON, invalid filters/IDs/dates and invalid query parameters; `401` unauthenticated/expired session; `403` authenticated but disallowed; `404` missing record; `409` state/conflict; `422` domain validation errors; and `500` unexpected server failure. In particular, an inverted transaction date range currently returns `400` with `invalid_filter`.
- Never return storage paths, SQL, hashes, secrets, or internal error details in the response.

## Pagination and filtering

- List routes accept `limit` (default 50, maximum 200) and `offset` (default 0, minimum 0) for the first web release.
- Responses include `page.limit`, `page.offset`, and `page.has_more`.
- Transaction ordering is deterministic: `date DESC, id DESC`.
- Transaction filters are optional and composable: `from`, `to`, `account_id`, `category_id`, `kind`, `status`, `flow`, and `q`.
- Dates are inclusive. `from` later than `to` is a `422` validation error. Invalid IDs/enums are rejected rather than silently ignored.
- `q` maps to Walnut's repository search and is bounded to a documented maximum length. The API does not promise identical ranking across repository backends unless explicitly implemented.

## Resource representations

### Account

```json
{
  "id": 12,
  "name": "Everyday",
  "kind": "checking",
  "currency": "USD",
  "opening_balance": "1250.00",
  "balance": "1432.18",
  "archived": false
}
```

`balance` is computed from the account and its transactions and is read-only. `opening_balance` is editable only through the account update contract and remains denominated in the account currency.

### Category

```json
{
  "id": 8,
  "name": "Dining",
  "parent_id": 3,
  "flow": "expense",
  "icon": { "emoji": "🍜", "nerd": "", "symbol": "•" },
  "color": "#e8a33d"
}
```

`parent_id` is nullable. Category tree integrity and flow compatibility follow core validation/domain rules. `PATCH` distinguishes an omitted `parent_id` (preserve current parent) from `"parent_id": null` (clear it). Category creation requires an `icon` object with `emoji` text and single-character `nerd` and `symbol` values. Delete behavior must be explicit: reject when referenced or require an explicit reassignment strategy; never silently orphan or reclassify records.

### Transaction

```json
{
  "id": 91,
  "account_id": 12,
  "category_id": 8,
  "title": "Lunch",
  "note": "Team meal",
  "amount": "-18.50",
  "currency": "USD",
  "date": "2026-11-19",
  "kind": "normal",
  "status": "paid",
  "rate_to_base": "1.000000",
  "recurrence": null,
  "tags": ["work"],
  "goal_id": null
}
```

The sign of `amount` carries the direction used by Walnut (`negative` spending, `positive` income); `flow` is a list filter/derived presentation field, not a second source of truth. Currency is explicit even where it can be derived from the account. Nullable fields are returned as `null`, not omitted, to keep response decoding consistent. Create accepts only a normal transaction and derives its paid/upcoming status from the transaction date. Currency and exchange rate come from the selected account/server behavior.

## Proposed endpoint matrix

| Method and path | Purpose | Request / query | Success |
|---|---|---|---|
| `GET /api/v1/accounts` | List active accounts (archived optional) | `include_archived`, pagination | `200` account page |
| `POST /api/v1/accounts` | Create account | name, kind, currency, opening balance | `201` account |
| `PATCH /api/v1/accounts/{id}` | Edit account/archive state | changed fields only; currency change only before transactions | `200` account |
| `GET /api/v1/categories` | List categories | optional `flow`, pagination | `200` category page |
| `POST /api/v1/categories` | Create category | name, flow, parent, icon, color | `201` category |
| `PATCH /api/v1/categories/{id}` | Edit category | changed fields only; `parent_id: null` clears the parent | `200` category |
| `GET /api/v1/transactions` | List/search/filter transactions | filters and pagination above | `200` transaction page |
| `POST /api/v1/transactions` | Create transaction | complete transaction input including `account_id` | `201` transaction |
| `GET /api/v1/transactions/{id}` | Read one transaction | none | `200` transaction |
| `PATCH /api/v1/transactions/{id}` | Edit a transaction | account, category, title, note, amount, flow, date; recurrence/tags/goal are preserved. Transfer edits are rejected until an atomic paired operation exists. | `200` transaction |
| `DELETE /api/v1/transactions/{id}` | Delete transaction | none | `204` |

Accounts are archived through `PATCH`; the first web slice does not expose account deletion because the SQLite schema cascades account deletion to its transactions. The first web slice also omits category deletion: the storage schema clears category references on deletion, which can silently remove classification. Deletion can be designed later with a preview and explicit reassignment semantics.

Transfers should be a dedicated operation in a later slice, rather than letting clients handcraft two unrelated transaction creates. Its contract must express source, destination, amount, date, note, and optional fee/category, and creation must use the repository's atomic batch operation.

## Request examples

Create transaction:

```json
{
  "account_id": 12,
  "category_id": 8,
  "title": "Lunch",
  "note": "Team meal",
  "amount": "18.50",
  "flow": "expense",
  "date": "2026-11-19"
}
```

For the first create endpoint, the server normalizes amount sign from an explicit `flow` input (`expense` or `income`) rather than expecting browser code to negate values. This maps to `TransactionInput.expense` in core validation. The accepted fields are exactly `account_id`, optional `category_id`, `title`, optional `note`, positive decimal `amount`, `flow`, and `date`. Fields shown in the earlier example such as `kind`, `status`, `rate_to_base`, `recurrence`, `tags`, and `goal_id` are response fields or future capabilities and are not accepted on create. The initial endpoint accepts only normal transactions; transfer/debt and recurrence creation get dedicated contracts later. The response continues to use signed `amount` representation above. Serde currently ignores unknown JSON object fields; clients should send only documented fields.

For PATCH, omitted fields preserve their current value. `category_id` accepts an integer to set a category or JSON `null` to clear it. `note` currently accepts a string to replace the note; omission preserves it. Account currency may be changed only when the account has no transactions. If a transaction is moved to a different account, the amount must be explicitly provided when currencies differ; same-currency moves preserve the amount.

Category flow values are `expense`, `income`, `investment`, or `transfer` for category resources. Transaction list `flow` filters are only `expense` and `income`.

## Compatibility notes for the current snapshot API

- Current `GET /api/transactions` returns a bare array and accepts `q` and `limit`; v1 wraps results and adds offset/filters.
- Current create input omits `account_id`, `kind`, `status`, and several model fields, and selects the first account. V1 requires explicit account and documents defaults/required fields.
- Current transaction output omits account, note, kind, status, recurrence, tags, goal, and exchange rate. V1 includes them.
- Current account output omits ID, kind, opening balance, archive state, and pagination. V1 includes them.
- V1 account/category create and update routes and transaction updates are now implemented. Account deletion is intentionally absent; `PATCH archived` is the supported lifecycle control.
- V1 transaction listing supports date range, account/category, kind, status, flow, and text query filters. Pagination is bounded to limit 1–200 and offset up to 1,000,000.
- Existing `/api` routes can retain their current shape temporarily; they should translate to shared application operations, not remain the preferred frontend contract.

## Open decisions before implementation

1. Whether to use `PATCH` for partial updates or `PUT` for full replacement; this proposal uses `PATCH`.
2. Exact create-input shape for transaction direction, recurring records, and exchange-rate capture; align with `validate_transaction` and current TUI forms.
3. Account/category deletion policy where transactions or child categories refer to the record.
4. Whether the first release needs offset pagination only or cursor pagination for large ledgers.
5. Whether legacy `/api` responses are temporarily maintained or migrated in one coordinated frontend/server change.

