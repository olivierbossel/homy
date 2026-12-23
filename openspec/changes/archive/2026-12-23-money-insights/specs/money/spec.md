## ADDED Requirements

### Requirement: Forecast
For each account the member sees with a stated balance, Money SHALL forecast the balance until
the end of the month, or the end of the next month during the last week of a month. The forecast
starts from the stated balance plus what was booked since. It adds, by day:
- open bills, each on its due day;
- subscription renewals;
- regular payments: income and expenses that came in two of the last three months with a steady
  amount, and haven't come yet this month.

It SHALL report the lowest point with its day, and the end balance. It SHALL never change the
account's balance.

#### Scenario: Salary after the insurance
- **WHEN** the bank stated 3000 on 5 December, 100 was spent on the 7th, a 15 renewal falls on the
  15th, a 4000 bill is due on the 20th, and a 5000 salary usually comes on the 25th
- **THEN** on 10 December the forecast starts at 2900, lists the renewal, the bill and the
  income, its lowest point is −1115 on the 20th, and it ends at 3885

### Requirement: Warning balance
A member SHALL be able to set, change or remove a warning balance on an account they see. When
the forecast goes below it, the account SHALL show it and a `low_balance` alert SHALL be raised.

#### Scenario: Heading below
- **WHEN** the warning balance is 500 and the forecast's lowest point is −1115
- **THEN** the forecast says the account goes below and an alert names the account, −1115 and 500

### Requirement: Alerts
Money SHALL raise alerts, from the transactions the member sees, for:
- a category whose spending this month is above 1.5 times its average over the last three months
  and at least 50 above it;
- a company charging every month for two months or more, not yet a subscription;
- a regular charge or a subscription's charge that went up;
- the same amount charged twice to the same company on one account within three days;
- a payment at or above the member's large amount;
- a balance heading below its warning balance.

Each alert has a stable key. A member SHALL be able to dismiss an alert for themselves, and to turn
off each kind and set the large amount in their Money settings.

#### Scenario: What stands out
- **WHEN** groceries were 300 a month and are 600 this month, Digitec charged 49.90 twice, a
  1500 payment went to Apple, Spotify charged 12.90 three months in a row, and Netflix went from
  15.90 to 18.90
- **THEN** the member sees one alert of each kind

#### Scenario: Private accounts
- **WHEN** Ana pays 2000 from her own account
- **THEN** she gets the large-payment alert and the owner doesn't

#### Scenario: Dismissed and turned off
- **WHEN** the owner dismisses the double charge and turns off large payments
- **THEN** neither shows for them any more, and Ana still sees the double charge

### Requirement: Month review
Money SHALL review a month for the member:
- total spending, against the month before and the budget;
- income and uncategorised spending;
- the top categories with last month's amounts;
- the three largest payments.

#### Scenario: November
- **WHEN** the member asks for November
- **THEN** they get November's spending, October's, and groceries first among the categories

### Requirement: Money in the chats
Every member with a linked chat, channels allowed and Money on SHALL get, once each:
- the alerts of the last three days, unless they turned that off;
- from 9:00 on the first three days of a month, the review of the month before, unless they turned
  that off.

#### Scenario: Once
- **WHEN** a large payment was made on 1 January and the member checks on 2 January at 10:00
- **THEN** they get one message with the alert and one with December's review, and nothing more
  on the next run

#### Scenario: Turned off
- **WHEN** the member turned alerts in chats off
- **THEN** a new large payment isn't sent to their chats

### Requirement: Money assistant tools
The assistant SHALL offer `money_overview`, `merchant_spending` and `forecast` to members with Money
on, from what the member sees.

#### Scenario: Asking about a company
- **WHEN** a member asks how much they spend at Migros
- **THEN** the assistant can call `merchant_spending` with "Migros" and gets the last 12 months,
  the recent payments, the bills and the recurring charges
