/** The documentation's pages. `docs/*.md` stays the one source for the guides: a page names the
 *  files and the `##` headings it shows. `src/lib/guides.ts` stops the build on a heading that no
 *  page shows, so a new section in a guide can't go missing here. */
export const GROUPS = ["Self-host", "Build on it", "Contribute"] as const;

export interface Source {
  /** From the repository's root. */
  file: string;
  /** The `##` headings to show, in this order; the whole file when missing. */
  sections?: string[];
  /** Also show what comes before the first heading (always shown for a whole file). */
  intro?: boolean;
}
export interface DocPage {
  id: string;
  group: (typeof GROUPS)[number];
  title: string;
  description: string;
  sources: Source[];
}

const GUIDE = "docs/self-hosting.md";
const own = (id: string): Source[] => [{ file: `apps/site/src/content/docs/${id}.md` }];

export const pages: DocPage[] = [
  {
    id: "install",
    group: "Self-host",
    title: "Install Homy",
    description: "What you need, and how to run Homy with an app, one program or Docker.",
    sources: [
      {
        file: GUIDE,
        intro: true,
        sections: [
          "Requirements",
          "Install the Homy Server app",
          "Install the single binary",
          "Install with Docker",
        ],
      },
    ],
  },
  {
    id: "apps",
    group: "Self-host",
    title: "Connect your devices",
    description: "The browser, the desktop and phone apps, chats and agents.",
    sources: [{ file: GUIDE, sections: ["Apps"] }],
  },
  {
    id: "remote-access",
    group: "Self-host",
    title: "HTTPS and remote access",
    description: "Reach Homy away from home, with the built-in tunnel or your own domain.",
    sources: [{ file: GUIDE, sections: ["HTTPS and remote access"] }],
  },
  {
    id: "ai",
    group: "Self-host",
    title: "AI and local models",
    description: "What runs on your server, what can run online, and which models to choose.",
    sources: [{ file: GUIDE, sections: ["AI"] }],
  },
  {
    id: "chat",
    group: "Self-host",
    title: "Telegram and WhatsApp",
    description: "Let each member talk to Homy from the chat app they already use.",
    sources: [{ file: "docs/channels.md" }, { file: GUIDE, sections: ["Telegram and WhatsApp"] }],
  },
  {
    id: "calendar-and-mail",
    group: "Self-host",
    title: "Calendars, invitations and email",
    description: "Connect Google and Microsoft, send invitations and add meeting links.",
    sources: [{ file: GUIDE, sections: ["Calendar accounts", "Invitations and meeting links"] }],
  },
  {
    id: "storage",
    group: "Self-host",
    title: "Storage, photos and videos",
    description: "Keep files on a NAS or in the cloud, encrypt them, and save space.",
    sources: [{ file: GUIDE, sections: ["Connected storage", "Compressed storage", "Videos"] }],
  },
  {
    id: "backups",
    group: "Self-host",
    title: "Backups and upgrades",
    description: "Back Homy up, restore it, and move to a new version safely.",
    sources: [{ file: GUIDE, sections: ["Backups", "Upgrades"] }],
  },
  {
    id: "configuration",
    group: "Self-host",
    title: "Configuration reference",
    description: "Every environment variable, with its default.",
    sources: [{ file: GUIDE, sections: ["Configuration reference"] }],
  },
  {
    id: "troubleshooting",
    group: "Self-host",
    title: "Logs and troubleshooting",
    description: "See what the server is doing, and solve common problems.",
    sources: [{ file: GUIDE, sections: ["Troubleshooting", "Logs"] }],
  },
  {
    id: "api-guide",
    group: "Build on it",
    title: "Use the API",
    description: "Tokens, households, errors and your first request.",
    sources: own("api-guide"),
  },
  {
    id: "agents",
    group: "Build on it",
    title: "MCP and AI agents",
    description: "Connect Claude, ChatGPT or your own agent to a household.",
    sources: own("agents"),
  },
  {
    id: "openclaw",
    group: "Build on it",
    title: "OpenClaw skill",
    description: "Give an existing OpenClaw agent access to Homy.",
    sources: [{ file: "integrations/openclaw/README.md" }],
  },
  {
    id: "debugging",
    group: "Build on it",
    title: "Debug with an AI agent",
    description: "Let an agent read the server’s logs and find what went wrong.",
    sources: [{ file: "docs/debugging.md" }],
  },
  {
    id: "contribute",
    group: "Contribute",
    title: "Contribute to Homy",
    description: "Ways to help, and how a change gets in.",
    sources: own("contribute"),
  },
  {
    id: "development",
    group: "Contribute",
    title: "Set up for development",
    description: "Run Homy from source, with example data and fake services.",
    sources: own("development"),
  },
  {
    id: "architecture",
    group: "Contribute",
    title: "Architecture",
    description: "The pieces of Homy, and how they fit together.",
    sources: own("architecture"),
  },
  {
    id: "new-app",
    group: "Contribute",
    title: "Add an app",
    description: "Where each part of a new app goes, on the server and in the client.",
    sources: own("new-app"),
  },
  {
    id: "added-apps",
    group: "Contribute",
    title: "Write an added app",
    description: "Small sealed apps beside Homy’s own: what they can do, and how to write one.",
    sources: [{ file: "docs/added-apps.md" }],
  },
  {
    id: "tests",
    group: "Contribute",
    title: "Tests",
    description: "Which tests to run, and when.",
    sources: own("tests"),
  },
  {
    id: "phones",
    group: "Contribute",
    title: "Homy on phones",
    description: "Build the iPhone and Android apps, and how phone backup works.",
    sources: [{ file: "docs/mobile.md" }],
  },
];
