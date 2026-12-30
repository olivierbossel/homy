import type { TileId } from "./tiles";

/** What Homy does, as the feature pages, the /features/ list and the search say it.
 *  Every line comes from `openspec/specs/`: change it there first. */
export interface Section {
  title: string;
  text: string;
  points?: string[];
  shot?: { name: string; alt: string };
  phone?: { name: string; alt: string };
}
export interface Feature {
  id: TileId;
  /** An app the household turns on or off; the others are always there. */
  app: boolean;
  name: string;
  /** One line, in menus and lists. */
  blurb: string;
  title: string;
  lead: string;
  shot: { name: string; alt: string };
  sections: Section[];
  /** The rest, in short lines. */
  also: string[];
}

export const features: Feature[] = [
  {
    id: "money",
    app: true,
    name: "Money",
    blurb: "Bills, budget, accounts and subscriptions",
    title: "Know what’s due, and what’s left",
    lead: "Bills to pay, the family budget, your accounts and every subscription, on one page. Homy looks ahead and warns you before something goes wrong.",
    shot: {
      name: "budget",
      alt: "The budget for December: 4,686.92 francs spent of 5,740 planned, with a line for each category",
    },
    sections: [
      {
        title: "No more forgotten bills",
        text: "Every bill has its due date, on Today and in the calendar. When the payment shows up on your bank statement, Homy marks the bill as paid by itself.",
        points: [
          "Swiss QR-bills are read exactly, even without AI",
          "The bill’s document stays attached to it",
        ],
        shot: {
          name: "bills",
          alt: "Two bills to pay, 606.40 francs in all, one of them due this week",
        },
      },
      {
        title: "See where your accounts are heading",
        text: "Import statements from your bank, or let Homy pick them up from your email. It sorts the spending, then shows the lowest point your balance will reach before the end of the month.",
        points: [
          "Reads camt.053, OFX, CSV and PDF statements",
          "Learns your corrections, and leaves out transfers between your own accounts",
          "Warns you below the balance you choose",
        ],
        shot: {
          name: "money",
          alt: "The Money overview: alerts on unusual spending, and a forecast for each account",
        },
      },
      {
        title: "Subscriptions that don’t sneak past",
        text: "Homy finds what comes back every month, adds up what it costs in a year, and reminds you before the last day to cancel.",
        shot: {
          name: "recurring",
          alt: "Seven subscriptions costing 1,167.55 francs a month, one with a cancellation deadline soon",
        },
      },
      {
        title: "Save together, split fairly",
        text: "Set a goal and see what to put aside each month to reach it. When one of you pays for everyone, Homy keeps track of who owes whom.",
        shot: {
          name: "goals",
          alt: "Two savings goals with their progress, beside the household’s net worth",
        },
      },
    ],
    also: [
      "A review of each month, sent to your chat if you like",
      "Alerts for unusual spending, double charges and price rises",
      "Net worth over the last months",
      "The year’s papers and amounts gathered for your tax return",
      "What you paid each company, with its bills and documents",
      "Several currencies",
    ],
  },
  {
    id: "documents",
    app: true,
    name: "Documents",
    blurb: "Papers scanned, filed and easy to find",
    title: "Every paper, exactly where you’d look",
    lead: "Scan it with your phone or send the PDF. Homy reads it, names it and puts it in the right folder, so the binder can go.",
    shot: {
      name: "documents",
      alt: "The family’s documents, with folders for car, health, home, insurance, school and taxes",
    },
    sections: [
      {
        title: "A scanner in your pocket",
        text: "Take a photo of each page. Homy finds the edges, straightens the paper, evens the light and makes one clean PDF.",
        points: ["Move the corners yourself if you need to", "Colour, grey or black and white"],
      },
      {
        title: "Filed without you",
        text: "Taxes go under the year, health papers under the person, contracts under the company. Moved something yourself? Homy leaves it where you put it.",
        points: ["Your own folder rules, or none", "Undo a filing in one tap"],
      },
      {
        title: "Search for what it says, not what it’s called",
        text: "Look for “rent” and find the lease, even when it’s written in French. Homy searches the words and the meaning, and shows the passage it found.",
      },
      {
        title: "A document can do more than sit there",
        text: "A letter with an appointment can become an event. A contract can become a subscription. Homy suggests it, and you decide.",
      },
    ],
    also: [
      "Translation into twelve languages, kept beside the original",
      "A warning when you add the same file twice",
      "Tags you can rename and merge",
      "Text inside scans is searchable",
      "Ask the assistant about a document, and it quotes the passage",
    ],
  },
  {
    id: "calendar",
    app: true,
    name: "Calendar",
    blurb: "Everyone’s plans, side by side",
    title: "The whole family’s week at a glance",
    lead: "One calendar for the family, and one for you alone. It works with the calendar app you already use, so nobody has to change habits.",
    shot: {
      name: "calendar",
      alt: "December in the calendar, with the family’s events and the day’s plans beside it",
    },
    sections: [
      {
        title: "Works with your phone’s calendar",
        text: "Add Homy to the calendar on your iPhone, Android phone or Mac. Change an event in either place and the other follows.",
        points: ["Any calendar app that speaks CalDAV", "A private link for apps that only read"],
      },
      {
        title: "Brings in the calendars you have",
        text: "Connect Google, Microsoft, iCloud or another account, or subscribe to a link such as the school holidays.",
        shot: {
          name: "calendar-week",
          alt: "A week in the calendar with personal, work, family and football calendars",
        },
      },
      {
        title: "It knows about the rest of your life",
        text: "Bills on the day they’re due, the last day to cancel a subscription, birthdays from your contacts: they show up by themselves.",
      },
    ],
    also: [
      "Share one or several calendars by a private link, to read or to fill in together",
      "Invite people inside and outside the family",
      "Meeting links with Jitsi, Google Meet, Teams or Zoom",
      "Reminders on your devices and in your chat",
      "Private calendars nobody else sees",
      "Choose which calendars the assistant may read or change",
    ],
  },
  {
    id: "contacts",
    app: true,
    name: "Contacts",
    blurb: "One address book for the household",
    title: "The plumber’s number, on everyone’s phone",
    lead: "A shared address book for the people your family counts on, and a private one for each of you.",
    shot: { name: "contacts", alt: "The family’s contacts, from the dentist to Grandma" },
    sections: [
      {
        title: "Names and photos when they call",
        text: "Add Homy’s contacts to your phone or your Mac. They stay up to date on every device.",
      },
      {
        title: "More than a phone number",
        text: "Open the garage and see its bills, its documents, the next appointment and what you paid it over the last year.",
      },
      {
        title: "Tidy by itself",
        text: "Homy spots people you have twice and merges them without losing anything.",
      },
    ],
    also: [
      "Share one or several address books by a private link, to read or to keep up to date together",
      "Birthdays appear in the calendar",
      "Import and export vCard files",
      "Share a contact with a QR code",
      "Sync with address books of your other accounts",
      "Groups, photos and favourites",
    ],
  },
  {
    id: "shopping",
    app: true,
    name: "Shopping",
    blurb: "Lists everyone can add to",
    title: "Nobody comes home without the milk",
    lead: "Everyone adds to the same list, from wherever they are. In the shop, it’s already sorted by aisle.",
    shot: {
      name: "shopping",
      alt: "The groceries list, sorted by aisle: vegetables, bakery, dairy, pantry",
    },
    sections: [
      {
        title: "Type it the way you’d say it",
        text: "“Milk, 2 kg apples, eggs x6” becomes three items, with their quantities, in the right aisles. Homy won’t add the milk twice.",
        phone: { name: "phone-shopping", alt: "The groceries list on a phone" },
      },
      {
        title: "It remembers what you buy",
        text: "The things you buy most often are suggested when they’re missing. Move an item to another aisle once, and it goes there from then on.",
      },
    ],
    also: [
      "As many lists as you like: groceries, hardware, pharmacy",
      "Private lists, for presents",
      "Add things from Telegram or WhatsApp",
      "Guests, such as a babysitter, can use the lists too",
    ],
  },
  {
    id: "todo",
    app: true,
    name: "Todo",
    blurb: "Lists of tasks, alone or together",
    title: "Everyone knows what’s left to do",
    lead: "Make a list, split it into sections, and say who does what and by when. Your own tasks from every list come together in one place.",
    shot: {
      name: "todo",
      alt: "The kitchen renovation list, with sections, people and due dates",
    },
    sections: [
      {
        title: "Type it the way you’d say it",
        text: "“Call the plumber tomorrow 14:00” sets the date and the time. Paste several lines, and each becomes a task.",
      },
      {
        title: "Big tasks, in small steps",
        text: "Sub-tasks have their own person and date. Talk about a task in its comments, and tick it off together.",
      },
      {
        title: "It comes back when it should",
        text: "Water the plants every three days, pay the rent every month: tick it off, and the next one is there. Homy reminds you in Telegram or WhatsApp.",
      },
    ],
    also: [
      "Private lists, or shared with the people you choose",
      "My tasks: overdue, today, this week and later",
      "Files and photos on tasks, and your tasks in the calendar",
      "Templates for what you do again: a trip, a party, a move",
      "A link for someone without an account, with a password if you like",
      "Ask Homy to add or complete tasks, also from Telegram or WhatsApp",
    ],
  },
  {
    id: "photos",
    app: true,
    name: "Photos",
    blurb: "The family album, on your own server",
    title: "A lifetime of photos that stay yours",
    lead: "Your phone sends its photos home by itself. Homy sorts them by date, place, people and event, without sending your family’s faces to anyone.",
    shot: { name: "photos", alt: "The photo timeline for December and November" },
    sections: [
      {
        title: "Backed up while you sleep",
        text: "Choose the albums to keep safe on your iPhone or Android phone. Once Homy has them, you can free up the space on your phone.",
        points: [
          "Only on Wi-Fi or while charging, if you prefer",
          "Live Photos, HEIC and videos included",
          "A dropped connection picks up where it stopped",
        ],
        phone: { name: "phone-photos", alt: "The photo timeline on a phone" },
      },
      {
        title: "Find that one photo",
        text: "Search for “a dog on the beach”, a town or a person. Homy looks at what the photo shows, on your own server.",
        shot: {
          name: "places",
          alt: "Photos grouped by place, from Pully to San Francisco",
        },
      },
      {
        title: "Trips and weekends gather themselves",
        text: "Photos taken together become an event with its dates and place, ready to turn into an album.",
        shot: {
          name: "events",
          alt: "Events made from photos taken together, each with its town and date",
        },
      },
    ],
    also: [
      "People recognised only on your server, and only if you want it",
      "Each member can choose not to be recognised",
      "On this day: the same date in earlier years",
      "Duplicates and blurry photos, ready to clean up",
      "Albums inside albums, and slideshows",
      "Share an album by link, with a password if you like, and let guests add their photos",
      "Store photos compressed to save space, if you choose to",
      "Import folders already on your NAS without moving them",
    ],
  },
  {
    id: "chores",
    app: true,
    name: "Chores",
    blurb: "Who does what, and when",
    title: "Chores that get done, without the nagging",
    lead: "Everyone sees what’s theirs this week. Children tick off a chore, a parent says OK, and the reward is theirs.",
    shot: {
      name: "chores",
      alt: "The week’s chores, with one of Mia’s waiting for a parent’s approval",
    },
    sections: [
      {
        title: "Made for children too",
        text: "On their own screen, children see what’s left to do and what it earns. A parent approves each one.",
        phone: { name: "phone-chores", alt: "Mia’s chores on a phone" },
      },
    ],
    also: [
      "Daily, weekly or one-time chores",
      "For one person, or for whoever gets there first",
      "Each chore can have a reward: money, or anything you like",
    ],
  },
  {
    id: "rewards",
    app: true,
    name: "Rewards",
    blurb: "What each of you can win, and pocket money",
    title: "Something to look forward to",
    lead: "Cinema tickets for a week of setting the table, five francs for a tidy desk. Everyone has a page with what they can win, how far they are, and what they’ve won.",
    shot: {
      name: "rewards",
      alt: "Mia’s rewards: three books read of five, a week of setting the table for cinema tickets, and her balance",
    },
    sections: [
      {
        title: "Win anything",
        text: "A reward is money, or whatever you write: an ice cream, a movie night, a holiday. Homy remembers what you still have to give.",
        phone: { name: "phone-rewards", alt: "What Mia can win, on a phone" },
      },
      {
        title: "For chores, tasks and challenges",
        text: "Put a reward on a chore or a task, or make up a challenge. What a child wins waits for a parent’s OK.",
        points: [
          "Challenges that count: read 5 books",
          "Streaks: a chore done 7 days in a row",
          "Family goals that everyone wins together",
        ],
      },
      {
        title: "Pocket money that adds up",
        text: "Give a weekly or monthly allowance, add a present from Grandma, and let your child note what they spend.",
      },
    ],
    also: [
      "Adults can set rewards for themselves",
      "Only parents and the child see a child’s page, and an adult’s page is private",
      "Nothing is paid twice, and a parent can take a reward back",
    ],
  },
  {
    id: "inbox",
    app: false,
    name: "Inbox",
    blurb: "Send it anything, it knows where it goes",
    title: "Snap it, send it, forget it",
    lead: "Take a photo of a bill, forward a letter, share a PDF. Homy reads what it is and puts it where it belongs.",
    shot: {
      name: "inbox",
      alt: "A dentist’s bill in the Inbox: Homy found the sender, the amount and the due date",
    },
    sections: [
      {
        title: "It reads, you check",
        text: "Homy finds who sent it, how much, by when and who it’s about. It tells you how sure it is, from 0 to 100. Accept it, correct it or reject it with one click.",
        points: [
          "Nothing is accepted without you, unless you choose from which confidence",
          "Photos of paper become clean, straight PDFs",
        ],
      },
      {
        title: "From wherever the paper is",
        text: "The camera button in the app, your email, or a photo in a Telegram or WhatsApp chat: it all arrives in the same place.",
        phone: { name: "phone-inbox", alt: "The Inbox on a phone, with a button to take a photo" },
      },
    ],
    also: [
      "Invitations to events wait in the same list",
      "Your Inbox is yours: others don’t see what you send",
      "Watches the email addresses you choose for bills and papers",
      "Works without AI too: you fill in what simple rules can’t find",
    ],
  },
  {
    id: "assistant",
    app: false,
    name: "Assistant",
    blurb: "Ask in your own words, or by voice",
    title: "Just ask",
    lead: "“What do we still have to pay?” “Add milk to the list.” “When is the dentist?” Homy looks in your household’s own data, and can act on it.",
    shot: {
      name: "assistant",
      alt: "The assistant lists the groceries, then adds lemons and olive oil",
    },
    sections: [
      {
        title: "In the chat you already use",
        text: "Write to Homy from Telegram or WhatsApp, or send it a voice message or a photo. Your chat is private: other members can’t read it.",
      },
      {
        title: "Your morning, in one message",
        text: "Choose a daily or weekly digest: today’s plans, bills due soon, chores left, and photos from this day in earlier years.",
      },
      {
        title: "You decide who does the thinking",
        text: "Homy can run a language model on your own server, or use Claude, OpenAI or another service with your own key. You choose for each task, and none is an option too.",
        points: [
          "Models on your server need about 12 GB of memory or more",
          "They also make more mistakes: check what the assistant says it did",
        ],
      },
    ],
    also: [
      "It sees only what you see, never another member’s private things",
      "Links to what it found, so you can check",
      "A read-only assistant for children",
      "Monthly limits for each member",
      "Connect Claude, ChatGPT or another agent to your household",
    ],
  },
  {
    id: "files",
    app: false,
    name: "Files",
    blurb: "Everything as folders, on your storage",
    title: "Your files, not a black box",
    lead: "Documents and photos are real files in readable folders. Browse them in Homy, on your computer, or straight on your NAS.",
    shot: { name: "files", alt: "The family’s Kitchen renovation folder in Files" },
    sections: [
      {
        title: "Open them like any folder",
        text: "Connect Homy to the Finder, Windows Explorer or any app that speaks WebDAV, and work with your files as usual.",
      },
      {
        title: "Keep them where you want",
        text: "On the Homy server, on your NAS, or on cloud storage you rent. Choose a place for photos and another for papers.",
        points: ["SMB, WebDAV, SFTP and S3", "Encrypted, if you want them to be"],
      },
      {
        title: "Share a folder with anyone",
        text: "Send a link to a folder, a file or an album. The person who opens it doesn’t need an account, and the link can have a password and a last day.",
      },
    ],
    also: [
      "Undo and a trash: nothing is overwritten by accident",
      "Quick look, split view and thumbnails",
      "ZIP files, made and opened in place",
      "Favourites and recent files",
    ],
  },
  {
    id: "spaces",
    app: false,
    name: "Family & spaces",
    blurb: "Share what you want, keep the rest",
    title: "Together, with doors that close",
    lead: "Every bill, photo and event lives in a space. Yours is private from the start. You share when you choose to.",
    shot: {
      name: "spaces",
      alt: "Three spaces in the settings: Family, Mine, and one the parents share",
    },
    sections: [
      {
        title: "Mine, Family, and in between",
        text: "What you add goes to your own space unless you say otherwise. No other adult can open it, not even the one who set Homy up. Make a space for two to plan a surprise.",
      },
      {
        title: "Grows with your children",
        text: "A child’s profile starts simple: no money apps, a read-only assistant, and what they share with the family waits for a parent’s OK. Loosen it as they grow.",
      },
      {
        title: "Room for guests",
        text: "Give the au pair or the grandparents the calendar and the shopping lists, until the day you choose.",
      },
      {
        title: "You can always leave",
        text: "Each member can export their data as one file and bring it into another Homy, for example when a child moves out.",
      },
    ],
    also: [
      "Turn each app on or off, for everyone or for one person",
      "Several households on one server",
      "Storage limits for each member",
      "English and French, for each member",
    ],
  },
];

export const feature = (id: TileId) => features.find((f) => f.id === id);
export const apps = features.filter((f) => f.app);
