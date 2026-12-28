# To do

- home assistant UI
- migrate member (to owner, etc...)
- remote access
- todos
- channels by member
- knowledge base? (RAG?)
- parental control
- "Tokents" selector in settings (documents paths)
- step by step steup (owner): download models, etc...
- custom "merged" calendars CalDav url's
- external sharing on photos albums
- external sharing on files
- scan weird colors
- "On the calendar" layout (multiple links, etc...)
- display count of item on inbox menu
- ios applications
- android applications
- desktop applications
- servers binaries
- server GUI
- allow to close pane in files

# Done  

## Calendar

I want a calendar app that allows to store one/mutliple calendars by members directly on the server. I want these calendars to be accessible from external app like connect in the iphone calendar app, etc... (CalDav?).
When the Homy application is installed on a device, I want it to automatically add the CalDav account in the system (ios, android, etc...).
I also want to be able to link external calendar in the app to be displayed/edited directly from the app itself.
I want each calendar to enable/disable the agent integration. Agent integration is the fact that an agent can use a calendar with permissions like "read", "write", etc...
A calendar can be "mine" or "family" (shared). An external calendar has to be treated as a local calendar. When adding a calendar, I can choose his source (local, external)
I want the calendar to support all standard features like invites, reminders, etc... Add also google meet, zoom, etc... integrations... List them and let me choose

## Contacts

I want the contacts feature to be based on the calendar one with the sources (local, external), the "min" and "family" ones.
I also want to support all standard contacts features, images, etc...
I want owner to be able to add shared contacts list household wide, and members to add their owns

## Shopping

I want the shopping list app to have the same "mine" and "family" feature. I also want to have list templates from which a user can create an actual shopping list. Multiple shoping lists can lives at the same time with a title for each.
I want shared lists to be editable only by his creator, but other members can add/remove items from the list if they are listed as member in the list.
For each list item, I want the user to be able to set a price (can be an estimation or a frozen price), tags (category, etc...).
I also want the list creator to be able to create sections in the list like "Food", "Clothes", etc...
In the application, it could be nice to have the ability to scan a barcode, assign the product to a list item, see things like nutriscore (standard? other?) in order to see details on products, etc...
All these have to be optional. I want a practical shopping lise first and for most, but if the user take care of his health, It can be nice to have these kind of features.
I also want the lists to be archivable (or deleted).
Other cool features I forgot?

## Files

I want the files app to be fully featured with things like copy/cut/paste, contextual menus, previews, views (icons, list, columns), split view (two explorer aside or above), download, compress, detailed infos (sidebar), etc...
I obviously want that each users see only whant he has access to.

## Money

I want an app that allows me to manage my money. The goal is to connect the app with the bank accounts to see "live" the expenses, the balance of my account(s), make summary of fields in which I spend the most (food, technology, media, etc...). This has to happens automatically without me to have to enter transactions, etc...
I want you to check if some banks have API's but I doubt it... My bank (postfinance) allows to send an email with the income/outcome on each account. I think it can be a nice starting point to monitor one (or more) email addresses by members and take the attached document as source of truth. Note that the account balance are normally specified in the documents and that is the source of truth for account balance. Do not calculate the balance depending on a starting number and the actual expenses...
I wonder if we cannot mix the "Invoices", "Budget" and "Accounts" apps into a unique one called "Money"?
I want this app to be useful and a place where you can easily see what's going on with your money. Propose features that I surely forgot about and that can be a nice addition to this app and I'll choose.

Note that the email monitoring part can be used later in other apps. I want these email addresses connections to be a member scoped feature and I want for each of these addresses to be able to select what I want to monitor in each addresses (transactions, invoices, etc...)

For budget I obviously want features like category previsions, see in month expenses in each categories, etc...

For invoices, I would like in the documents app that each invoices are tagged also with the company name and category like for example "Assura" -> Assura, Insurance.