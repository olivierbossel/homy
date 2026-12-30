// The API reference, read from the server's OpenAPI document (packages/api-client/openapi.json,
// committed and checked against the server in CI). Pure functions over the document, so tests
// can feed them small ones.
import { readFileSync } from "node:fs";
import { join } from "node:path";

export type Schema = {
  $ref?: string;
  type?: string | string[];
  items?: Schema;
  enum?: unknown[];
  oneOf?: Schema[];
  anyOf?: Schema[];
  allOf?: Schema[];
  properties?: Record<string, Schema>;
  required?: string[];
  description?: string;
  format?: string;
  default?: unknown;
  minimum?: number;
  maximum?: number;
  additionalProperties?: Schema | boolean;
};
export type Parameter = {
  name: string;
  in: string;
  required?: boolean;
  description?: string;
  schema?: Schema;
};
type Content = Record<string, { schema?: Schema }>;
export type Operation = {
  tags?: string[];
  summary?: string;
  description?: string;
  operationId: string;
  parameters?: Parameter[];
  requestBody?: { content?: Content; required?: boolean; description?: string };
  responses?: Record<string, { description?: string; content?: Content }>;
  security?: Record<string, string[]>[];
};
export type Document = {
  info: { version: string };
  tags?: { name: string; description?: string }[];
  paths: Record<string, Record<string, Operation>>;
  components: { schemas: Record<string, Schema> };
};

export type Entry = {
  id: string;
  method: string;
  path: string;
  summary: string;
  description: string;
  /** Needs no token. */
  public: boolean;
  parameters: Parameter[];
  body?: { mime: string; schema?: Schema; required: boolean };
  responses: { status: string; description: string; mime?: string; schema?: Schema }[];
};
export type Feature = {
  tag: string;
  slug: string;
  name: string;
  blurb: string;
  group: Group;
  operations: Entry[];
};

/** The document, read from the repository (the site is built from apps/site). */
export function readDocument(): Document {
  return JSON.parse(
    readFileSync(join(process.cwd(), "../../packages/api-client/openapi.json"), "utf8"),
  );
}

/**
 * Each tag as a feature: its name, one line and its group, in reading order. A tag missing here
 * still gets a page, after these, named after itself.
 */
