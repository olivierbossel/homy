// The Bossel family: the development accounts. Passwords are for this computer's dev server only.

export type UserKey = "olivier" | "sebastien" | "gisele" | "fanny";

export interface UserSpec {
  name: string;
  email: string;
  password: string;
  role: "owner" | "member";
  profile: "adult" | "child";
  language: "en" | "fr";
  /** Connects a mailbox on the fake IMAP server, filled from `mail.ts`. */
  mailbox: boolean;
  /** Links a chat with the household's Telegram bot (the fake). */
  telegram: boolean;
}

export const USERS: Record<UserKey, UserSpec> = {
  olivier: {
    name: "Olivier Bossel",
    email: "olivier.bossel@gmail.com",
    password: "0l1v13r",
    role: "owner",
    profile: "adult",
    language: "en",
    mailbox: true,
    telegram: false,
  },
  sebastien: {
    name: "Sébastien Bossel",
    email: "sebastien.bossel@gmail.com",
    password: "s3b4st1en",
    role: "member",
    profile: "adult",
    language: "fr",
    mailbox: false,
    telegram: true,
  },
  gisele: {
    name: "Gisèle Bossel",
    email: "gisele.bossel@gmail.com",
    password: "g1s3l3",
    role: "member",
    profile: "adult",
    language: "fr",
    mailbox: true,
    telegram: false,
  },
  fanny: {
    name: "Fanny Bossel",
    email: "fanny.bossel@gmail.com",
    password: "f4nny",
    role: "member",
    profile: "child",
    language: "fr",
    mailbox: false,
    telegram: false,
  },
};

/** The owner first: the first account on a new server sets it up. */
export const ORDER: UserKey[] = ["olivier", "gisele", "sebastien", "fanny"];
