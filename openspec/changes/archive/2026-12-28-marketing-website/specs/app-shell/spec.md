## ADDED Requirements

### Requirement: Support Homy
The account menu SHALL offer "Support Homy", which opens the website's donate page in the browser. It SHALL NOT be offered to children or guests, nor in the iOS and Android apps.

#### Scenario: An adult
- **WHEN** an adult opens their account menu on a computer or in a browser and chooses "Support Homy"
- **THEN** the donate page opens in the browser

#### Scenario: A child or a guest
- **WHEN** a child or a guest opens their account menu
- **THEN** "Support Homy" isn't there