export const GROUPS = [
  "Everyday",
  "People and access",
  "Connections",
  "Running the server",
] as const;
export type Group = (typeof GROUPS)[number];
export const FEATURES: { tag: string; name: string; blurb: string; group: Group }[] = [
  {
    tag: "money",
    name: "Money overview",
    blurb: "Overview, forecast, alerts, reviews, goals, shared expenses, net worth and taxes.",
    group: "Everyday",
  },
  {
    tag: "accounts",
    name: "Accounts",
    blurb: "Bank accounts, statement imports, transactions, categories and rules.",
    group: "Everyday",
  },
  {
    tag: "budget",
    name: "Budget",
    blurb: "Monthly amounts for each category, and what was spent.",
    group: "Everyday",
  },
  { tag: "invoices", name: "Bills", blurb: "Bills to pay and bills paid.", group: "Everyday" },
  {
    tag: "subscriptions",
    name: "Subscriptions",
    blurb: "Recurring charges, their renewals and deadlines.",
    group: "Everyday",
  },
  {
    tag: "merchants",
    name: "Companies",
    blurb: "The companies behind payments, bills and documents.",
    group: "Everyday",
  },
  {
    tag: "documents",
    name: "Documents",
    blurb: "Documents, folders, tags, scans, search and translation.",
    group: "Everyday",
  },
  {
    tag: "calendar",
    name: "Calendar",
    blurb: "Events, calendars, guests, meeting links and synced accounts.",
    group: "Everyday",
  },
  {
    tag: "contacts",
    name: "Contacts",
    blurb: "Contacts, address books, duplicates and synced accounts.",
    group: "Everyday",
  },
  { tag: "shopping", name: "Shopping", blurb: "Lists, items and suggestions.", group: "Everyday" },
  { tag: "todo", name: "Todo", blurb: "Lists, sections, tasks and comments.", group: "Everyday" },
  {
    tag: "photos",
    name: "Photos",
    blurb: "The timeline, albums, people, places, events and compression.",
    group: "Everyday",
  },
  {
    tag: "chores",
    name: "Chores",
    blurb: "Chores and their approval.",
    group: "Everyday",
  },
  {
    tag: "rewards",
    name: "Rewards",
    blurb: "What can be won, what was won, and pocket money.",
    group: "Everyday",
  },
  {
    tag: "inbox",
    name: "Inbox",
    blurb: "Files sent in, what was read on them, and filing.",
    group: "Everyday",
  },
  {
    tag: "files",
    name: "Files",
    blurb: "Every file as folders: browse, move, zip and restore.",
    group: "Everyday",
  },
  {
    tag: "share",
    name: "Share links",
    blurb: "Links that open without an account.",
    group: "Everyday",
  },
  {
    tag: "assistant",
    name: "Assistant",
    blurb: "Conversations with the assistant, and voice.",
    group: "Everyday",
  },
  {
    tag: "auth",
    name: "Sign-in",
    blurb: "Registering, signing in and out, and passwords.",
    group: "People and access",
  },
  {
    tag: "households",
    name: "Households",
    blurb: "The household, its apps and its invitations.",
    group: "People and access",
  },
  {
    tag: "members",
    name: "Members",
    blurb: "Profiles, limits, usage and approvals.",
    group: "People and access",
  },
  {
    tag: "spaces",
    name: "Spaces",
    blurb: "Personal, family and shared spaces.",
    group: "People and access",
  },
  {
    tag: "agents",
    name: "Agents",
    blurb: "Agents signed in to Homy, and API tokens.",
    group: "People and access",
  },
  {
    tag: "devices",
    name: "Devices",
    blurb: "Phones that back up their photos.",
    group: "People and access",
  },
  {
    tag: "uploads",
    name: "Uploads",
    blurb: "Large files sent in parts that can resume.",
    group: "People and access",
  },
  {
    tag: "channels",
    name: "Chat channels",
    blurb: "Telegram and WhatsApp for the household.",
    group: "Connections",
  },
  {
    tag: "connections",
    name: "Connected accounts",
    blurb: "Google, Microsoft, iCloud and other accounts.",
    group: "Connections",
  },
  {
    tag: "mailboxes",
    name: "Mailboxes",
    blurb: "Email addresses watched for bills and papers.",
    group: "Connections",
  },
  { tag: "digests", name: "Digests", blurb: "The daily or weekly message.", group: "Connections" },
  {
    tag: "storage",
    name: "Storage",
    blurb: "Storages, routes, encryption and imported folders.",
    group: "Connections",
  },
  {
    tag: "portability",
    name: "Export and import",
    blurb: "A member’s data as a .homy archive.",
    group: "Connections",
  },
  {
    tag: "instance",
    name: "Installation",
    blurb: "Settings for the whole server, its households and its models.",
    group: "Running the server",
  },
  {
    tag: "ai",
    name: "AI",
    blurb: "Providers, and what each task uses.",
    group: "Running the server",
  },
  {
    tag: "activity",
    name: "Background jobs",
    blurb: "What runs, waits or failed.",
    group: "Running the server",
  },
  {
    tag: "logs",
    name: "Logs",
    blurb: "What happened on the server, issues and reports.",
    group: "Running the server",
  },
  {
    tag: "remote",
    name: "Remote access",
    blurb: "The public address and the tunnel.",
    group: "Running the server",
  },
  {
    tag: "system",
    name: "System",
    blurb: "The health check, to watch over the server.",
    group: "Running the server",
  },
  {
    tag: "external-apps",
    name: "Added apps",
    blurb: "Add a sealed app, choose who has it and what it may use.",
    group: "Connections",
  },
  {
    tag: "ext",
    name: "For added apps",
    blurb: "What an added app itself calls, with its own token.",
    group: "Connections",
  },
];

