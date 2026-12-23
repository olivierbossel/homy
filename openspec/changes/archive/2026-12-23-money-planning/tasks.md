## 1. Server
- [x] 1.1 Migration 0076: money_goals, shared_expenses, shared_expense_shares
- [x] 1.2 Goals (progress from stated balances, monthly amount), shared expenses (splits,
      balances, settle up, permissions), net worth by month, tax profiles for nine countries,
      report, CSV and PDF exports with the notice
- [x] 1.3 Routes under Money: goals, shared, settle, net worth, tax countries, settings, report,
      export

## 2. Client
- [x] 2.1 Hooks; Goals (goals with context menus, net worth chart), Shared (balances, settle,
      expenses), Taxes (notice, country and canton, groups, year-end balances, documents,
      exports); "Split with the household" on transactions; EN/FR strings

## 3. Tests
- [x] 3.1 Unit: monthly amount, equal split and settle up, loans, tax grouping and whole words,
      region check, exports carry the notice, multi-page PDF
- [x] 3.2 Integration: goals and privacy, shared balances, settling permissions, deleting,
      from a transaction, net worth months and privacy, tax settings permissions, groups, exports
- [x] 3.3 e2e: goal from an account, net worth, editing and deleting; split from a transaction,
      member permissions, settling; tax notice for members and in French, groups, PDF export
