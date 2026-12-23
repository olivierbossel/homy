## MODIFIED Requirements

### Requirement: Spending against plan
For a month, the server SHALL report each category's spending over the accounts the member sees,
counting only household-currency transactions, excluding transfers, and with refunds reducing
spending. It SHALL also report the month's uncategorised spending, total income, and totals.

#### Scenario: Month view
- **WHEN** Groceries has −4510 and −1820 in December, a refund of +500, and a −50000 transfer to
  savings
- **THEN** Groceries spent is 5830 and the transfer is not counted anywhere

#### Scenario: Private accounts
- **WHEN** Ana spent 700 from her own account and 300 from a Family account in December
- **THEN** Ana's December spending is 1000 and the owner's is 300