const METHODS = ["get", "post", "put", "patch", "delete", "head", "options"];
/**
 * The endpoints that answer without a token (the document doesn't say it): sign-in, health, and
 * links that carry their own secret. Checked by calling each one on a server without a token.
 */
const PUBLIC = new Set([
  "login",
  "register",
  "health",
  "echo",
  "tls_ask",
  "guest_answer_page",
  "guest_answer",
  "calendar_feed_ics",
  "oauth_callback",
  "oauth_done",
  "device_profile",
  "contacts_device_profile",
  "photo_video",
  "download_export",
  "share_info",
  "share_content",
  "share_thumbnail",
  "share_tree",
  "share_unlock",
  "share_zip",
]);

/** Every operation under its first tag, as features in reading order; operations keep the document's order. */
export function features(doc: Document): Feature[] {
  const byTag = new Map<string, Entry[]>();
  for (const [path, item] of Object.entries(doc.paths)) {
    for (const method of METHODS) {
      const op = item[method];
      if (!op) continue;
      const body = op.requestBody?.content ? Object.entries(op.requestBody.content)[0] : undefined;
      const entry: Entry = {
        id: op.operationId,
        method: method.toUpperCase(),
        path,
        summary: op.summary ?? "",
        description: op.description ?? "",
        public: PUBLIC.has(op.operationId),
        parameters: op.parameters ?? [],
        body: body
          ? { mime: body[0], schema: body[1].schema, required: op.requestBody?.required ?? false }
          : undefined,
        responses: Object.entries(op.responses ?? {}).map(([status, r]) => {
          const content = r.content ? Object.entries(r.content)[0] : undefined;
          return {
            status,
            description: r.description ?? "",
            mime: content?.[0],
            schema: content?.[1].schema,
          };
        }),
      };
      const tag = op.tags?.[0] ?? "other";
      if (!byTag.has(tag)) byTag.set(tag, []);
      byTag.get(tag)!.push(entry);
    }
  }
  const described = new Map((doc.tags ?? []).map((t) => [t.name, t.description ?? ""]));
  const rank = (tag: string) => {
    const i = FEATURES.findIndex((f) => f.tag === tag);
    return i < 0 ? FEATURES.length : i;
  };
  return [...byTag]
    .sort(([a], [b]) => rank(a) - rank(b) || a.localeCompare(b))
    .map(([tag, operations]) => {
      const known = FEATURES.find((f) => f.tag === tag);
      return {
        tag,
        slug: tag.toLowerCase().replace(/[^a-z0-9]+/g, "-"),
        name: known?.name ?? tag,
        blurb: known?.blurb ?? described.get(tag) ?? "",
        group: known?.group ?? "Running the server",
        operations,
      };
    });
}

export const refName = (ref: string) => ref.split("/").pop()!;

/** Where a component schema is described on a feature page. */
export const schemaAnchor = (name: string) => `schema-${name}`;

const escapeHtml = (text: string) =>
  text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const typeList = (schema: Schema) =>
  Array.isArray(schema.type) ? schema.type : schema.type ? [schema.type] : [];
const isMap = (schema: Schema) =>
  typeof schema.additionalProperties === "object" && !schema.properties;

/** A schema as a short type: `Item[]`, `string | null`, `"asc" | "desc"`. */
export function typeOf(schema: Schema | undefined): string {
  if (!schema) return "";
  if (schema.$ref) return refName(schema.$ref);
  const union = schema.oneOf ?? schema.anyOf;
  if (union) return [...new Set(union.map(typeOf))].join(" | ");
  if (schema.allOf) return schema.allOf.map(typeOf).join(" & ");
  if (schema.enum) return schema.enum.map((v) => JSON.stringify(v)).join(" | ");
  return (
    typeList(schema)
      .map((t) =>
        t === "array"
          ? `${typeOf(schema.items) || "any"}[]`
          : t === "object" && isMap(schema)
            ? `map of ${typeOf(schema.additionalProperties as Schema) || "any"}`
            : t,
      )
      .join(" | ") || "object"
  );
}

/**
 * The type as HTML, each component schema a link (`link` gives its href, or none). An enum of
 * several values shows as its base type: the values are listed beside it.
 */
export function typeHtml(
  schema: Schema | undefined,
  link: (name: string) => string | undefined = (n) => `#${schemaAnchor(n)}`,
): string {
  if (!schema) return "";
  if (schema.$ref) {
    const name = refName(schema.$ref);
    const href = link(name);
    return href ? `<a href="${href}">${escapeHtml(name)}</a>` : escapeHtml(name);
  }
  const union = schema.oneOf ?? schema.anyOf;
  if (union) return [...new Set(union.map((s) => typeHtml(s, link)))].join(" | ");
  if (schema.allOf) return schema.allOf.map((s) => typeHtml(s, link)).join(" &amp; ");
  if (schema.enum && schema.enum.length > 1)
    return escapeHtml(typeList(schema).join(" | ") || "string");
  if (schema.enum) return escapeHtml(JSON.stringify(schema.enum[0]));
  const types = typeList(schema);
  if (!types.length) return "object";
  return types
    .map((t) =>
      t === "array"
        ? `${typeHtml(schema.items, link) || "any"}[]`
        : t === "object" && isMap(schema)
          ? `map of ${typeHtml(schema.additionalProperties as Schema, link) || "any"}`
          : escapeHtml(t),
    )
    .join(" | ");
}

/** The schema behind a nullable wrapper (`oneOf: [null, X]`), or the schema itself. */
export function unwrapNull(schema: Schema): Schema {
  const union = schema.oneOf ?? schema.anyOf;
  if (union?.length === 2 && union.some((s) => s.type === "null"))
    return union.find((s) => s.type !== "null")!;
  return schema;
}

export type Row = {
  /** `name`, `parent.name` or `list[].name`. */
  name: string;
  depth: number;
  /** HTML, from typeHtml. */
  type: string;
  required: boolean;
  description: string;
  /** The allowed values, when the field is an enum. */
  values: string[];
  /** Facts about the value: its format, range and default. */
  facts: string[];
  /** A heading row for one variant of a `oneOf`. */
  variant: boolean;
};

const MAX_DEPTH = 4;

export function facts(schema: Schema): string[] {
  const out: string[] = [];
  if (schema.format && !/^(int32|int64|uint32|uint64|double|float)$/.test(schema.format))
    out.push(schema.format);
  if (schema.minimum !== undefined && schema.maximum !== undefined)
    out.push(`${schema.minimum} to ${schema.maximum}`);
  else if (schema.minimum !== undefined && schema.minimum !== 0)
    out.push(`at least ${schema.minimum}`);
  else if (schema.maximum !== undefined) out.push(`at most ${schema.maximum}`);
  if (schema.default !== undefined && schema.default !== null)
    out.push(`default ${JSON.stringify(schema.default)}`);
  return out;
}

/** The allowed values of an enum (or of a list of one), when there is a choice. */
export function values(schema: Schema): string[] {
  const s = unwrapNull(schema);
  const all = (s.enum ?? s.items?.enum ?? [])
    .filter((v) => v !== null)
    .map((v) => JSON.stringify(v));
  return all.length > 1 ? all : [];
}

/** A schema with fields of its own (not a link to a component), to expand in place. */
function inlineObject(schema: Schema): Schema | undefined {
  const s = unwrapNull(schema);
  if (s.$ref) return undefined;
  if (s.properties || s.allOf || s.oneOf?.some((v) => v.properties)) return s;
  if (s.items) return inlineObject(s.items);
  return undefined;
}

/**
 * A schema's fields as table rows. A `$ref` at the top (and inside `allOf`, which serde's `flatten`
 * writes, and `oneOf` variants) is followed; deeper ones stay links. Inline objects nest, up to a
 * depth, and `seen` stops a schema that contains itself.
 */
export function rows(
  doc: Document,
  schema: Schema | undefined,
  link?: (name: string) => string | undefined,
): Row[] {
  const out: Row[] = [];
  const walk = (schema: Schema | undefined, prefix: string, depth: number, seen: Set<string>) => {
    if (!schema || depth > MAX_DEPTH) return;
    if (schema.$ref) {
      const name = refName(schema.$ref);
      if (seen.has(name)) return;
      return walk(doc.components.schemas[name], prefix, depth, new Set([...seen, name]));
    }
    const s = unwrapNull(schema);
    if (s !== schema) return walk(s, prefix, depth, seen);
    for (const part of s.allOf ?? []) walk(part, prefix, depth, seen);
    (s.oneOf ?? s.anyOf ?? []).forEach((variant, i) => {
      const target = variant.$ref ? doc.components.schemas[refName(variant.$ref)] : variant;
      const tag = Object.entries(target?.properties ?? {}).find(([, p]) => p.enum?.length === 1);
      out.push({
        name: tag
          ? `${prefix}${tag[0]}: ${JSON.stringify(tag[1].enum![0])}`
          : `${prefix}one of, #${i + 1}`,
        depth,
        type: typeHtml(variant, link),
        required: false,
        description: target?.description ?? "",
        values: [],
        facts: [],
        variant: true,
      });
      walk(variant, prefix, depth + 1, seen);
    });
    if (s.items) return walk(s.items, prefix, depth, seen);
    for (const [name, prop] of Object.entries(s.properties ?? {})) {
      const inner = unwrapNull(prop);
      out.push({
        name: prefix + name,
        depth,
        type: typeHtml(prop, link),
        required: s.required?.includes(name) ?? false,
        description: prop.description ?? inner.description ?? "",
        values: values(prop),
        facts: facts(inner),
        variant: false,
      });
      const nested = inlineObject(prop);
      if (nested) walk(nested, `${prefix}${name}${inner.items ? "[]" : ""}.`, depth + 1, seen);
    }
  };
  walk(schema, "", 0, new Set());
  return out;
}

/** Every component schema named in `value`, and in those, transitively, by name. */
export function referenced(doc: Document, value: unknown, skip: Set<string> = new Set()): string[] {
  const found = new Set<string>();
  const visit = (v: unknown) => {
    if (Array.isArray(v)) return v.forEach(visit);
    if (!v || typeof v !== "object") return;
    for (const [key, inner] of Object.entries(v)) {
      if (key === "$ref" && typeof inner === "string") {
        const name = refName(inner);
        if (!found.has(name) && !skip.has(name) && doc.components.schemas[name]) {
          found.add(name);
          visit(doc.components.schemas[name]);
        }
      } else visit(inner);
    }
  };
  visit(value);
  return [...found].sort((a, b) => a.localeCompare(b));
}

/** A JSON value shaped like `schema`, for an example: its required fields, or all of them when none is. */
export function example(
  doc: Document,
  schema: Schema | undefined,
  depth = 0,
  seen: Set<string> = new Set(),
): unknown {
  if (!schema || depth > 3) return null;
  if (schema.$ref) {
    const name = refName(schema.$ref);
    if (seen.has(name)) return null;
    return example(doc, doc.components.schemas[name], depth, new Set([...seen, name]));
  }
  const s = unwrapNull(schema);
  if (s !== schema) return example(doc, s, depth, seen);
  if (s.default !== undefined) return s.default;
  if (s.enum) return s.enum[0];
  if (s.oneOf ?? s.anyOf) return example(doc, (s.oneOf ?? s.anyOf)![0], depth, seen);
  if (s.allOf)
    return Object.assign(
      {},
      ...s.allOf.map((p) => example(doc, p, depth, seen)).filter((v) => v && typeof v === "object"),
    );
  const type = typeList(s).find((t) => t !== "null");
  if (type === "array") return depth >= 2 ? [] : [example(doc, s.items, depth + 1, seen)];
  if (type === "integer" || type === "number") return s.minimum && s.minimum > 1 ? s.minimum : 1;
  if (type === "boolean") return true;
  if (type === "string")
    return s.format === "date-time"
      ? "2026-01-01T00:00:00Z"
      : s.format === "date"
        ? "2026-01-01"
        : "…";
  if (s.properties) {
    const names = s.required?.length ? s.required : Object.keys(s.properties);
    return Object.fromEntries(
      names
        .filter((n) => s.properties![n])
        .map((n) => [n, example(doc, s.properties![n], depth + 1, seen)]),
    );
  }
  return {};
}

const REASONS: Record<string, string> = {
  "101": "Switching Protocols",
  "200": "OK",
  "201": "Created",
  "202": "Accepted",
  "204": "No Content",
  "206": "Partial Content",
  "302": "Found",
  "304": "Not Modified",
  "400": "Bad Request",
  "401": "Unauthorized",
  "403": "Forbidden",
  "404": "Not Found",
  "409": "Conflict",
  "413": "Content Too Large",
  "416": "Range Not Satisfiable",
  "422": "Unprocessable Content",
  "410": "Gone",
  "429": "Too Many Requests",
  "500": "Internal Server Error",
  "502": "Bad Gateway",
  "503": "Service Unavailable",
  "504": "Gateway Timeout",
};
/** A status's standard name: `404` → `Not Found`. */
export const reason = (status: string) => REASONS[status] ?? "";

/** Doc text as HTML: escaped, `code` spans, blank lines as paragraphs. */
export function textHtml(text: string): string {
  return escapeHtml(text)
    .split(/\n{2,}/)
    .map((p) => `<p>${p.replace(/\n/g, " ").replace(/`([^`]+)`/g, "<code>$1</code>")}</p>`)
    .join("");
}

/** An operation's curl command, as HTML, with `$HOMY_URL` and `$HOMY_TOKEN` from the API guide. */
export function curlHtml(doc: Document, op: Entry): string {
  const path = op.path.replace(/\{([^}]+)\}/g, (_, name: string) => {
    const p = op.parameters.find((x) => x.name === name && x.in === "path");
    return p?.schema && typeList(unwrapNull(p.schema)).includes("integer")
      ? "1"
      : name.toUpperCase();
  });
  const query = op.parameters
    .filter((p) => p.in === "query" && p.required)
    .map(
      (p) =>
        `${encodeURIComponent(p.name)}=${encodeURIComponent(String(example(doc, p.schema) ?? ""))}`,
    );
  const lines = [
    `curl${op.method === "GET" ? "" : ` -X ${op.method}`} "$HOMY_URL${escapeHtml(path + (query.length ? `?${query.join("&")}` : ""))}"`,
  ];
  if (!op.public) lines.push(`  -H "Authorization: Bearer $HOMY_TOKEN"`);
  if (op.body?.mime.includes("json")) {
    lines.push('  -H "Content-Type: application/json"');
    lines.push(
      `  -d '${escapeHtml(JSON.stringify(example(doc, op.body.schema)).replace(/'/g, "'\\''"))}'`,
    );
  } else if (op.body?.mime === "multipart/form-data") {
    lines.push('  -F "file=@file.pdf"');
  } else if (op.body) {
    lines.push(`  -H "Content-Type: ${escapeHtml(op.body.mime)}"`);
    lines.push("  --data-binary @file");
  }
  return lines.join(" \\\n");
}
